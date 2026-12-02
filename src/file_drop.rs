use crate::exports::{ExportTool, FileKind, MAX_INPUTS};
use crate::{Workbench, state::State};
use slint::{Timer, TimerMode, Weak};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Duration};

#[derive(Default)]
pub struct FileDrop {
    paths: Vec<PathBuf>,
    flush: Timer,
}

impl FileDrop {
    pub fn hover(&self, ui: &Workbench, path: &std::path::Path) {
        if ui.get_dragging() {
            return;
        }
        let page = ui.get_page();
        let kind = FileKind::of(path);
        let accepted = match ExportTool::from_id(&page).filter(ExportTool::requires_files) {
            Some(tool) => kind.is_some_and(|kind| tool.accepts(kind)),
            None if page == "image" => kind == Some(FileKind::Image),
            None => kind.is_some(),
        };
        if accepted {
            ui.set_dragging(true);
        }
    }

    pub fn push(
        batch: &Rc<RefCell<Self>>,
        ui: Weak<Workbench>,
        state: Rc<RefCell<State>>,
        path: PathBuf,
    ) {
        let mut pending = batch.borrow_mut();
        if pending.paths.len() <= MAX_INPUTS {
            pending.paths.push(path);
        }
        let batch = Rc::downgrade(batch);
        // Winit sends one event per file. Wait for the last event in the burst.
        pending.flush.start(
            TimerMode::SingleShot,
            Duration::from_millis(100),
            move || {
                if let (Some(ui), Some(batch)) = (ui.upgrade(), batch.upgrade()) {
                    let paths = std::mem::take(&mut batch.borrow_mut().paths);
                    state.borrow_mut().drop_files(&ui, paths);
                }
            },
        );
    }
}

pub fn destination(page: &str, paths: &[PathBuf]) -> Result<&'static str, &'static str> {
    let kind = paths.first().and_then(|path| FileKind::of(path));
    let Some(kind) = kind else {
        return Err("Drop a supported PDF, image, font, subtitle, audio or video file.");
    };
    if let Some(tool) = ExportTool::from_id(page).filter(ExportTool::requires_files) {
        tool.validate_selection(paths)?;
        return Ok(tool.id);
    }
    if page != "image" && paths.len() == 2 {
        let studio = ExportTool::from_id("subtitle-burn").unwrap();
        if studio.validate_inputs(paths).is_ok() {
            return Ok(studio.id);
        }
    }
    if paths.iter().any(|path| FileKind::of(path) != Some(kind)) {
        return Err("Drop files of the same supported type together.");
    }
    if page == "image" && kind != FileKind::Image {
        return Err("Drop a PNG, JPEG, WebP, BMP, GIF or TIFF in Image inspector.");
    }
    let id = match kind {
        FileKind::Pdf if paths.len() > 1 => "pdf-merge",
        FileKind::Pdf => "pdf-pages",
        FileKind::Video => "video-gif",
        FileKind::Audio => "audio-trim",
        FileKind::Subtitle => "subtitle-convert",
        FileKind::Font => "font-info",
        FileKind::Generated => unreachable!(),
        FileKind::Image if paths.len() == 1 => return Ok("image"),
        FileKind::Image if page != "image" => "pdf-images",
        FileKind::Image => return Err("Image inspector accepts one file at a time."),
    };
    ExportTool::from_id(id).unwrap().validate_inputs(paths)?;
    Ok(id)
}
