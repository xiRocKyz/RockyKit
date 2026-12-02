use super::{MAX_GAMES, Preferences, mpv_script, same_path, valid_game};
use crate::Workbench;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{io, path::Path, time::Duration};

pub fn refresh(ui: &Workbench) {
    ui.set_hdr_available(cfg!(windows));
    let prefs = Preferences::path()
        .as_deref()
        .map(Preferences::load)
        .unwrap_or_default();
    ui.set_hdr_enabled(prefs.enabled);
    ui.set_hdr_title_hints(prefs.title_hints);
    ui.set_hdr_video_enabled(!prefs.video_disabled);
    ui.set_hdr_games(ModelRc::new(VecModel::from(
        prefs
            .games
            .iter()
            .map(|game| SharedString::from(game.as_str()))
            .collect::<Vec<_>>(),
    )));
    #[cfg(windows)]
    {
        use super::agent::{self, Status};
        ui.set_hdr_startup(super::startup::enabled());
        let agent_status = agent::status();
        ui.set_hdr_watcher_running(agent_status.is_some());
        let status = match agent_status {
            Some(Status::Watching) => "Watching for selected games and HDR playback",
            Some(Status::Active) => "HDR requested on an active display",
            Some(Status::Paused) => "Paused",
            Some(Status::Unsupported) => "The active display does not expose HDR",
            Some(Status::Error) => "A display change needs attention. Use Refresh status to retry.",
            None if prefs.enabled => "The background watcher is stopped",
            None => "Off",
        };
        ui.set_hdr_status(status.into());
    }
    #[cfg(not(windows))]
    ui.set_hdr_status("Automatic HDR switching is available on Windows.".into());
}

#[cfg(windows)]
pub fn start_if_enabled() {
    use super::agent;
    if agent::window().is_null()
        && Preferences::path()
            .as_deref()
            .is_some_and(|path| Preferences::load(path).enabled)
    {
        let _ = agent::apply(true);
    }
}

pub fn action(ui: &Workbench, action: &str, value: &str) {
    if action == "hdr-refresh" {
        #[cfg(windows)]
        super::agent::request_refresh();
        refresh_soon(ui);
        return;
    }
    #[cfg(windows)]
    if action == "hdr-startup" {
        match super::startup::set(!super::startup::enabled()) {
            Ok(()) => ui.set_notice("".into()),
            Err(error) => {
                ui.set_notice(format!("Could not update Windows startup. {error}").into())
            }
        }
        refresh(ui);
        return;
    }
    #[cfg(windows)]
    if action == "hdr-start" {
        if let Err(error) = super::agent::apply(ui.get_hdr_enabled()) {
            ui.set_notice(format!("Could not start the HDR watcher. {error}").into());
        }
        refresh_soon(ui);
        return;
    }
    if action == "hdr-mpv-script" {
        if let Err(error) = export_script() {
            ui.set_notice(error.to_string().into());
        }
        return;
    }
    let Some(path) = Preferences::path() else {
        ui.set_notice("RockyKit could not locate its settings directory.".into());
        return;
    };
    let mut prefs = Preferences::load(&path);
    match action {
        "hdr-toggle" if cfg!(windows) => prefs.enabled = !prefs.enabled,
        "hdr-title-hints" if cfg!(windows) => prefs.title_hints = !prefs.title_hints,
        "hdr-video" if cfg!(windows) => prefs.video_disabled = !prefs.video_disabled,
        "hdr-add-game" if cfg!(windows) => {
            if prefs.games.len() >= MAX_GAMES {
                ui.set_notice("You can select up to 24 games.".into());
                return;
            }
            let Some(game) = rfd::FileDialog::new()
                .set_title("Choose a game's executable")
                .add_filter("Windows executable", &["exe"])
                .pick_file()
            else {
                return;
            };
            let Some(game) = game.to_str().filter(|game| valid_game(game)) else {
                ui.set_notice("Choose a Windows executable with a supported path.".into());
                return;
            };
            if prefs.games.iter().any(|path| same_path(path, game)) {
                return;
            }
            prefs.games.push(game.to_owned());
        }
        "hdr-remove-game" if cfg!(windows) => prefs.games.retain(|game| game != value),
        _ => return,
    }
    match prefs.save(&path).and_then(|()| apply(prefs.enabled)) {
        Ok(()) => ui.set_notice("".into()),
        Err(error) => ui.set_notice(format!("Could not update HDR settings. {error}").into()),
    }
    refresh_soon(ui);
}

fn apply(enabled: bool) -> io::Result<()> {
    #[cfg(windows)]
    return super::agent::apply(enabled);
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}

fn refresh_soon(ui: &Workbench) {
    refresh(ui);
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(550), move || {
        if let Some(ui) = weak.upgrade()
            && ui.get_page() == "system"
        {
            refresh(&ui);
        }
    });
}

fn export_script() -> io::Result<()> {
    use std::io::Write;
    let settings = Preferences::path()
        .ok_or_else(|| io::Error::other("Could not locate RockyKit's configuration directory."))?;
    let Some(output) = rfd::FileDialog::new()
        .set_title("Save the mpv HDR signal script")
        .set_file_name("rockykit-hdr.lua")
        .add_filter("mpv Lua script", &["lua"])
        .save_file()
    else {
        return Ok(());
    };
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(mpv_script(&settings).as_bytes())?;
    file.flush()?;
    file.persist_noclobber(output)?;
    Ok(())
}
