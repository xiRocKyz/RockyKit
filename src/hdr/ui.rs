use super::{
    GameTiming, InstalledGame, MAX_GAMES, Preferences, StreamingSite, mpv_script, same_path,
    valid_game,
};
use crate::{HdrChoice, Workbench};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{io, path::Path, time::Duration};

// A focus-time snapshot for the status strip. No idle polling or game model rebuild.
#[cfg(windows)]
pub fn refresh_summary(ui: &Workbench) {
    summary(ui, super::agent::status());
}

#[cfg(windows)]
fn summary(ui: &Workbench, status: Option<super::agent::Status>) {
    use super::agent::Status;
    let label = match status {
        Some(Status::Active) => "HDR requested",
        Some(Status::Watching) => "Watching for HDR",
        Some(Status::Paused) => "Auto HDR paused",
        Some(Status::NuvioFormatUnavailable) => "Video · HDR format unknown",
        Some(Status::Unsupported) => "HDR unavailable",
        Some(Status::Error) => "Check HDR settings",
        Some(Status::Off) => "Auto HDR off",
        None => "HDR watcher stopped",
    };
    ui.set_system_summary(label.into());
    ui.set_system_active(matches!(
        status,
        Some(Status::Active | Status::Watching | Status::NuvioFormatUnavailable)
    ));
}

pub fn refresh(ui: &Workbench) {
    ui.set_hdr_available(cfg!(windows));
    let prefs = Preferences::path()
        .as_deref()
        .map(Preferences::load)
        .unwrap_or_default();
    #[cfg(windows)]
    if ui.get_system_tab() == "game" {
        super::game_mode::refresh(ui, &prefs.game_mode);
        refresh_summary(ui);
        return;
    }
    ui.set_hdr_enabled(prefs.enabled);
    ui.set_hdr_steam(!prefs.steam_hdr_disabled);
    let titles = ui.get_hdr_steam_titles();
    for (index, mut title) in titles.iter().enumerate() {
        let enabled = title
            .id
            .parse::<u32>()
            .is_ok_and(|id| !prefs.excluded_steam_ids.contains(&id));
        if title.selected != enabled {
            title.selected = enabled;
            titles.set_row_data(index, title);
        }
    }
    ui.set_hdr_title_hints(!prefs.video_labels_disabled);
    ui.set_hdr_extra_players(ModelRc::new(VecModel::from(
        prefs
            .video_players
            .iter()
            .map(|path| HdrChoice {
                id: path.as_str().into(),
                name: Path::new(path)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(path)
                    .into(),
                selected: true,
                executable: path.as_str().into(),
            })
            .collect::<Vec<_>>(),
    )));
    ui.set_hdr_video_enabled(!prefs.video_disabled);
    ui.set_hdr_stream_reader(prefs.nuvio_selected());
    #[cfg(windows)]
    ui.set_hdr_stream_reader_note(super::player_setup::nuvio::note(&prefs).into());
    ui.set_hdr_fullscreen(prefs.fullscreen_video);
    ui.set_hdr_mode(prefs.mode.label().into());
    ui.set_hdr_shortcuts(prefs.shortcuts);
    ui.set_hdr_rtx_video(prefs.rtx_video);
    ui.set_hdr_sites(ModelRc::new(VecModel::from(
        StreamingSite::ALL
            .into_iter()
            .map(|site| HdrChoice {
                id: site.label().into(),
                name: site.label().into(),
                selected: prefs.streaming_sites.contains(&site),
                executable: "".into(),
            })
            .collect::<Vec<_>>(),
    )));
    ui.set_hdr_games(ModelRc::new(VecModel::from(
        prefs
            .games
            .iter()
            .map(|game| HdrChoice {
                id: game.as_str().into(),
                name: game.as_str().into(),
                selected: true,
                executable: game.as_str().into(),
            })
            .chain(prefs.installed_games.iter().map(|game| HdrChoice {
                id: game.directory.as_str().into(),
                name: game.name.as_str().into(),
                selected: true,
                executable: game.executable.as_deref().unwrap_or_default().into(),
            }))
            .collect::<Vec<_>>(),
    )));
    #[cfg(windows)]
    {
        use super::agent::{self, Status};
        if !ui.get_hdr_shortcuts_dirty() {
            ui.set_hdr_shortcut_display(prefs.shortcut_keys.toggle_hdr.text().into());
            ui.set_hdr_shortcut_mode(prefs.shortcut_keys.cycle_mode.text().into());
            ui.set_hdr_shortcut_pause(prefs.shortcut_keys.pause.text().into());
        }
        ui.set_hdr_startup(super::startup::enabled());
        let agent_status = agent::status();
        summary(ui, agent_status);
        ui.set_hdr_watcher_running(agent_status.is_some());
        let status = match agent_status {
            Some(Status::Watching) => "Watching for HDR games and video playback",
            Some(Status::Active) => "HDR requested on an active display",
            Some(Status::Paused) => "Paused",
            Some(Status::Unsupported) => "The active display does not expose HDR",
            Some(Status::Error) => {
                "An HDR setting or display change needs attention. Use Refresh status to retry."
            }
            Some(Status::Off) => "Automatic HDR switching is off",
            Some(Status::NuvioFormatUnavailable) => {
                "The player has not reported the video’s HDR format"
            }
            None if prefs.enabled => "The background watcher is stopped",
            None => "Off",
        };
        let reason = if prefs.enabled
            && matches!(
                agent_status,
                Some(Status::Watching | Status::Active | Status::Unsupported | Status::Error)
            ) {
            let details = agent::sources();
            if prefs.mode != super::Mode::Automatic && details.is_empty() {
                "Always HDR mode".into()
            } else {
                details
            }
        } else {
            String::new()
        };
        let status = if reason.is_empty() {
            status.to_string()
        } else {
            format!("{status} · {reason}")
        };
        ui.set_hdr_status(
            if prefs.shortcuts && agent_status.is_some() && !agent::shortcuts_ready() {
                format!("{status}. Windows could not register every global shortcut.").into()
            } else {
                status.into()
            },
        );
    }
    #[cfg(not(windows))]
    ui.set_hdr_status("Automatic HDR switching is available on Windows.".into());
}

pub fn action(ui: &Workbench, action: &str, value: &str) {
    #[cfg(windows)]
    if matches!(action, "hdr-discover" | "hdr-steam-list") {
        discover(ui, action == "hdr-steam-list");
        return;
    }
    if action == "hdr-refresh" {
        #[cfg(windows)]
        super::agent::request_refresh();
        refresh_soon(ui);
        return;
    }
    #[cfg(windows)]
    if action == "hdr-startup" {
        match super::startup::set(!super::startup::enabled())
            .and_then(|()| super::agent::apply(ui.get_hdr_enabled()))
        {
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
        #[cfg(windows)]
        a if a.starts_with("hdr-guard-") => {
            match super::game_mode::edit(ui, &mut prefs.game_mode, a, value) {
                Ok(true) => (),
                Ok(false) => return,
                Err(message) => {
                    ui.set_notice(message.into());
                    return;
                }
            }
        }
        "hdr-toggle" if cfg!(windows) => prefs.toggle_hdr(),
        "hdr-steam" if cfg!(windows) => prefs.steam_hdr_disabled = !prefs.steam_hdr_disabled,
        "hdr-steam-title" if cfg!(windows) => {
            let Ok(id) = value.parse::<u32>() else {
                return;
            };
            if !ui
                .get_hdr_steam_titles()
                .iter()
                .any(|game| game.id == value)
            {
                return;
            }
            if !prefs.excluded_steam_ids.remove(&id) {
                prefs.excluded_steam_ids.insert(id);
            }
        }
        "hdr-mode" if cfg!(windows) => prefs.mode = prefs.mode.next(),
        "hdr-title-hints" if cfg!(windows) => {
            prefs.video_labels_disabled = !prefs.video_labels_disabled
        }
        "hdr-add-player" if cfg!(windows) => {
            if prefs.video_players.len() == MAX_GAMES {
                ui.set_notice("You can add up to 24 video players.".into());
                return;
            }
            let Some(file) = rfd::FileDialog::new()
                .set_title("Choose a video player")
                .add_filter("Windows executable", &["exe"])
                .pick_file()
            else {
                return;
            };
            let Some(path) = file.to_str().filter(|path| valid_game(path)) else {
                return;
            };
            if !prefs
                .video_players
                .iter()
                .any(|player| same_path(player, path))
            {
                prefs.video_players.push(path.to_owned());
            }
        }
        "hdr-remove-player" if cfg!(windows) => {
            prefs
                .video_players
                .retain(|player| !same_path(player, value));
        }
        "hdr-video" if cfg!(windows) => prefs.toggle_video(),
        "hdr-stream-reader" if cfg!(windows) => prefs.toggle_nuvio(),
        "hdr-fullscreen" if cfg!(windows) => prefs.fullscreen_video = !prefs.fullscreen_video,
        "hdr-shortcuts" if cfg!(windows) => prefs.shortcuts = !prefs.shortcuts,
        #[cfg(windows)]
        "hdr-shortcut-keys" => {
            use hdr_core::shortcut::{Binding, Shortcuts};
            let keys = if value == "reset" {
                Shortcuts::default()
            } else {
                let display = ui.get_hdr_shortcut_display();
                let mode = ui.get_hdr_shortcut_mode();
                let pause = ui.get_hdr_shortcut_pause();
                let parse = |raw: &str| {
                    (raw.len() <= 64)
                        .then(|| Binding::parse(raw).ok())
                        .flatten()
                };
                match (parse(&display), parse(&mode), parse(&pause)) {
                    (Some(toggle_hdr), Some(cycle_mode), Some(pause)) => Shortcuts {
                        toggle_hdr,
                        cycle_mode,
                        pause,
                    },
                    _ => {
                        ui.set_notice("Enter a shortcut such as Win+Alt+H, or leave the field empty. Windows reserves Win+Alt+B.".into());
                        return;
                    }
                }
            };
            let [display, mode, pause] = keys.resolved();
            if (display.is_some() && (display == mode || display == pause))
                || (mode.is_some() && mode == pause)
            {
                ui.set_notice("Choose a different shortcut for each action.".into());
                return;
            }
            prefs.shortcut_keys = keys;
        }
        "hdr-rtx-video" if cfg!(windows) => prefs.rtx_video = !prefs.rtx_video,
        #[cfg(windows)]
        "hdr-manage" => {
            let selected = if ui.get_hdr_game_id() == value {
                ""
            } else {
                value
            };
            ui.set_hdr_game_id(selected.into());
            let timing = prefs.game_timing.get(selected).copied().unwrap_or_default();
            ui.set_hdr_game_before(timing.start_seconds.to_string().into());
            ui.set_hdr_game_after(timing.stop_seconds.to_string().into());
            game_controls(ui, &prefs);
            return;
        }
        "hdr-timing"
            if prefs.games.iter().any(|game| game == value)
                || prefs
                    .installed_games
                    .iter()
                    .any(|game| game.directory == value) =>
        {
            let seconds = |text: &str| {
                text.trim()
                    .parse::<u16>()
                    .ok()
                    .filter(|&s| s <= GameTiming::MAX_SECONDS)
            };
            let (Some(start_seconds), Some(stop_seconds)) = (
                seconds(ui.get_hdr_game_before().as_str()),
                seconds(ui.get_hdr_game_after().as_str()),
            ) else {
                ui.set_notice("Enter a delay from 0 to 120 seconds.".into());
                return;
            };
            prefs.game_timing.insert(
                value.to_owned(),
                GameTiming {
                    start_seconds,
                    stop_seconds,
                },
            );
        }
        #[cfg(windows)]
        "hdr-launch" | "hdr-shortcut-file" | "hdr-windows-auto" | "hdr-nvidia" => {
            if let Some(program) = super::launch::program(&prefs, value) {
                let result = match action {
                    "hdr-launch" => std::env::current_exe()
                        .and_then(|exe| {
                            std::process::Command::new(exe)
                                .current_dir(Path::new(program).parent().unwrap())
                                .args(["--hdr-launch", value])
                                .spawn()
                        })
                        .map(|_| ())
                        .map_err(|error| error.to_string()),
                    "hdr-shortcut-file" => {
                        let name = Path::new(program)
                            .file_stem()
                            .and_then(|name| name.to_str())
                            .unwrap_or("Game");
                        let mut dialog = rfd::FileDialog::new()
                            .add_filter("Windows shortcut", &["lnk"])
                            .set_file_name(hdr_core::launch::shortcut_file_name(name));
                        if let Some(folder) = hdr_win::shell::desktop_folder() {
                            dialog = dialog.set_directory(folder);
                        }
                        let Some(file) = dialog.save_file() else {
                            return;
                        };
                        super::launch::shortcut(value, program, &file)
                    }
                    "hdr-windows-auto" => super::graphics::cycle_auto(program),
                    _ => super::graphics::cycle_rtx(program),
                };
                ui.set_notice(result.err().unwrap_or_default().into());
                if action != "hdr-launch" {
                    game_controls(ui, &prefs);
                }
            }
            return;
        }
        #[cfg(windows)]
        "hdr-mod" => {
            if let Some(program) = super::launch::program(&prefs, value) {
                let program = Path::new(program);
                let name = prefs
                    .installed_games
                    .iter()
                    .find(|game| game.directory == value)
                    .map(|game| game.name.as_str())
                    .or_else(|| program.file_stem().and_then(|name| name.to_str()))
                    .unwrap_or_default();
                mod_action(
                    ui,
                    path.with_file_name("hdr-mods"),
                    name.to_owned(),
                    program.to_owned(),
                );
            }
            return;
        }
        "hdr-game-exe" if cfg!(windows) => {
            let Some(game) = prefs
                .installed_games
                .iter_mut()
                .find(|game| game.directory == value)
            else {
                return;
            };
            let Some(path) = rfd::FileDialog::new()
                .set_directory(&game.directory)
                .add_filter("Windows executable", &["exe"])
                .pick_file()
            else {
                return;
            };
            let Some(exe) = path
                .to_str()
                .filter(|exe| valid_game(exe) && game.contains_executable(exe))
            else {
                ui.set_notice("Choose an executable inside the game’s folder.".into());
                return;
            };
            game.executable = Some(exe.to_owned());
        }
        "hdr-site" if cfg!(windows) => {
            let Some(site) = StreamingSite::ALL
                .into_iter()
                .find(|site| site.label() == value)
            else {
                return;
            };
            site.toggle_in(&mut prefs);
        }
        "hdr-add-game" | "hdr-import" if cfg!(windows) && prefs.game_count() >= MAX_GAMES => {
            ui.set_notice("You can select up to 24 games.".into());
            return;
        }
        "hdr-add-game" if cfg!(windows) => {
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
        "hdr-import" if cfg!(windows) => {
            let Some(game) = ui
                .get_hdr_discovered()
                .iter()
                .find(|game| game.id == value && !game.selected)
            else {
                return;
            };
            if prefs
                .installed_games
                .iter()
                .any(|entry| same_path(&entry.directory, value))
            {
                return;
            }
            prefs.installed_games.push(InstalledGame {
                name: game.name.into(),
                directory: game.id.into(),
                executable: (!game.executable.is_empty()).then(|| game.executable.into()),
            });
        }
        "hdr-remove-game" if cfg!(windows) => {
            prefs.games.retain(|game| game != value);
            prefs.installed_games.retain(|game| game.directory != value);
            prefs.game_timing.remove(value);
            if ui.get_hdr_game_id() == value {
                ui.set_hdr_game_id("".into());
            }
        }
        _ => return,
    }
    if let Err(error) = prefs.save(&path) {
        ui.set_notice(format!("Could not save HDR settings. {error}").into());
        return;
    }
    if action == "hdr-shortcut-keys" {
        ui.set_hdr_shortcuts_dirty(false);
    }
    if matches!(action, "hdr-import" | "hdr-remove-game") {
        let model = ui.get_hdr_discovered();
        for (index, mut game) in model.iter().enumerate() {
            if game.id == value {
                game.selected = action == "hdr-import";
                model.set_row_data(index, game);
                break;
            }
        }
    }
    match apply(prefs.enabled) {
        Ok(()) => ui.set_notice("".into()),
        Err(error) => ui.set_notice(format!("Could not update the HDR watcher. {error}").into()),
    }
    #[cfg(windows)]
    if action == "hdr-game-exe" {
        game_controls(ui, &prefs);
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

pub fn leave(ui: &Workbench) {
    ui.set_game_scope("".into());
    ui.set_game_input("".into());
    ui.set_game_profiles(ModelRc::default());
    ui.set_game_rules(ModelRc::default());
    ui.set_game_quick(ModelRc::default());
    ui.set_game_effects(ModelRc::default());
    ui.set_game_settings(ModelRc::default());
    ui.set_game_hardware(ModelRc::default());
    ui.set_game_pad(ModelRc::default());
    ui.set_game_buttons(ModelRc::default());
    ui.set_game_devices(ModelRc::default());
    ui.set_background_target("".into());
    ui.set_hdr_scan_generation(ui.get_hdr_scan_generation().wrapping_add(1));
    ui.set_hdr_discovered(ModelRc::default());
    ui.set_hdr_steam_titles(ModelRc::default());
    ui.set_hdr_game_id("".into());
    ui.set_hdr_shortcuts_dirty(false);
}

#[cfg(windows)]
fn game_controls(ui: &Workbench, prefs: &Preferences) {
    let game = ui.get_hdr_game_id();
    if let Some(program) = super::launch::program(prefs, game.as_str()) {
        ui.set_hdr_game_launchable(true);
        ui.set_hdr_game_auto(super::graphics::auto_label(program).into());
        ui.set_hdr_game_rtx(super::graphics::rtx_label(program).into());
    } else {
        ui.set_hdr_game_launchable(false);
        ui.set_hdr_game_auto("Windows Auto HDR".into());
        ui.set_hdr_game_rtx("NVIDIA RTX HDR".into());
    }
}

#[cfg(windows)]
fn mod_action(ui: &Workbench, root: std::path::PathBuf, name: String, program: std::path::PathBuf) {
    use super::mods::{self, Offer};
    if ui.get_hdr_mod_working() {
        return;
    }
    ui.set_hdr_mod_working(true);
    let weak = ui.as_weak();
    let selection = ui.get_hdr_game_id();
    std::thread::spawn(move || {
        let result = mods::find(&root, &name, &program);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if ui.get_page() != "system" || ui.get_hdr_game_id() != selection {
                ui.set_hdr_mod_working(false);
                return;
            }
            let offer = match result {
                Ok(offer) => offer,
                Err(error) => {
                    ui.set_hdr_mod_working(false);
                    ui.set_notice(error.into());
                    return;
                }
            };
            let prompt = match &offer {
                Offer::Install(plan) => plan.changes().join("\n"),
                Offer::Remove(manifest) => {
                    format!("Remove {} and restore backed-up game files?", manifest.name)
                }
                Offer::Page(_) => "Open the project’s mod catalog in your browser?".into(),
            };
            let confirm = rfd::MessageDialog::new()
                .set_title("RockyKit HDR mods")
                .set_description(prompt)
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if confirm != rfd::MessageDialogResult::Yes {
                ui.set_hdr_mod_working(false);
                return;
            }
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let report = mods::apply(&root, offer).unwrap_or_else(|error| error);
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_hdr_mod_working(false);
                    if ui.get_page() == "system" {
                        ui.set_notice(report.into());
                    }
                });
            });
        });
    });
}

#[cfg(windows)]
fn discover(ui: &Workbench, steam_only: bool) {
    if ui.get_hdr_scanning() {
        return;
    }
    ui.set_hdr_scanning(true);
    ui.set_notice("".into());
    let weak = ui.as_weak();
    let generation = ui.get_hdr_scan_generation();
    if std::thread::Builder::new()
        .name("hdr-library".into())
        .spawn(move || {
            if steam_only {
                let titles = super::library::automatic_hdr_games();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_hdr_scanning(false);
                    if ui.get_page() != "system" || ui.get_hdr_scan_generation() != generation {
                        return;
                    }
                    if titles.is_empty() {
                        ui.set_notice(
                            "No installed Steam games with advertised HDR support were found."
                                .into(),
                        );
                    }
                    let prefs = Preferences::path()
                        .as_deref()
                        .map(Preferences::load)
                        .unwrap_or_default();
                    ui.set_hdr_steam_titles(ModelRc::new(VecModel::from(
                        titles
                            .into_iter()
                            .map(|entry| HdrChoice {
                                id: entry.app_id.to_string().into(),
                                name: entry.game.name.into(),
                                selected: !prefs.excluded_steam_ids.contains(&entry.app_id),
                                executable: Default::default(),
                            })
                            .collect::<Vec<_>>(),
                    )));
                });
                return;
            }
            let games = super::library::discover();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_hdr_scanning(false);
                if ui.get_page() != "system" || ui.get_hdr_scan_generation() != generation {
                    return;
                }
                if games.is_empty() {
                    ui.set_notice("No installed games were found.".into());
                }
                let prefs = Preferences::path()
                    .as_deref()
                    .map(Preferences::load)
                    .unwrap_or_default();
                ui.set_hdr_discovered(ModelRc::new(VecModel::from(
                    games
                        .into_iter()
                        .map(|game| {
                            let selected = prefs
                                .installed_games
                                .iter()
                                .any(|picked| same_path(&picked.directory, &game.directory));
                            HdrChoice {
                                id: game.directory.into(),
                                name: game.name.into(),
                                selected,
                                executable: game.executable.unwrap_or_default().into(),
                            }
                        })
                        .collect::<Vec<_>>(),
                )));
            });
        })
        .is_err()
    {
        ui.set_hdr_scanning(false);
        ui.set_notice("Could not start game discovery.".into());
    }
}

fn refresh_soon(ui: &Workbench) {
    refresh(ui);
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(550), move || {
        if let Some(ui) = weak.upgrade() {
            if ui.get_page() == "system" && matches!(ui.get_system_tab().as_str(), "hdr" | "game") {
                refresh(&ui);
            } else {
                #[cfg(windows)]
                refresh_summary(&ui);
            }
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
