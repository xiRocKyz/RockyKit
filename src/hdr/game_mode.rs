use super::{InstalledGame, Preferences, same_path, valid_game};
use crate::{GameBinding, HdrChoice, Workbench};
use serde::{Deserialize, Serialize};
use slint::{Model, ModelRc, VecModel};
use std::path::Path;

mod choices;
mod effects;
mod hardware;
mod windows;
pub(super) use windows::Guard;

const MAX_KEYS: usize = 24;
const QUICK: [&str; 6] = [
    "Win",
    "Alt+Tab",
    "Alt+F4",
    "Shift+Tab",
    "Ctrl+Esc",
    "Caps Lock",
];
const CTRL: u8 = 1;
const ALT: u8 = 2;
const SHIFT: u8 = 4;
const WIN: u8 = 8;
const WIN_KEY: u8 = 0x5b;
const MODIFIERS: [(u8, &str); 4] = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (WIN, "Win")];
const KEYS: &[(u8, &str)] = &[
    (4, "Middle Mouse"),
    (5, "Mouse4"),
    (6, "Mouse5"),
    (8, "Backspace"),
    (9, "Tab"),
    (13, "Enter"),
    (19, "Pause"),
    (20, "Caps Lock"),
    (27, "Esc"),
    (32, "Space"),
    (33, "Page Up"),
    (34, "Page Down"),
    (35, "End"),
    (36, "Home"),
    (37, "Left"),
    (38, "Up"),
    (39, "Right"),
    (40, "Down"),
    (44, "Print Screen"),
    (45, "Insert"),
    (46, "Delete"),
    (WIN_KEY, "Win"),
    (93, "Menu"),
    (106, "Num *"),
    (107, "Num Plus"),
    (109, "Num -"),
    (110, "Num ."),
    (111, "Num /"),
    (144, "Num Lock"),
    (145, "Scroll Lock"),
    (173, "Mute"),
    (174, "Volume Down"),
    (175, "Volume Up"),
    (176, "Next Track"),
    (177, "Previous Track"),
    (179, "Play Pause"),
    (186, ";"),
    (187, "="),
    (188, ","),
    (189, "-"),
    (190, "."),
    (191, "/"),
    (192, "\u{60}"),
    (219, "["),
    (220, "\\"),
    (221, "]"),
    (222, "'"),
];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    global: Vec<String>,
    actions: Vec<String>,
    profiles: Vec<Profile>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Profile {
    #[serde(default)]
    actions: Vec<String>,
    exe: String,
    inherit: bool,
    keys: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chord {
    key: u8,
    mods: u8,
}

fn parse(value: &str) -> Option<(Chord, String)> {
    if value.len() > 64 || !value.is_ascii() {
        return None;
    }
    let mut fields = value.split('+').map(str::trim);
    let last = fields.next_back()?;
    let mut mods = 0;
    for token in fields {
        let &(mask, _) = MODIFIERS
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(token))?;
        if mods & mask != 0 {
            return None;
        }
        mods |= mask;
    }
    let raw = last.to_ascii_uppercase();
    let (key, name) = if raw.len() == 1 && raw.as_bytes()[0].is_ascii_alphanumeric() {
        (raw.as_bytes()[0], raw)
    } else if let Some(n) = raw
        .strip_prefix('F')
        .and_then(|x| x.parse::<u8>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        (111 + n, format!("F{n}"))
    } else if let Some(n) = raw
        .strip_prefix("NUM")
        .and_then(|x| x.trim().parse::<u8>().ok())
        .filter(|n| *n <= 9)
    {
        (96 + n, format!("Num {n}"))
    } else {
        let compact = raw.replace(' ', "");
        let normalized = match compact.as_str() {
            "WINDOWS" | "LWIN" | "RWIN" => "WIN",
            "ESCAPE" => "ESC",
            "DEL" => "DELETE",
            "RETURN" => "ENTER",
            "MOUSE3" => "MIDDLEMOUSE",
            _ => &compact,
        };
        let &(code, name) = KEYS
            .iter()
            .find(|(_, name)| name.replace(' ', "").eq_ignore_ascii_case(normalized))?;
        (code, name.to_owned())
    };
    if (key == WIN_KEY && mods != 0)
        || (key == 27 && mods == (CTRL | SHIFT))
        || (key == 46 && mods == (CTRL | ALT))
        || (key == b'L' && mods == WIN)
    {
        return None;
    }
    let mut label = String::new();
    for (bit, token) in MODIFIERS {
        if mods & bit != 0 {
            label.push_str(token);
            label.push('+');
        }
    }
    label.push_str(&name);
    Some((Chord { key, mods }, label))
}

fn channel(action: &str) -> &str {
    action.split_once(':').map_or(action, |p| p.0)
}
pub(super) fn allowed_target(path: &str) -> bool {
    let p = Path::new(path);
    valid_game(path)
        && !path.starts_with(['\\', '/'])
        && ![
            "explorer.exe",
            "rockykit.exe",
            "winlogon.exe",
            "taskmgr.exe",
            "cmd.exe",
            "powershell.exe",
            "pwsh.exe",
            "conhost.exe",
            "windowsterminal.exe",
        ]
        .iter()
        .any(|name| p.file_name().is_some_and(|s| s.eq_ignore_ascii_case(name)))
        && !std::env::var_os("SystemRoot").is_some_and(|root| {
            path.to_lowercase()
                .starts_with(&root.to_string_lossy().to_lowercase())
        })
}
impl Settings {
    pub(crate) fn remove_layout(&mut self, name: &str) {
        let id = format!("screen:{name}");
        self.actions.retain(|a| a != &id);
        for p in &mut self.profiles {
            p.actions.retain(|a| a != &id)
        }
    }
    pub fn empty(&self) -> bool {
        !self.enabled
            && self.global.is_empty()
            && self.profiles.is_empty()
            && self.actions.is_empty()
    }
    pub fn validate(&mut self) {
        fn clean(keys: &mut Vec<String>) {
            keys.retain(|name| parse(name).is_some_and(|(_, key)| key == *name));
            keys.truncate(MAX_KEYS);
        }
        clean(&mut self.global);
        fn sanitize(actions: &mut Vec<String>, local: bool) {
            actions.retain(|a| {
                effects::OPTIONS.iter().any(|x| x.0 == a)
                    || choices::valid(a)
                    || local && choices::muted(a)
                    || a == "reopen"
                    || a.strip_prefix("close:").is_some_and(allowed_target)
                    || a.len() < 512
                        && !a.contains('\0')
                        && matches!(channel(a), "mic" | "out" | "screen")
                        && a.contains(':')
            });
            actions.sort();
            actions.dedup_by(|a, b| channel(a) == channel(b));
        }
        sanitize(&mut self.actions, false);
        self.profiles.retain(|profile| valid_game(&profile.exe));
        self.profiles.truncate(super::MAX_GAMES);
        for profile in &mut self.profiles {
            sanitize(&mut profile.actions, true);
            clean(&mut profile.keys)
        }
    }
    pub fn active(&self) -> bool {
        self.enabled
            && (self.discover()
                || self
                    .profiles
                    .iter()
                    .any(|game| !game.keys.is_empty() || !game.actions.is_empty()))
    }
    pub fn discover(&self) -> bool {
        self.enabled && (!self.global.is_empty() || !self.actions.is_empty())
    }
    fn actions<'a>(&'a self, path: &str, known: impl FnOnce() -> bool) -> Vec<String> {
        if !self.enabled {
            return vec![];
        }
        if let Some(p) = self.profiles.iter().find(|p| same_path(&p.exe, path)) {
            let mut result = p.actions.clone();
            if p.inherit {
                for a in &self.actions {
                    if a == "reopen" && p.actions.iter().any(|item| item.starts_with("close:")) {
                        continue;
                    }
                    if !result.iter().any(|item| {
                        channel(item) == channel(a)
                            || choices::chord(a).is_some_and(|m| choices::chord(item) == Some(m))
                    }) {
                        result.push(a.clone())
                    }
                }
            }
            return result;
        }
        if !self.actions.is_empty() && known() {
            return self.actions.clone();
        }
        vec![]
    }
    fn rules<'a>(
        &'a self,
        path: &str,
        known: impl FnOnce() -> bool,
    ) -> (&'a [String], &'a [String]) {
        if !self.enabled {
            return (&[], &[]);
        }
        if let Some(profile) = self.profiles.iter().find(|game| same_path(&game.exe, path)) {
            return (
                if profile.inherit { &self.global } else { &[] },
                &profile.keys,
            );
        }
        if !self.global.is_empty() && known() {
            (&self.global, &[])
        } else {
            (&[], &[])
        }
    }
}

fn known_game(prefs: &Preferences, games: &[InstalledGame], path: &str) -> bool {
    prefs.watches_game(path)
        || games.iter().any(|game| {
            if let Some(exe) = &game.executable {
                same_path(exe, path)
            } else {
                game.contains_executable(path)
            }
        })
}

pub fn refresh(ui: &Workbench, prefs: &Settings) {
    let scope = ui.get_game_scope();
    let profile = prefs.profiles.iter().find(|p| p.exe == scope.as_str());
    if profile.is_none() {
        ui.set_game_scope("".into());
    }
    ui.set_game_enabled(prefs.enabled);
    ui.set_game_error(
        prefs.active() && (super::agent::window().is_null() || super::agent::game_error()),
    );
    ui.set_game_inherit(profile.is_some_and(|p| p.inherit));
    ui.set_game_profiles(ModelRc::new(VecModel::from(
        prefs
            .profiles
            .iter()
            .map(|p| {
                let name = Path::new(&p.exe)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&p.exe);
                HdrChoice {
                    id: p.exe.as_str().into(),
                    name: name.into(),
                    selected: scope == p.exe.as_str(),
                    executable: p.exe.as_str().into(),
                }
            })
            .collect::<Vec<_>>(),
    )));
    let keys = profile.map_or(&prefs.global, |p| &p.keys);
    let inherit = profile.is_some_and(|p| p.inherit);
    let actions = profile.map_or(&prefs.actions, |p| &p.actions);
    choices::refresh(ui, actions, inherit.then_some(prefs.actions.as_slice()));
    let inherited_close = inherit
        && !actions.iter().any(|a| a.starts_with("close:"))
        && prefs.actions.iter().any(|a| a.starts_with("close:"));
    let close_actions = if inherited_close {
        &prefs.actions
    } else {
        actions
    };
    ui.set_background_inherited(inherited_close);
    ui.set_background_target(
        close_actions
            .iter()
            .find_map(|a| a.strip_prefix("close:"))
            .unwrap_or_default()
            .into(),
    );
    ui.set_background_reopen(close_actions.iter().any(|a| a == "reopen"));
    let devices = ui.get_game_devices();
    for (i, mut d) in devices.iter().enumerate() {
        let inherited = inherit
            && !actions.iter().any(|a| channel(a) == channel(&d.id))
            && prefs.actions.iter().any(|a| a == d.id.as_str());
        let enabled = inherited || actions.iter().any(|a| a == d.id.as_str());
        if enabled != d.selected || inherited != !d.executable.is_empty() {
            d.selected = enabled;
            d.executable = if inherited {
                "Global".into()
            } else {
                "".into()
            };
            devices.set_row_data(i, d)
        }
    }
    ui.set_game_effects(ModelRc::new(VecModel::from(
        effects::OPTIONS
            .iter()
            .map(|&(key, label)| {
                let inherited = inherit && prefs.actions.iter().any(|a| a == key);
                HdrChoice {
                    id: key.into(),
                    name: label.into(),
                    selected: inherited || actions.iter().any(|a| a == key),
                    executable: if inherited {
                        "Global".into()
                    } else {
                        "".into()
                    },
                }
            })
            .collect::<Vec<_>>(),
    )));
    let from_global = |key: &str| inherit && prefs.global.iter().any(|k| k == key);
    let mut rules = Vec::new();
    if inherit {
        for key in &prefs.global {
            rules.push(GameBinding {
                name: key.as_str().into(),
                inherited: true,
                selected: true,
            });
        }
    }
    for key in keys {
        if !from_global(key) {
            rules.push(GameBinding {
                name: key.as_str().into(),
                inherited: false,
                selected: true,
            });
        }
    }
    ui.set_game_rules(ModelRc::new(VecModel::from(rules)));
    ui.set_game_quick(ModelRc::new(VecModel::from(
        QUICK
            .map(|key| {
                let inherited = from_global(key);
                GameBinding {
                    name: key.into(),
                    inherited,
                    selected: inherited || keys.iter().any(|k| k == key),
                }
            })
            .to_vec(),
    )));
}

pub fn edit(
    ui: &Workbench,
    prefs: &mut Settings,
    action: &str,
    value: &str,
) -> Result<bool, &'static str> {
    ui.set_notice("".into());
    let scope = ui.get_game_scope();
    let pos = prefs.profiles.iter().position(|p| p.exe == scope.as_str());
    match action {
        "hdr-guard-toggle" => prefs.enabled = !prefs.enabled,
        "hdr-guard-setting" | "hdr-guard-pad-reset" | "hdr-guard-pad" => {
            choices::edit(ui, prefs, pos, action, value)?
        }
        "hdr-guard-devices" => {
            ui.set_game_hardware(ModelRc::default());
            ui.set_game_devices(ModelRc::new(VecModel::from(
                crate::utility::device_choices(),
            )));
            refresh(ui, prefs);
            return Ok(false);
        }
        "hdr-guard-close" | "hdr-guard-reopen" | "hdr-guard-unset" => {
            let actions = if let Some(i) = pos {
                &mut prefs.profiles[i].actions
            } else {
                &mut prefs.actions
            };
            if action == "hdr-guard-close" {
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a background application")
                    .add_filter("Applications", &["exe"])
                    .pick_file()
                else {
                    return Ok(false);
                };
                let name = path
                    .to_str()
                    .filter(|s| allowed_target(s))
                    .ok_or("Choose a regular desktop application outside Windows.")?;
                if !crate::utility::confirm(
                    "Enable close requests",
                    &format!(
                        "Ask {} to close whenever the selected game profile activates? Save any edits first. Some apps may discard unsaved changes.",
                        path.display()
                    ),
                ) {
                    return Ok(false);
                }
                actions.retain(|a| !a.starts_with("close:") && a != "reopen");
                actions.push(format!("close:{name}"));
            } else if action == "hdr-guard-unset" {
                actions.retain(|a| !a.starts_with("close:") && a != "reopen");
            } else if actions.iter().any(|a| a == "reopen") {
                actions.retain(|a| a != "reopen")
            } else if actions.iter().any(|a| a.starts_with("close:")) {
                actions.push("reopen".into())
            }
        }
        "hdr-guard-clear" | "hdr-guard-device" => {
            let actions = if let Some(i) = pos {
                &mut prefs.profiles[i].actions
            } else {
                &mut prefs.actions
            };
            if action == "hdr-guard-clear" {
                actions.retain(|a| !matches!(channel(a), "mic" | "out" | "screen"))
            } else if ui.get_game_devices().iter().any(|d| d.id == value) {
                let remove = actions.iter().any(|a| a == value);
                actions.retain(|a| channel(a) != channel(value));
                if !remove {
                    actions.push(value.into())
                }
            }
        }
        "hdr-guard-select" => {
            if value.is_empty() || prefs.profiles.iter().any(|p| p.exe == value) {
                ui.set_game_scope(value.into());
                ui.set_game_input("".into());
                refresh(ui, prefs);
            }
            return Ok(false);
        }
        "hdr-guard-game" => {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Choose a game executable")
                .add_filter("Game executable", &["exe"])
                .pick_file()
            else {
                return Ok(false);
            };
            let file = path
                .to_str()
                .filter(|p| valid_game(p))
                .ok_or("Choose a valid game executable.")?;
            if let Some(p) = prefs.profiles.iter().find(|p| same_path(file, &p.exe)) {
                ui.set_game_scope(p.exe.as_str().into());
                ui.set_game_input("".into());
                refresh(ui, prefs);
                return Ok(false);
            }
            if prefs.profiles.len() >= super::MAX_GAMES {
                return Err("You can add up to 24 game profiles.");
            }
            prefs.profiles.push(Profile {
                actions: vec![],
                exe: file.into(),
                inherit: true,
                keys: vec![],
            });
            ui.set_game_scope(file.into());
            ui.set_game_input("".into());
        }
        "hdr-guard-effect" if effects::OPTIONS.iter().any(|a| a.0 == value) => {
            let actions = if let Some(i) = pos {
                &mut prefs.profiles[i].actions
            } else {
                &mut prefs.actions
            };
            if actions.iter().any(|a| a == value) {
                actions.retain(|a| a != value)
            } else {
                actions.push(value.to_string())
            }
        }
        "hdr-guard-remove-game" => {
            prefs.profiles.remove(pos.ok_or("Select a game first.")?);
            ui.set_game_scope("".into());
            ui.set_game_input("".into());
        }
        "hdr-guard-inherit" => {
            let p = &mut prefs.profiles[pos.ok_or("Select a game first.")?];
            p.inherit = !p.inherit;
        }
        "hdr-guard-add" | "hdr-guard-remove" | "hdr-guard-quick" => {
            let (_, label) = parse(value).ok_or(
                "Enter a key or shortcut like F1, Win, Mouse4 or Ctrl+Shift+G. Recovery shortcuts are reserved.",
            )?;
            let keys = if scope.is_empty() {
                &mut prefs.global
            } else {
                let p = &mut prefs.profiles[pos.ok_or("Select a game first.")?];
                if action != "hdr-guard-remove" && p.inherit && prefs.global.contains(&label) {
                    return Err("This shortcut already applies globally.");
                }
                &mut p.keys
            };
            if action == "hdr-guard-remove"
                || (action == "hdr-guard-quick" && keys.contains(&label))
            {
                keys.retain(|key| key != &label);
            } else {
                if keys.contains(&label) {
                    return Err("This shortcut is already blocked.");
                }
                if keys.len() >= MAX_KEYS {
                    return Err("Each profile supports up to 24 shortcuts.");
                }
                keys.push(label);
                ui.set_game_input("".into());
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_apps_require_ordinary_paths_and_explicit_reopen() {
        assert!(!allowed_target(r"C:\Windows\explorer.exe"));
        assert!(!allowed_target("cmd.exe"));
        let mut mode = Settings {
            enabled: true,
            actions: vec!["reopen".into(), r"close:C:\Apps\First.exe".into()],
            ..Default::default()
        };
        mode.profiles.push(Profile {
            exe: r"C:\Games\Game.exe".into(),
            inherit: true,
            actions: vec![r"close:C:\Apps\Second.exe".into()],
            keys: vec![],
        });
        mode.validate();
        assert_eq!(
            mode.actions(r"C:\Games\Game.exe", || true),
            [r"close:C:\Apps\Second.exe"]
        );
    }
    #[test]
    fn parses_exact_combinations_and_reserves_recovery() {
        assert_eq!(
            parse("shift + ctrl + f10").unwrap(),
            (
                Chord {
                    key: 121,
                    mods: CTRL | SHIFT
                },
                "Ctrl+Shift+F10".into()
            )
        );
        assert_eq!(parse("windows").unwrap().0.key, WIN_KEY);
        assert_eq!(parse("alt+Mouse4").unwrap().0.key, 5);
        for bad in [
            "",
            "Ctrl",
            "Ctrl+Ctrl+A",
            "X+Y",
            "F25",
            "Ctrl+Alt+Del",
            "Ctrl+Shift+Esc",
            "Win+L",
            "Alt+Win",
            "left mouse",
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
        for key in QUICK {
            assert_eq!(parse(key).unwrap().1, key);
        }
    }
    #[test]
    fn overrides_are_independent_of_display_settings() {
        let mut prefs = Preferences::default();
        let exe = r"C:\Games\Demo.exe";
        let mode = &mut prefs.game_mode;
        mode.enabled = true;
        mode.global.push("Win".into());
        mode.profiles.push(Profile {
            actions: vec!["clip".into()],
            exe: exe.into(),
            inherit: false,
            keys: vec!["Alt+F4".into()],
        });
        assert_eq!(mode.rules(exe, || true).0.len(), 0);
        assert_eq!(mode.rules(exe, || false).1.len(), 1);
        assert_eq!(mode.rules("other", || true).0.len(), 1);
        assert_eq!(mode.rules("desktop", || false), (&[][..], &[][..]));
        mode.profiles[0].inherit = true;
        mode.actions.push("mouse".into());
        assert_eq!(mode.actions(exe, || false), ["clip", "mouse"]);
        assert!(mode.actions("desktop", || false).is_empty());
        assert_eq!(mode.rules(&exe.to_lowercase(), || false).0.len(), 1);
        assert!(!prefs.enabled);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        prefs.save(&path).unwrap();
        let loaded = Preferences::load(&path);
        assert!(loaded.game_mode.active());
        assert!(!loaded.enabled);
        assert!(
            serde_json::from_str::<Preferences>("{}")
                .unwrap()
                .game_mode
                .empty()
        );
    }
}
