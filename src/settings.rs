use crate::tools::TOOLS;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    Full,
    Reduced,
    Disabled,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    #[default]
    Lime,
    Ice,
    Ember,
    Iris,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub motion: Motion,
    pub collapsed: bool,
    pub compact: bool,
    pub accent: Accent,
    pub pins: Vec<String>,
    pub recent: Vec<String>,
}
impl Settings {
    pub fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("app", "", "RockyKit")
            .map(|p| p.config_dir().join("settings-v1.json"))
    }
    pub fn load(path: &Path) -> Self {
        let mut bytes = Vec::new();
        let Ok(file) = fs::File::open(path) else {
            return Self::default();
        };
        if file.take(16_385).read_to_end(&mut bytes).is_err() || bytes.len() > 16_384 {
            return Self::default();
        }
        let mut s: Self = serde_json::from_slice(&bytes).unwrap_or_default();
        for ids in [&mut s.pins, &mut s.recent] {
            let mut seen = std::collections::HashSet::new();
            ids.retain(|id| TOOLS.iter().any(|t| t.id == id) && seen.insert(id.clone()))
        }
        s
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(file.as_file_mut(), self)?;
        file.flush()?;
        file.persist(path)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_recover_and_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path).theme, Theme::System);
        fs::write(
            &path,
            r#"{"theme":"light","collapsed":true,"pins":["json"]}"#,
        )
        .unwrap();
        let old = Settings::load(&path);
        assert!(old.collapsed && !old.compact);
        assert_eq!(old.accent, Accent::Lime);
        assert_eq!(old.theme, Theme::Light);
        let s = Settings {
            compact: true,
            accent: Accent::Ember,
            theme: Theme::Dark,
            pins: vec!["json".into(), "unknown".into(), "json".into()],
            ..Default::default()
        };
        s.save(&path).unwrap();
        let read = Settings::load(&path);
        assert_eq!(read.theme, Theme::Dark);
        assert!(read.compact);
        assert_eq!(read.accent, Accent::Ember);
        assert_eq!(read.pins, ["json"]);
    }
}
