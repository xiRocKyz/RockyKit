use super::{InstalledGame, Preferences, same_path, valid_game};
use hdr_core::library::{Game, Store, steam};
use std::path::Path;

pub fn discover() -> Vec<InstalledGame> {
    selected_games(hdr_win::stores::scan())
}

pub(super) fn input_games() -> Vec<InstalledGame> {
    // Game Bar can also list recorded desktop applications. Only include
    // store installations here. Keep manual executable rules independent.
    selected_games(hdr_win::stores::scan().into_iter().filter(|game| {
        game.store != Store::GameBar
            && Path::new(&game.install_dir)
                .components()
                .filter(|c| matches!(c, std::path::Component::Normal(_)))
                .count()
                >= 2
    }))
}

const STEAM_HDR_IDS: &[u32] = include!("steam_hdr_ids.in");

#[derive(PartialEq, Eq)]
pub struct SteamGame {
    pub app_id: u32,
    pub game: InstalledGame,
}

impl SteamGame {
    pub fn matches(&self, prefs: &Preferences, path: &str) -> bool {
        !prefs.steam_hdr_disabled
            && !prefs.excluded_steam_ids.contains(&self.app_id)
            && self.game.contains_executable(path)
    }
}

pub fn automatic_hdr_games() -> Vec<SteamGame> {
    let Some(root) = hdr_win::stores::steam_root() else {
        return Vec::new();
    };
    steam_hdr_games(&root)
}

fn steam_hdr_games(root: &Path) -> Vec<SteamGame> {
    let read = |path: &Path| hdr_core::files::read_limited(path, 1 << 20).ok().flatten();
    let mut libraries = read(&root.join(r"steamapps\libraryfolders.vdf"))
        .map(|text| steam::library_folders(&text))
        .unwrap_or_default();
    // Steam normally lists its own install directory as library zero.
    let primary = root.to_string_lossy().into_owned();
    libraries.retain(|path| !same_path(path, &primary));
    libraries.insert(0, primary);
    let source = libraries
        .into_iter()
        .take(32)
        .filter(|path| Path::new(path).is_absolute() && !path.starts_with(['\\', '/']))
        .flat_map(|library| {
            let apps = Path::new(&library).join("steamapps");
            std::fs::read_dir(apps)
                .ok()
                .into_iter()
                .flatten()
                .take(4096)
                .filter_map(Result::ok)
                .filter_map(move |entry| {
                    let filename = entry.file_name();
                    let app_id = filename
                        .to_str()?
                        .strip_prefix("appmanifest_")?
                        .strip_suffix(".acf")?
                        .parse()
                        .ok()?;
                    if STEAM_HDR_IDS.binary_search(&app_id).is_err() {
                        return None;
                    }
                    let game = steam::manifest_game(&read(&entry.path())?, &library)?;
                    let parent = Path::new(&game.install_dir).parent()?;
                    (game.id.steam_app_id() == Some(app_id)
                        && same_path(
                            parent.to_str()?,
                            &format!(
                                r"{}\steamapps\common",
                                library.trim_end_matches(['\\', '/'])
                            ),
                        ))
                    .then_some(game)
                })
        });
    let mut seen = std::collections::BTreeSet::new();
    let mut games = source
        .filter_map(|entry| {
            let app_id = entry.id.steam_app_id()?;
            let game = InstalledGame {
                name: entry.name,
                directory: entry.install_dir,
                executable: None,
            };
            (game.valid() && seen.insert(app_id)).then_some(SteamGame { app_id, game })
        })
        .take(512)
        .collect::<Vec<_>>();
    games.sort_unstable_by(|a, b| a.game.name.cmp(&b.game.name));
    games
}

fn selected_games(source: impl IntoIterator<Item = Game>) -> Vec<InstalledGame> {
    let mut games: Vec<InstalledGame> = Vec::new();
    for game in source {
        if games.len() >= 512 {
            break;
        }
        let candidate = InstalledGame {
            name: game.name,
            directory: game.install_dir,
            executable: game.exe.filter(|exe| valid_game(exe)),
        };
        if candidate.valid()
            && !candidate.directory.starts_with(r"\\")
            && games.iter().all(|other| {
                !same_path(&other.directory, &candidate.directory)
                    && !(game.store == Store::GameBar
                        && candidate
                            .executable
                            .as_ref()
                            .is_some_and(|exe| other.contains_executable(exe)))
            })
        {
            games.push(candidate);
        }
    }
    games.sort_unstable_by(|a, b| a.name.cmp(&b.name).then(a.directory.cmp(&b.directory)));
    games
}

pub fn executable_for(game: &InstalledGame) -> Option<&str> {
    game.executable
        .as_deref()
        .filter(|exe| Path::new(exe).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_only_installed_games_with_a_matching_hdr_app_id() {
        assert!(STEAM_HDR_IDS.windows(2).all(|pair| pair[0] < pair[1]));
        let root = tempfile::tempdir().unwrap();
        let apps = root.path().join("steamapps");
        std::fs::create_dir(&apps).unwrap();
        for (file_id, app_id, title, flags) in [
            (1091500, 1091500, "HDR game", 4),
            (730, 730, "Unlisted game", 4),
            (1551360, 1091500, "Wrong app ID", 4),
            (782330, 782330, "Incomplete install", 2),
        ] {
            let manifest = format!(
                r#""AppState" {{ "appid" "{app_id}" "name" "{title}" "installdir" "{title}" "StateFlags" "{flags}" }}"#
            );
            std::fs::write(apps.join(format!("appmanifest_{file_id}.acf")), manifest).unwrap();
        }
        let games = steam_hdr_games(root.path());
        assert_eq!(games.len(), 1);
        let game = &games[0];
        let path = format!(r"{}\bin\game.exe", game.game.directory);
        let mut prefs = Preferences::default();
        assert!(game.matches(&prefs, &path));
        assert!(!game.matches(&prefs, &format!(r"{}\crashreport.exe", game.game.directory)));
        prefs.excluded_steam_ids.insert(1091500);
        assert!(!game.matches(&prefs, &path));
        prefs.excluded_steam_ids.clear();
        prefs.steam_hdr_disabled = true;
        assert!(!game.matches(&prefs, &path));
        prefs.games.push(path.clone());
        assert!(prefs.watches_game(&path));
    }
}
