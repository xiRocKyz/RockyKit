use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[cfg(windows)]
pub mod agent;
#[cfg(windows)]
mod display;
#[cfg(windows)]
mod signal;
#[cfg(windows)]
mod startup;
pub mod ui;

pub const MAX_GAMES: usize = 24;
pub const MPV_SCRIPT: &str = include_str!("../extras/hdr/rockykit-hdr.lua");
const SIGNAL_PLACEHOLDER: &str = "%%ROCKYKIT_SIGNAL_SUFFIX%%";
const MAX_PREFS: u64 = 65_536;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub title_hints: bool,
    pub video_disabled: bool,
    pub games: Vec<String>,
}

impl Preferences {
    pub fn path() -> Option<PathBuf> {
        crate::settings::Settings::path().map(|path| path.with_file_name("hdr-v1.json"))
    }

    pub fn load(path: &Path) -> Self {
        let mut data = Vec::new();
        let Ok(file) = File::open(path) else {
            return Self::default();
        };
        if file.take(MAX_PREFS + 1).read_to_end(&mut data).is_err() || data.len() as u64 > MAX_PREFS
        {
            return Self::default();
        }
        let mut prefs: Self = serde_json::from_slice(&data).unwrap_or_default();
        prefs.games.retain(|game| valid_game(game));
        prefs.games.truncate(MAX_GAMES);
        prefs
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() as u64 > MAX_PREFS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "HDR preferences are too large.",
            ));
        }
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&bytes)?;
        file.flush()?;
        file.persist(path)?;
        Ok(())
    }
}

fn signal_suffix(settings: &Path) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(settings.as_os_str().as_encoded_bytes());
    digest[..10]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn mpv_script(settings: &Path) -> String {
    MPV_SCRIPT.replace(SIGNAL_PLACEHOLDER, &signal_suffix(settings))
}

pub fn valid_game(value: &str) -> bool {
    let path = Path::new(value);
    value.len() <= 2048
        && path.is_absolute()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

pub fn same_path(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right) || left.to_lowercase() == right.to_lowercase()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    Mpv,
    Stremio,
    Nuvio,
    Legacy,
    Browser,
}

impl Player {
    pub fn from_exe(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "mpv.exe" | "mpvnet.exe" => Some(Self::Mpv),
            "stremio.exe" | "stremio-shell.exe" => Some(Self::Stremio),
            "nuvio.exe" | "nuvio-player.exe" | "nuviodesktop.exe" => Some(Self::Nuvio),
            "vlc.exe"
            | "mpc-hc.exe"
            | "mpc-hc64.exe"
            | "mpc-be.exe"
            | "mpc-be64.exe"
            | "potplayer.exe"
            | "potplayer64.exe"
            | "potplayermini.exe"
            | "potplayermini64.exe" => Some(Self::Legacy),
            "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe"
            | "vivaldi.exe" => Some(Self::Browser),
            _ => None,
        }
    }

    pub fn requests_hdr(self, signal: Option<bool>, title: &str, allow_hints: bool) -> bool {
        // Explicit transfer signals take precedence over names, including explicit SDR.
        if let Some(hdr) = signal {
            return self != Self::Browser && hdr;
        }
        match self {
            Self::Mpv if title.starts_with("[RockyKit SDR] ") => false,
            Self::Mpv if title.starts_with("[RockyKit HDR] ") => true,
            Self::Browser => title.contains("\u{27E6}HDR\u{27E7}"),
            _ if allow_hints => title_hint(title),
            _ => false,
        }
    }
}

// Adapted from Huedra's title tokenization, Apache-2.0. See THIRD-PARTY-NOTICES.md.
fn title_hint(title: &str) -> bool {
    let mut previous = "";
    for word in title
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        if ["hdr", "hdr10", "hdr10plus", "dovi", "hlg"]
            .iter()
            .any(|tag| word.eq_ignore_ascii_case(tag))
            || (previous.eq_ignore_ascii_case("dolby") && word.eq_ignore_ascii_case("vision"))
        {
            return true;
        }
        previous = word;
    }
    false
}

#[derive(Default)]
pub struct Ownership {
    leases: BTreeMap<String, Instant>,
    manual_override: BTreeSet<String>,
    refused: BTreeSet<String>,
}

const SETTLE: Duration = Duration::from_secs(2);
// Keep actions explicit so Windows can report success, refusal or a disconnected monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Enable,
    Restore,
}

impl Ownership {
    pub fn is_empty(&self) -> bool {
        self.leases.is_empty()
    }

    pub fn clear_overrides(&mut self) {
        self.manual_override.clear();
        self.refused.clear();
    }

    pub fn retain_requests(&mut self, wanted: &BTreeSet<String>) {
        self.manual_override.retain(|key| wanted.contains(key));
        self.refused.retain(|key| wanted.contains(key));
    }

    pub fn action(
        &mut self,
        id: &str,
        enabled: bool,
        wanted: bool,
        now: Instant,
    ) -> Option<Action> {
        if let Some(&until) = self.leases.get(id) {
            if !wanted && (enabled || now < until) {
                return Some(Action::Restore);
            }
            if !enabled && now >= until {
                self.leases.remove(id);
                if wanted {
                    self.manual_override.insert(id.to_owned());
                }
            }
            return None;
        }
        if wanted && !enabled && !self.manual_override.contains(id) && !self.refused.contains(id) {
            Some(Action::Enable)
        } else {
            None
        }
    }

    pub fn finished(&mut self, id: &str, action: Action, success: bool, now: Instant) {
        match (action, success) {
            (Action::Enable, true) => {
                self.leases.insert(id.to_owned(), now + SETTLE);
            }
            (Action::Enable, false) => {
                self.refused.insert(id.to_owned());
            }
            (Action::Restore, true) => {
                self.leases.remove(id);
            }
            (Action::Restore, false) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_signals_override_filename_guesses() {
        assert_eq!(Player::from_exe("Stremio.exe"), Some(Player::Stremio));
        let nuvio = Player::from_exe("NUVIO.exe").unwrap();
        assert!(nuvio.requests_hdr(Some(true), "Nuvio", false));
        assert!(!nuvio.requests_hdr(Some(false), "Example.Dolby.Vision", true));
        assert!(!nuvio.requests_hdr(None, "Nuvio", true));
        assert!(Player::Mpv.requests_hdr(None, "[RockyKit HDR] example", false));
        assert!(!Player::Mpv.requests_hdr(None, "[RockyKit SDR] Example.HDR10", true));
        assert!(!Player::Legacy.requests_hdr(None, "Example.HDRip", true));
        assert!(!Player::Legacy.requests_hdr(None, "Example.BT.2020.HEVC", true));
        assert!(Player::Legacy.requests_hdr(None, "Example.Dolby.Vision", true));
        assert!(Player::Browser.requests_hdr(None, "\u{27E6}HDR\u{27E7}", false));
    }

    #[test]
    fn only_restores_owned_displays_and_honours_manual_changes() {
        let mut state = Ownership::default();
        let now = Instant::now();
        assert_eq!(state.action("already on", true, true, now), None);
        assert_eq!(state.action("already on", true, false, now), None);
        assert_eq!(
            state.action("first", false, true, now),
            Some(Action::Enable)
        );
        state.finished("first", Action::Enable, true, now);
        assert_eq!(
            state.action("first", true, false, now),
            Some(Action::Restore)
        );
        state.finished("first", Action::Restore, false, now);
        assert!(!state.is_empty());
        let later = now + SETTLE;
        assert_eq!(state.action("first", false, true, later), None);
        assert_eq!(state.action("first", false, true, later), None);
        state.retain_requests(&BTreeSet::new());
        assert_eq!(
            state.action("first", false, true, later),
            Some(Action::Enable)
        );
        state.finished("first", Action::Enable, false, later);
        assert_eq!(state.action("first", false, true, later), None);
    }
}
