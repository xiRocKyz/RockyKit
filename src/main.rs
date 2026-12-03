#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod cron;
mod exports;
mod file_drop;
mod font_info;
mod hdr;
mod image_effects;
mod image_exports;
mod images;
mod pdf;
mod pdf_booklet;
mod pdf_poppler;
mod platform;
mod settings;
mod state;
mod subtitles;
mod text_formats;
mod text_more;
mod text_next;
mod text_tools;
mod tools;
use slint::{
    ComponentHandle,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{event::WindowEvent, window::Theme},
    },
};
use std::{cell::RefCell, rc::Rc};
slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let launch = std::env::args_os().nth(1);
    #[cfg(windows)]
    if launch.as_deref() == Some(std::ffi::OsStr::new("--hdr-launch")) {
        let mut args = std::env::args_os()
            .skip(2)
            .map(|arg| arg.into_string().unwrap_or_default());
        if let Some(id) = args.next() {
            hdr::launch::run(&id, &args.collect::<Vec<_>>());
        }
        return Ok(());
    }
    #[cfg(windows)]
    if launch.as_deref() == Some(std::ffi::OsStr::new("--hdr-agent")) {
        if let Some(path) = hdr::Preferences::path() {
            hdr::agent::run(&path)
                .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
        }
        return Ok(());
    }
    let ui = Workbench::new()?;
    ui.show()?;
    #[cfg(windows)]
    let _tray = hdr::agent::WorkbenchPresence::start();
    let state = Rc::new(RefCell::new(state::State::new(settings::Settings::path())));
    state.borrow_mut().init(&ui);
    if launch.as_deref() == Some(std::ffi::OsStr::new("--system")) {
        state.borrow_mut().go(&ui, "system");
    }
    let handle = ui.as_weak();
    let app = state.clone();
    ui.on_action(move |action, value| {
        let Some(ui) = handle.upgrade() else { return };
        if action == "export" {
            exports::choose(&ui, &app);
        } else if action.starts_with("hdr-") && ui.get_page() == "system" {
            hdr::ui::action(&ui, action.as_str(), value.as_str());
        } else if action == "subtitle-input" && ui.get_page() == "subtitle-burn" {
            if let Some(path) = exports::FileKind::Subtitle.pick_file() {
                let tool = exports::ExportTool::from_id("subtitle-burn").unwrap();
                app.borrow_mut().stage_export(&ui, tool, vec![path]);
            }
        } else if action == "export-inputs" {
            if let Some(tool) = exports::ExportTool::from_id(&ui.get_page()) {
                if let Some(paths) = tool.choose_inputs() {
                    app.borrow_mut().stage_export(&ui, tool, paths);
                }
            }
        } else if action == "file" {
            if ui.get_busy() {
                return;
            }
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(
                    exports::FileKind::Image.label(),
                    exports::FileKind::Image.extensions(),
                )
                .pick_file()
            {
                app.borrow_mut().image(&ui, path);
            }
        } else {
            app.borrow_mut()
                .action(&ui, action.as_str(), value.as_str());
        }
    });
    let drops = Rc::new(RefCell::new(file_drop::FileDrop::default()));
    let handle = ui.as_weak();
    ui.window().on_winit_window_event(move |_, ev| {
        let Some(ui) = handle.upgrade() else {
            return EventResult::Propagate;
        };
        match ev {
            WindowEvent::HoveredFile(path) => drops.borrow().hover(&ui, path),
            WindowEvent::HoveredFileCancelled => ui.set_dragging(false),
            WindowEvent::DroppedFile(path) => {
                ui.set_dragging(false);
                file_drop::FileDrop::push(&drops, handle.clone(), state.clone(), path.clone());
            }
            WindowEvent::ThemeChanged(theme) => {
                let mut s = state.borrow_mut();
                s.system_dark = *theme == Theme::Dark;
                s.appearance(&ui);
            }
            WindowEvent::Focused(true) if ui.get_page() == "system" => hdr::ui::refresh(&ui),
            _ => {}
        }
        EventResult::Propagate
    });
    let handle = ui.as_weak();
    ui.window().on_close_requested(move || {
        if let Some(ui) = handle.upgrade() {
            ui.invoke_action("quit".into(), "".into());
        }
        slint::CloseRequestResponse::KeepWindowShown
    });
    slint::run_event_loop()
}
