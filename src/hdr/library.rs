use super::{InstalledGame, same_path, valid_game};
use hdr_core::library::{Game, Store, steam};
use std::path::Path;

pub fn discover() -> Vec<InstalledGame> {
    selected_games(hdr_win::stores::scan())
}

const STEAM_HDR_IDS: &[u32] = include!("steam_hdr_ids.in");

pub fn automatic_hdr_games() -> Vec<InstalledGame> {
    let Some(root) = hdr_win::stores::steam_root() else {
        return Vec::new();
    };
    steam_hdr_games(&root)
}

fn steam_hdr_games(root: &Path) -> Vec<InstalledGame> {
    let read = |path: &Path| hdr_core::files::read_limited(path, 1 << 20).ok().flatten();
    let mut libraries = read(&root.join(r"steamapps\libraryfolders.vdf"))
        .map(|text| steam::library_folders(&text))
        .unwrap_or_default();
    libraries.insert(0, root.to_string_lossy().into_owned());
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
    selected_games(source)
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
        assert!(games[0].contains_executable(&format!(r"{}\bin\game.exe", games[0].directory)));
        assert!(!games[0].contains_executable(&format!(r"{}\crashreport.exe", games[0].directory)));
    }
}
