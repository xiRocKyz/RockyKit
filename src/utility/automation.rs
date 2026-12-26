use super::{Report, Row};
use crate::{
    Workbench,
    hdr::{self, Preferences},
};
use serde::{Deserialize, Serialize};
use slint::{Model, ModelRc, VecModel};
use std::path::Path;
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Rules {
    pub enabled: bool,
    pub storage: bool,
    pub battery: bool,
    pub movies: bool,
    pub headphones: String,
    output_name: String,
    entries: Vec<Rule>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Rule {
    exe: String,
    action: String,
    title: String,
}

const OPTIONS: &[(&str, &str)] = &[
    ("running", "Keep awake while app runs"),
    ("awake", "Keep awake while focused"),
    ("pin", "Keep window on top"),
    ("power", "High performance power plan"),
    ("clip", "Confine cursor"),
    ("mouse", "Disable pointer acceleration"),
];
fn channel(action: &str) -> &str {
    action.split_once(':').map_or(action, |p| p.0)
}
impl Rules {
    pub(crate) fn empty(&self) -> bool {
        !self.enabled
            && self.entries.is_empty()
            && !self.movies
            && !self.storage
            && !self.battery
            && self.headphones.is_empty()
    }
    pub(crate) fn active(&self) -> bool {
        self.enabled && self.entries.iter().any(|r| r.action != "running")
    }
    pub(crate) fn has_running(&self) -> bool {
        self.enabled && self.entries.iter().any(|r| r.action == "running")
    }
    pub(crate) fn keeps_running(&self, path: &str) -> bool {
        self.enabled
            && self
                .entries
                .iter()
                .any(|r| r.action == "running" && hdr::same_path(&r.exe, path))
    }
    pub(crate) fn validate(&mut self) {
        if self.headphones.len() > 512
            || self.headphones.contains('\0')
            || self.output_name.len() > 512
            || self.headphones.is_empty()
        {
            self.headphones.clear();
            self.output_name.clear();
        }
        self.entries.retain(|r| {
            hdr::valid_game(&r.exe)
                && r.title.len() <= 512
                && r.action.len() <= 512
                && !r.action.contains('\0')
                && (OPTIONS.iter().any(|x| x.0 == r.action)
                    || r.action.contains(':')
                        && matches!(channel(&r.action), "mic" | "out" | "screen" | "windows"))
        });
        self.entries.truncate(32)
    }
    pub(crate) fn merge(&self, path: &str, actions: &mut Vec<String>) {
        if self.active() {
            for rule in &self.entries {
                if rule.action != "running"
                    && hdr::same_path(&rule.exe, path)
                    && !actions.iter().any(|a| channel(a) == channel(&rule.action))
                {
                    actions.push(rule.action.clone())
                }
            }
        }
    }
    pub(crate) fn remove_windows(&mut self, name: &str) {
        let key = format!("windows:{name}");
        self.entries.retain(|r| r.action != key);
    }
    pub(crate) fn remove_layout(&mut self, name: &str) {
        let key = format!("screen:{name}");
        self.entries.retain(|r| r.action != key);
    }
    fn list(&self, ui: &Workbench) {
        ui.set_rules_enabled(self.enabled);
        ui.set_rule_storage(self.storage);
        ui.set_rule_movies(self.movies);
        ui.set_rule_battery(self.battery);
        ui.set_rule_output(self.output_name.as_str().into());
        let rows = self
            .entries
            .iter()
            .map(|r| {
                let app = Path::new(&r.exe)
                    .file_name()
                    .and_then(|v| v.to_str())
                    .unwrap_or("Application");
                Row {
                    key: r.action.clone(),
                    title: format!("{app}  →  {}", r.title),
                    detail: r.exe.clone(),
                    button: "Remove".into(),
                    ..Default::default()
                }
            })
            .collect();
        Report {
            summary: format!(
                "{} of 32 rules · game-specific settings take priority",
                self.entries.len()
            ),
            rows,
        }
        .show(ui)
    }
}
pub(super) fn edit(ui: &Workbench, action: &str, value: &str) {
    let Some(path) = Preferences::path() else {
        return;
    };
    let mut prefs = Preferences::load(&path);
    let rules = &mut prefs.rules;
    match action {
        "open" => {
            let mut options = OPTIONS
                .iter()
                .map(|&(id, title)| crate::HdrChoice {
                    id: id.into(),
                    name: title.into(),
                    ..Default::default()
                })
                .collect::<Vec<_>>();
            options.extend(super::device_choices());
            options.extend(prefs.window_layouts.keys().map(|name| crate::HdrChoice {
                id: format!("windows:{name}").into(),
                name: format!("Window position · {name}").into(),
                ..Default::default()
            }));
            ui.set_rule_names(ModelRc::new(VecModel::from(
                options.iter().map(|d| d.name.clone()).collect::<Vec<_>>(),
            )));
            ui.set_rule_choices(ModelRc::new(VecModel::from(options)));
            rules.list(ui);
            return;
        }
        "extra" => match value {
            "battery" => rules.battery = !rules.battery,
            "movies" => rules.movies = !rules.movies,
            "storage" => rules.storage = !rules.storage,
            "off" => {
                rules.output_name.clear();
                rules.headphones.clear();
            }
            _ => {
                let Some(option) = value
                    .parse()
                    .ok()
                    .and_then(|i| ui.get_rule_choices().row_data(i))
                else {
                    return;
                };
                let Some(output) = option.id.strip_prefix("out:") else {
                    ui.set_util_status(
                        "Select an Output in the list before assigning a disconnect rule.".into(),
                    );
                    return;
                };
                rules.headphones = output.into();
                rules.output_name = option.name.to_string();
            }
        },
        "toggle" => rules.enabled = !rules.enabled,
        "remove" => {
            let Some(row) = value
                .parse()
                .ok()
                .and_then(|i| ui.get_util_rows().row_data(i))
            else {
                return;
            };
            rules
                .entries
                .retain(|r| !(r.exe == row.detail.as_str() && r.action == row.key.as_str()));
        }
        "add" => {
            let Some(option) = value
                .parse()
                .ok()
                .and_then(|i| ui.get_rule_choices().row_data(i))
            else {
                return;
            };
            let Some(exe) = rfd::FileDialog::new()
                .set_title("Choose the application to watch")
                .add_filter("Application", &["exe"])
                .pick_file()
            else {
                return;
            };
            let Some(exe) = exe.to_str().filter(|s| hdr::valid_game(s)) else {
                ui.set_util_status("Choose an executable.".into());
                return;
            };
            if rules.entries.len() >= 32
                || rules.entries.iter().any(|r| {
                    hdr::same_path(&r.exe, exe) && channel(&r.action) == channel(&option.id)
                })
            {
                ui.set_util_status(
                    "Remove the existing rule for this action or free a rule slot.".into(),
                );
                return;
            }
            rules.entries.push(Rule {
                exe: exe.into(),
                action: option.id.into(),
                title: option.name.into(),
            });
        }
        _ => return,
    }
    if prefs.save(&path).is_err() {
        ui.set_util_status("Could not save rules.".into());
        return;
    }
    prefs.rules.list(ui);
    if hdr::agent::apply(prefs.enabled).is_err() {
        ui.set_util_status("The watcher could not be updated.".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn event_rules_preserve_old_settings_without_enabling_hooks() {
        let old: Rules = serde_json::from_str(r#"{"enabled":false,"entries":[]}"#).unwrap();
        assert!(old.empty());
        let mut event = Rules {
            enabled: true,
            battery: true,
            storage: true,
            headphones: "output-id".into(),
            ..Default::default()
        };
        assert!(!event.active());
        event.enabled = false;
        assert!(!event.empty());
        event.headphones = "x".repeat(513);
        event.validate();
        assert!(event.headphones.is_empty());
    }
    #[test]
    fn running_rules_survive_focus_without_foreground_actions() {
        let exe = r"C:\Tools\movie.exe";
        let mut rules = Rules {
            enabled: true,
            entries: vec![Rule {
                exe: exe.into(),
                title: "Running".into(),
                action: "running".into(),
            }],
            ..Default::default()
        };
        rules.validate();
        assert!(rules.has_running() && rules.keeps_running(exe));
        assert!(!rules.active() && !rules.keeps_running("another.exe"));
        rules.enabled = false;
        assert!(!rules.has_running() && !rules.keeps_running(exe));
    }
    #[test]
    fn app_rules_are_opt_in_and_game_overrides_win() {
        let mut rules = Rules::default();
        let exe = r"C:\App\demo.exe";
        for a in ["pin", "out:a", "unknown"] {
            rules.entries.push(Rule {
                exe: exe.into(),
                action: a.into(),
                title: "Test".into(),
            })
        }
        rules.validate();
        let mut v = vec!["out:b".into()];
        rules.merge(exe, &mut v);
        assert_eq!(v.len(), 1);
        rules.enabled = true;
        rules.merge("other", &mut v);
        assert_eq!(v.len(), 1);
        rules.merge(exe, &mut v);
        assert_eq!(v, ["out:b", "pin"]);
    }
}
