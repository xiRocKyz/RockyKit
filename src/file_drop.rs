use crate::exports::{ExportTool, FileKind, MAX_INPUTS};
use crate::{Workbench, state::State};
use slint::{Timer, TimerMode, Weak};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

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
            Some(tool) => tool.accepts_path(path),
            None if page == "image" => kind == Some(FileKind::Image),
            None if page == "table-data" => table_mode(path).is_some(),
            None if page == "zip-list" => crate::archive::is_zip_path(path),
            None => true,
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
    let Some(first) = paths.first() else {
        return Err("Choose at least one file.");
    };
    if let Some(tool) = ExportTool::from_id(page).filter(ExportTool::requires_files) {
        tool.validate_selection(paths)?;
        return Ok(tool.id);
    }
    if page == "file-inspect" {
        return if paths.len() == 1 {
            Ok("file-inspect")
        } else {
            Err("File inspector accepts one file at a time.")
        };
    }
    if page == "table-data" {
        return if paths.len() == 1 && table_mode(first).is_some() {
            Ok("table-data")
        } else {
            Err("Choose one CSV, TSV or JSON file.")
        };
    }
    if page == "zip-list" {
        return if paths.len() == 1 && crate::archive::is_zip_path(first) {
            Ok("zip-list")
        } else {
            Err("Choose one ZIP archive.")
        };
    }
    if page != "image" && paths.len() == 1 {
        if table_mode(first).is_some() {
            return Ok("table-data");
        }
        if crate::archive::is_zip_path(first) {
            return Ok("zip-list");
        }
    }
    let Some(kind) = FileKind::of(first) else {
        return match (page, paths.len()) {
            ("image", _) => Err("Drop a PNG, JPEG, WebP, BMP, GIF or TIFF in Image inspector."),
            (_, 1) => Ok("file-inspect"),
            _ => route_archive(paths),
        };
    };
    if page != "image" && paths.len() == 2 {
        let studio = ExportTool::from_id("subtitle-burn").unwrap();
        if studio.validate_inputs(paths).is_ok() {
            return Ok(studio.id);
        }
    }
    if paths.iter().any(|path| FileKind::of(path) != Some(kind)) {
        return if page == "image" {
            Err("Drop one supported image in Image inspector.")
        } else {
            route_archive(paths)
        };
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
        FileKind::Any | FileKind::Generated => unreachable!(),
        FileKind::Image if paths.len() == 1 => return Ok("image"),
        FileKind::Image if page != "image" => "pdf-images",
        FileKind::Image => return Err("Image inspector accepts one file at a time."),
    };
    ExportTool::from_id(id).unwrap().validate_inputs(paths)?;
    Ok(id)
}

fn route_archive(paths: &[PathBuf]) -> Result<&'static str, &'static str> {
    let tool = ExportTool::from_id("zip-create").unwrap();
    tool.validate_inputs(paths)?;
    Ok(tool.id)
}

pub fn table_mode(path: &Path) -> Option<usize> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "csv" => Some(0),
        "json" => Some(1),
        "tsv" => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::destination;
    use std::path::PathBuf;

    #[test]
    fn routes_inputs_from_the_workbench_and_respects_the_open_tool() {
        let route = |page, names: &[&str]| {
            destination(page, &names.iter().map(PathBuf::from).collect::<Vec<_>>())
        };
        assert_eq!(route("home", &["report.CSV"]), Ok("table-data"));
        assert_eq!(route("home", &["archive.ZIP"]), Ok("zip-list"));
        assert_eq!(route("home", &["header.bin"]), Ok("file-inspect"));
        assert_eq!(
            route("home", &["header.bin", "report.pdf"]),
            Ok("zip-create")
        );
        assert_eq!(route("home", &["cover.jpg", "pages.png"]), Ok("pdf-images"));
        assert_eq!(
            route("home", &["video.mkv", "captions.vtt"]),
            Ok("subtitle-burn")
        );
        assert_eq!(route("file-inspect", &["report.csv"]), Ok("file-inspect"));
        assert!(route("zip-list", &["report.csv"]).is_err());
        assert!(route("image", &["cover.jpg", "report.csv"]).is_err());
    }
}
