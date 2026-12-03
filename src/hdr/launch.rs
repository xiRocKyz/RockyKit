use super::{Preferences, agent, display};
use hdr_core::paths::NormPath;
use hdr_win::job::Suspended;
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

pub fn run(id: &str, args: &[String]) {
    let Some(path) = Preferences::path() else {
        return;
    };
    let prefs = Preferences::load(&path);
    let Some(program) = program(&prefs, id) else {
        return;
    };
    let Ok(suspended) = Suspended::create(program, args) else {
        return;
    };
    if prefs.enabled && agent::apply(true).is_ok() {
        let deadline = Instant::now() + Duration::from_secs(5);
        while agent::window().is_null() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        if agent::prelaunch() {
            while Instant::now() < deadline {
                if agent::status() == Some(agent::Status::Paused)
                    || display::list().is_ok_and(|d| d.iter().any(|d| d.primary && d.enabled))
                {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
    if let Ok(game) = suspended.resume() {
        let folder = if Path::new(id).is_dir() {
            id
        } else {
            Path::new(program)
                .parent()
                .and_then(Path::to_str)
                .unwrap_or_default()
        };
        let _ = game.wait(&NormPath::new(folder));
    }
}

pub fn program<'a>(prefs: &'a Preferences, id: &str) -> Option<&'a str> {
    prefs
        .games
        .iter()
        .find(|game| game.as_str() == id && Path::new(game).is_file())
        .map(String::as_str)
        .or_else(|| {
            let game = prefs
                .installed_games
                .iter()
                .find(|game| game.directory == id)?;
            super::library::executable_for(game).filter(|exe| game.contains_executable(exe))
        })
}

pub fn shortcut(id: &str, program: &str, file: &Path) -> Result<(), String> {
    let target = std::env::current_exe().map_err(|error| error.to_string())?;
    let target = target.to_str().ok_or("The RockyKit path is unavailable.")?;
    let folder = Path::new(program)
        .parent()
        .and_then(Path::to_str)
        .unwrap_or_default();
    let id = id.trim_end_matches(['\\', '/']);
    let arguments = format!("--hdr-launch \"{id}\"");
    hdr_win::shell::create_shortcut(
        file,
        &hdr_win::shell::Shortcut {
            target,
            arguments: &arguments,
            working_dir: folder,
            icon: program,
            description: "Start the game with RockyKit HDR",
        },
    )
    .map_err(|error| error.to_string())
}
