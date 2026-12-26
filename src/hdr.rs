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
pub(crate) mod display;
#[cfg(windows)]
pub(crate) mod game_mode;
#[cfg(windows)]
mod graphics;
#[cfg(windows)]
pub(crate) mod launch;
#[cfg(windows)]
mod library;
#[cfg(windows)]
mod media;
#[cfg(windows)]
mod mods;
#[cfg(windows)]
mod player_setup;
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
    #[cfg(windows)]
    #[serde(skip_serializing_if = "crate::utility::automation::Rules::empty")]
    pub rules: crate::utility::automation::Rules,
    #[cfg(windows)]
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub window_layouts: BTreeMap<String, crate::utility::layouts::Layout>,
    #[cfg(windows)]
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layouts: BTreeMap<String, crate::utility::screens::Layout>,
    #[cfg(windows)]
    #[serde(skip_serializing_if = "game_mode::Settings::empty")]
    pub game_mode: game_mode::Settings,
    pub enabled: bool,
    pub title_hints: bool,
    pub video_labels_disabled: bool,
    pub video_players: Vec<String>,
    pub video_disabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nuvio_playback: Option<bool>,
    pub steam_hdr_disabled: bool,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub excluded_steam_ids: BTreeSet<u32>,
    pub games: Vec<String>,
    pub installed_games: Vec<InstalledGame>,
    pub mode: Mode,
    pub fullscreen_video: bool,
    pub streaming_sites: BTreeSet<StreamingSite>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub audio_keys: bool,
    pub shortcuts: bool,
    #[cfg(windows)]
    pub shortcut_keys: hdr_core::shortcut::Shortcuts,
    pub rtx_video: bool,
    pub game_timing: BTreeMap<String, GameTiming>,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameTiming {
    pub start_seconds: u16,
    pub stop_seconds: u16,
}

impl GameTiming {
    pub const MAX_SECONDS: u16 = 120;
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledGame {
    pub name: String,
    pub directory: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executable: Option<String>,
}

impl InstalledGame {
    fn valid(&self) -> bool {
        use std::path::Component;
        let path = Path::new(&self.directory);
        !self.name.is_empty()
            && self.name.len() <= 256
            && self.directory.len() <= 2048
            && path.is_absolute()
            && path
                .components()
                .any(|part| matches!(part, Component::Normal(_)))
            && !path
                .components()
                .any(|part| matches!(part, Component::ParentDir))
    }

    pub fn contains_executable(&self, executable: &str) -> bool {
        // Adapted from Huedra's installed-game matching (Apache-2.0).
        const HELPERS: &[&str] = &[
            "unins",
            "crashreport",
            "crashhandler",
            "crashpad",
            "vc_redist",
            "vcredist",
            "dxsetup",
            "dotnetfx",
            "ue4prereqsetup",
            "easyanticheat_setup",
            "unitycrashhandler",
        ];
        let Some(relative) = executable.get(self.directory.len()..) else {
            return false;
        };
        if !relative.starts_with(['\\', '/']) {
            return false;
        }
        if Path::new(relative)
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                HELPERS.iter().any(|prefix| {
                    name.get(..prefix.len())
                        .is_some_and(|part| part.eq_ignore_ascii_case(prefix))
                })
            })
        {
            return false;
        }
        executable
            .get(..self.directory.len())
            .is_some_and(|directory| same_path(directory, &self.directory))
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    #[default]
    Automatic,
    Primary,
    All,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Automatic, Self::Primary, Self::All];
    pub fn next(self) -> Self {
        match self {
            Self::Automatic => Self::Primary,
            Self::Primary => Self::All,
            Self::All => Self::Automatic,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Primary => "Always HDR on primary display",
            Self::All => "Always HDR on all displays",
        }
    }
}

// The Huedra extension uses these keys in its window-title protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StreamingSite {
    Netflix,
    DisneyPlus,
    PrimeVideo,
    HboMax,
    AppleTv,
}

impl StreamingSite {
    pub const ALL: [Self; 5] = [
        Self::Netflix,
        Self::DisneyPlus,
        Self::PrimeVideo,
        Self::HboMax,
        Self::AppleTv,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Netflix => "Netflix",
            Self::DisneyPlus => "Disney+",
            Self::PrimeVideo => "Prime Video",
            Self::HboMax => "HBO Max",
            Self::AppleTv => "Apple TV",
        }
    }

    pub fn toggle_in(self, preferences: &mut Preferences) {
        if !preferences.streaming_sites.remove(&self) {
            preferences.streaming_sites.insert(self);
        }
    }

    fn in_title(title: &str) -> Option<Self> {
        let (_, marker) = title.split_once("\u{27E6}Video ")?;
        match marker.split_once('\u{27E7}')?.0 {
            "netflix" => Some(Self::Netflix),
            "disney-plus" => Some(Self::DisneyPlus),
            "prime-video" => Some(Self::PrimeVideo),
            "hbo-max" => Some(Self::HboMax),
            "apple-tv" => Some(Self::AppleTv),
            _ => None,
        }
    }
}

impl Preferences {
    pub fn toggle_hdr(&mut self) {
        self.enabled = !self.enabled;
        self.enable_playback();
    }

    pub fn toggle_video(&mut self) {
        self.video_disabled = !self.video_disabled;
        self.enable_playback();
    }

    fn enable_playback(&mut self) {
        // Existing enabled profiles need an explicit action before adding a backend.
        if self.enabled && !self.video_disabled {
            self.nuvio_playback.get_or_insert(true);
        }
    }

    pub fn nuvio_selected(&self) -> bool {
        self.nuvio_playback
            .unwrap_or(!self.enabled || self.video_disabled)
    }

    pub fn toggle_nuvio(&mut self) {
        self.nuvio_playback = Some(!self.nuvio_selected());
    }

    #[cfg(windows)]
    pub fn use_nuvio(&self) -> bool {
        self.enabled && !self.video_disabled && self.nuvio_playback == Some(true)
    }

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
        #[cfg(windows)]
        prefs.game_mode.validate();
        #[cfg(windows)]
        prefs.rules.validate();
        prefs.games.retain(|game| valid_game(game));
        prefs.video_players.retain(|path| valid_game(path));
        prefs.video_players.truncate(MAX_GAMES);
        prefs.games.truncate(MAX_GAMES);
        prefs.installed_games.retain(InstalledGame::valid);
        prefs
            .installed_games
            .truncate(MAX_GAMES - prefs.games.len());
        let mut timing = std::mem::take(&mut prefs.game_timing);
        timing.retain(|key, value| {
            (prefs.games.contains(key)
                || prefs
                    .installed_games
                    .iter()
                    .any(|game| game.directory == *key))
                && value.start_seconds <= GameTiming::MAX_SECONDS
                && value.stop_seconds <= GameTiming::MAX_SECONDS
        });
        prefs.game_timing = timing;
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

    pub fn game_count(&self) -> usize {
        self.games.len() + self.installed_games.len()
    }

    pub fn watches_game(&self, executable: &str) -> bool {
        self.game_id(executable).is_some()
    }

    pub fn game_id(&self, executable: &str) -> Option<&str> {
        self.games
            .iter()
            .find(|path| same_path(path, executable))
            .map(String::as_str)
            .or_else(|| {
                self.installed_games
                    .iter()
                    .filter(|game| game.contains_executable(executable))
                    .max_by_key(|game| game.directory.len())
                    .map(|game| game.directory.as_str())
            })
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
    left.eq_ignore_ascii_case(right)
        || (!left.is_ascii() || !right.is_ascii()) && left.to_lowercase() == right.to_lowercase()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    Mpv,
    Embedded,
    Stremio,
    Nuvio,
    Legacy,
    Browser,
    Custom,
}

impl Player {
    pub fn from_exe(name: &str) -> Option<Self> {
        let mut buffer = [0u8; 48];
        let name_bytes = buffer.get_mut(..name.len())?;
        name_bytes.copy_from_slice(name.as_bytes());
        name_bytes.make_ascii_lowercase();
        match std::str::from_utf8(name_bytes).ok()? {
            "mpv.exe" | "mpvnet.exe" | "mpv.com" | "mpv-1.exe" | "mpv-2.exe" | "mpvqt.exe"
            | "mpv-git.exe" => Some(Self::Mpv),
            "stremio.exe" | "stremio-shell.exe" | "stremio-shell-ng.exe" => Some(Self::Stremio),
            "nuvio.exe" | "nuvio-player.exe" | "nuviodesktop.exe" => Some(Self::Nuvio),
            "vlc.exe"
            | "mpc-hc.exe"
            | "mpc-hc64.exe"
            | "mpc-be.exe"
            | "mpc-be64.exe"
            | "potplayer.exe"
            | "potplayer64.exe"
            | "potplayermini.exe"
            | "potplayermini64.exe"
            | "kodi.exe"
            | "smplayer.exe"
            | "jellyfinmediaplayer.exe"
            | "plex.exe"
            | "plex htpc.exe"
            | "wmplayer.exe"
            | "mplayerc.exe"
            | "mediaplayer.exe"
            | "video.ui.exe"
            | "kmplayer.exe"
            | "kmplayer64.exe"
            | "gom.exe"
            | "gom64.exe"
            | "mpc-hc_x64.exe"
            | "mpc-be_x64.exe"
            | "mpc-hc_x86.exe"
            | "mpc-be_x86.exe"
            | "mpc-hc-arm64.exe"
            | "jellyfin desktop.exe"
            | "jellyfindesktop.exe"
            | "plex media player.exe"
            | "emby.theater.exe"
            | "emby theater.exe"
            | "5kplayer.exe"
            | "bomi.exe"
            | "haruna.exe"
            | "qtplayer.exe"
            | "powerdvd.exe"
            | "zoomplayer.exe"
            | "zplayer.exe"
            | "windowsmediaplayer.exe"
            | "mpc-hc_nvo.exe" => Some(Self::Legacy),
            "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe"
            | "vivaldi.exe" | "librewolf.exe" | "waterfox.exe" | "zen.exe" | "chromium.exe"
            | "floorp.exe" => Some(Self::Browser),
            _ => None,
        }
    }

    pub fn requests_hdr(self, signal: Option<bool>, title: &str, allow_hints: bool) -> bool {
        // Explicit transfer signals take precedence over names, including explicit SDR.
        if let Some(hdr) = signal {
            return self != Self::Browser && hdr;
        }
        let label = || allow_hints && media_label_hdr(title);
        match self {
            Self::Mpv | Self::Stremio => mpv_marker(title).unwrap_or_else(label),
            Self::Browser => title.contains("\u{27E6}HDR\u{27E7}"),
            Self::Nuvio | Self::Embedded => false,
            _ => label(),
        }
    }

    pub fn video_wants_hdr(
        self,
        signal: Option<bool>,
        title: &str,
        fullscreen: bool,
        prefs: &Preferences,
    ) -> bool {
        if self == Self::Browser
            && fullscreen
            && StreamingSite::in_title(title)
                .is_some_and(|site| prefs.streaming_sites.contains(&site))
        {
            return true;
        }
        (!prefs.fullscreen_video || fullscreen)
            && self.requests_hdr(signal, title, !prefs.video_labels_disabled)
    }
}

fn mpv_marker(title: &str) -> Option<bool> {
    if title.starts_with("[RockyKit SDR] ") {
        Some(false)
    } else if title.starts_with("[RockyKit HDR] ") {
        Some(true)
    } else {
        None
    }
}

// Compact release labels can join formats without spaces. Ordinary folder
// names (even "HDR10") must not qualify the file below them.
fn release_separator(left: &str, right: &str) -> bool {
    let separator = |c: char| !c.is_ascii_alphanumeric();
    let a = left.rsplit(separator).next().unwrap_or("");
    let b = right.split(separator).next().unwrap_or("");
    let token = |s: &str| {
        [
            "2160p", "1080p", "4k", "uhd", "hevc", "h265", "av1", "dv", "hdr", "hdr10", "hlg",
            "dovi", "sdr",
        ]
        .iter()
        .any(|v| s.eq_ignore_ascii_case(v))
    };
    token(a) && token(b) && left.contains([' ', '.', '[', '('])
}

// Adapted from the upstream title tokenization. Ignore URL parameters, directories and SDR conversions.
fn media_label_hdr(label: &str) -> bool {
    media_label_range(label) == Some(true)
}

fn media_label_range(label: &str) -> Option<bool> {
    let (name, path) = if let Some((_, url)) = label.split_once("://") {
        let url = url.split(['?', '#']).next()?;
        let (_, path) = url.split_once('/')?;
        (path.rsplit('/').next()?, true)
    } else if label.contains('\\')
        || label.starts_with('/')
        || label.as_bytes().get(1) == Some(&b':') && label.contains('/')
        || label.match_indices('/').any(|(i, _)| {
            let left = &label[..i];
            let right = &label[i + 1..];
            !(left.ends_with(' ') && right.starts_with(' ') || release_separator(left, right))
        })
    {
        (label.rsplit(['/', '\\']).next()?, true)
    } else {
        (label, false)
    };
    let decoded = name
        .contains('%')
        .then(|| crate::text_tools::render("url-codec", name, "", 1).ok())
        .flatten();
    let name = decoded.as_deref().unwrap_or(name);
    let name = if path {
        name.rsplit(['/', '\\']).next()?
    } else {
        name
    };
    let mut previous = "";
    let mut hdr = false;
    let mut video_resolution = false;
    for word in name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        let marker = [
            "hdr",
            "hdr10",
            "hdr10plus",
            "hlg",
            "dovi",
            "dolbyvision",
            "dvhdr",
            "dvhdr10",
            "dvhdr10plus",
            "dovihdr",
            "dvhe",
            "dvh1",
            "dvav",
            "dva1",
            "dav1",
            "smpte2084",
            "st2084",
            "hdr10p",
            "dovihdr10",
            "dovihdr10plus",
            "hdr10dv",
            "hdrdv",
            "hdr10dovi",
            "hdr10plusdv",
            "bt2100pq",
            "bt2100hlg",
            "aribstdb67",
        ]
        .iter()
        .any(|s| word.eq_ignore_ascii_case(s))
            || previous.eq_ignore_ascii_case("dolby") && word.eq_ignore_ascii_case("vision")
            || ["smpte", "st"]
                .iter()
                .any(|tag| previous.eq_ignore_ascii_case(tag))
                && word == "2084"
            || word.eq_ignore_ascii_case("pq")
                && (video_resolution
                    || ["bt2100", "bt2020", "2100", "2020", "transfer"]
                        .iter()
                        .any(|tag| previous.eq_ignore_ascii_case(tag)))
            || previous.eq_ignore_ascii_case("std") && word.eq_ignore_ascii_case("b67")
            || video_resolution && word.eq_ignore_ascii_case("dv");
        if previous.eq_ignore_ascii_case("tone") && word.eq_ignore_ascii_case("mapped")
            || [
                "sdr",
                "hdr2sdr",
                "tonemapped",
                "nonhdr",
                "nohdr",
                "fakesdr",
                "hdrtosdr",
                "hdr10tosdr",
                "hdr10sdr",
            ]
            .iter()
            .any(|s| word.eq_ignore_ascii_case(s))
            || marker
                && ["no", "non", "fake"]
                    .iter()
                    .any(|tag| previous.eq_ignore_ascii_case(tag))
        {
            return Some(false);
        }
        hdr |= marker;
        video_resolution |= ["1080p", "2160p", "4k", "uhd"]
            .iter()
            .any(|tag| word.eq_ignore_ascii_case(tag));
        previous = word;
    }
    hdr.then_some(true)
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

    pub fn retry_refusals(&mut self) {
        self.refused.clear();
    }

    pub fn manual_change(&mut self, id: &str) {
        self.leases.remove(id);
        self.refused.remove(id);
        self.manual_override.insert(id.to_owned());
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

    #[cfg(windows)]
    #[test]
    fn nuvio_requires_an_explicit_enable_and_remembers_an_opt_out() {
        let mut prefs: Preferences = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(!prefs.use_nuvio());
        prefs.toggle_hdr();
        assert!(!prefs.use_nuvio());
        assert!(prefs.nuvio_selected());
        prefs.toggle_hdr();
        assert!(prefs.use_nuvio());
        prefs.toggle_video();
        assert!(!prefs.use_nuvio());
        prefs.toggle_video();
        assert!(prefs.use_nuvio());
        prefs.toggle_nuvio();
        prefs.toggle_hdr();
        prefs.toggle_hdr();
        assert!(!prefs.use_nuvio());
        let mut fresh = Preferences::default();
        fresh.toggle_hdr();
        assert!(fresh.use_nuvio());
    }

    #[test]
    fn playback_signals_override_filename_guesses() {
        assert_eq!(Player::from_exe("Stremio.exe"), Some(Player::Stremio));
        assert_eq!(
            Player::from_exe("stremio-shell-ng.exe"),
            Some(Player::Stremio)
        );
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
    fn hdr_v1_defaults_preserve_playback_and_streaming_requires_opt_in() {
        let mut prefs: Preferences =
            serde_json::from_str(r#"{"enabled":true,"games":[]}"#).unwrap();
        let netflix = "\u{27E6}Video netflix\u{27E7} Movie";
        let hdr = "\u{27E6}HDR\u{27E7} Movie";
        assert!(prefs.mode == Mode::Automatic);
        assert!(!prefs.steam_hdr_disabled);
        assert!(prefs.excluded_steam_ids.is_empty());
        assert!(Player::Browser.video_wants_hdr(None, hdr, false, &prefs));
        assert!(!Player::Browser.video_wants_hdr(None, netflix, true, &prefs));
        prefs.streaming_sites.insert(StreamingSite::Netflix);
        assert!(Player::Browser.video_wants_hdr(None, netflix, true, &prefs));
        assert!(!Player::Browser.video_wants_hdr(None, netflix, false, &prefs));
        assert!(!Player::Legacy.video_wants_hdr(None, netflix, true, &prefs));
        prefs.fullscreen_video = true;
        assert!(!Player::Stremio.video_wants_hdr(Some(true), "", false, &prefs));
        assert!(Player::Stremio.video_wants_hdr(Some(true), "", true, &prefs));
        prefs.title_hints = true;
        assert!(!Player::Nuvio.video_wants_hdr(Some(false), "Example.HDR10", true, &prefs));
    }

    #[test]
    fn matches_only_explicit_playback_labels() {
        assert!(media_label_hdr(
            "https://test.invalid/video%20HDR10.mkv?token=ignored"
        ));
        assert!(media_label_hdr("Movie.Dolby.Vision.mkv"));
        assert!(media_label_hdr("Movie.HLG.mkv"));
        assert!(media_label_hdr("Movie.2160p.DV.WEB-DL.mkv"));
        assert!(media_label_hdr("Movie.DolbyVision.mkv"));
        assert!(media_label_hdr("Movie.dvh1.08.09.mp4"));
        assert!(!media_label_hdr("DV: A Film.mkv"));
        assert!(!media_label_hdr("DV A Film.2160p.mkv"));
        assert!(!media_label_hdr("Movie.2160p.DV.SDR.mkv"));
        assert!(!media_label_hdr(
            "https://test.invalid/hdr10/movie.mkv?label=hdr"
        ));
        assert!(!media_label_hdr("Movie.HDR10.Converted.SDR.mkv"));
        assert!(!media_label_hdr("Movie.2160p.HEVC.HDRip.mkv"));
        let mut prefs = Preferences::default();
        assert!(Player::Legacy.video_wants_hdr(
            None,
            "Movie.HDR10.mkv - VLC media player",
            false,
            &prefs
        ));
        assert!(Player::Custom.video_wants_hdr(None, "Movie.HLG.mkv", false, &prefs));
        assert!(!Player::Browser.video_wants_hdr(None, "What is HDR10?", false, &prefs));
        assert!(!Player::Legacy.video_wants_hdr(Some(false), "Movie.HDR10.mkv", false, &prefs));
        prefs.video_labels_disabled = true;
        assert!(!Player::Legacy.video_wants_hdr(None, "Movie.HDR10.mkv", false, &prefs));
        assert!(Player::Mpv.video_wants_hdr(Some(true), "", false, &prefs));
    }

    #[test]
    fn episode_labels_separate_explicit_hdr_sdr_and_missing_evidence() {
        for label in [
            "Example S01E01 · 2160p / HDR10+ / HEVC",
            "Example.S01E02.2160p.DVHDR10.HEVC.mkv",
            "Example S01E03 [SMPTE ST 2084]",
            "Example.2160p.DV/HDR10.HEVC",
            "Example.2160p.HDR10DV",
            "Example BT.2100 PQ",
            "Example ARIB STD-B67",
        ] {
            assert_eq!(media_label_range(label), Some(true), "{label}");
        }
        for label in [
            "Example S01E04 · 2160p / HDR to SDR / HEVC",
            "Example.S01E05.No.HDR10.mkv",
            "Example.S01E05.2160p.HDR10/SDR",
            "Example.HDR10.tone-mapped.mkv",
        ] {
            assert_eq!(media_label_range(label), Some(false), "{label}");
        }
        for label in [
            "Example S01E06 2160p 10-bit HEVC BT.2020",
            "https://hdr10.example.invalid",
            "https://test.invalid/hdr10/episode.mkv?source=HLG",
            "https://test.invalid/hdr10%2Fepisode.mkv",
            "C:/HDR10/episode.mkv",
            "/HDR10 / episode.mkv",
        ] {
            assert_eq!(media_label_range(label), None, "{label}");
        }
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
