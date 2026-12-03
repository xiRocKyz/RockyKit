use super::{InstalledGame, same_path, valid_game};
use hdr_core::library::{Game, Store};
use std::path::Path;

pub fn discover() -> Vec<InstalledGame> {
    selected_games(hdr_win::stores::scan())
}

fn selected_games(source: Vec<Game>) -> Vec<InstalledGame> {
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
