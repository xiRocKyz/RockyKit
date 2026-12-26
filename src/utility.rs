mod applications;
pub(crate) mod audio;
pub(crate) mod automation;
mod data;
pub(crate) mod desktop;
pub(crate) mod events;
mod files;
mod info;
pub(crate) mod layouts;
mod media;
mod record;
pub(crate) mod screens;
mod similar;
mod storage;
pub(crate) mod timing;
mod vision;
pub(crate) fn confirm(title: &str, text: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(text)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
use crate::{UtilityRow, Workbench, tools};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
struct Row {
    key: String,
    title: String,
    detail: String,
    value: String,
    button: String,
    bar: f32,
}
impl Row {
    fn file(title: String, path: &Path, n: u64) -> Self {
        Self {
            title,
            detail: path.to_string_lossy().into_owned(),
            value: storage::bytes(n),
            button: "Show".into(),
            key: String::new(),
            bar: 0.,
        }
    }
}
struct Report {
    summary: String,
    rows: Vec<Row>,
}
impl Report {
    fn message(text: &str) -> Self {
        Self {
            summary: text.into(),
            rows: vec![],
        }
    }
    fn show(self, ui: &Workbench) {
        ui.set_leftover_selected(0);
        ui.set_util_status(self.summary.into());
        ui.set_util_rows(ModelRc::new(VecModel::from(
            self.rows
                .into_iter()
                .map(|r| UtilityRow {
                    title: r.title.into(),
                    detail: r.detail.into(),
                    value: r.value.into(),
                    bar: r.bar,
                    button: r.button.into(),
                    key: r.key.into(),
                    selected: false,
                })
                .collect::<Vec<_>>(),
        )));
    }
}

// Only keep small selections and form fields between tabs. Jobs, rendered previews,
// parsed subtitles and result lists belong exclusively to the visible page.
pub(crate) struct FileDraft {
    text: SharedString,
    find: SharedString,
    replace: SharedString,
    format: i32,
    source: Option<PathBuf>,
    reference: Option<PathBuf>,
    watermark: Option<PathBuf>,
    paths: Vec<PathBuf>,
}

#[derive(Default)]
pub struct Session {
    review: applications::Review,
    inspection: Option<(ModelRc<UtilityRow>, SharedString, SharedString)>,
    finish: Option<Arc<AtomicBool>>,
    external_worker: Option<std::thread::JoinHandle<()>>,
    source: Option<PathBuf>,
    cues: Vec<media::Cue>,
    reference: Option<PathBuf>,
    watermark: Option<PathBuf>,
    batch: files::Batch,
    preview: Option<screens::Restore>,
    timer: slint::Timer,
    stop: Option<Arc<AtomicBool>>,
    folder: Option<PathBuf>,
}
pub(crate) fn device_choices() -> Vec<crate::HdrChoice> {
    let mut choices = audio::list()
        .rows
        .into_iter()
        .map(|r| {
            let prefix = if r.detail == "Output" { "out" } else { "mic" };
            crate::HdrChoice {
                id: format!("{prefix}:{}", r.key).into(),
                name: format!("{} · {}", r.detail, r.title).into(),
                ..Default::default()
            }
        })
        .collect::<Vec<_>>();
    for r in screens::list().rows {
        choices.push(crate::HdrChoice {
            id: format!("screen:{}", r.key).into(),
            name: format!("Display · {}", r.title).into(),
            ..Default::default()
        })
    }
    choices
}
impl Drop for Session {
    fn drop(&mut self) {
        self.cancel()
    }
}
impl Session {
    pub(crate) fn take_draft(&mut self, ui: &Workbench) -> FileDraft {
        let field = |value: SharedString| {
            if value.len() <= 4096 {
                value
            } else {
                SharedString::default()
            }
        };
        FileDraft {
            text: field(ui.get_util_text()),
            find: field(ui.get_util_find()),
            replace: field(ui.get_util_replace()),
            format: ui.get_util_format(),
            source: self.source.take(),
            reference: self.reference.take(),
            watermark: self.watermark.take(),
            paths: self.batch.take_paths(),
        }
    }
    pub(crate) fn restore_draft(&mut self, ui: &Workbench, draft: FileDraft) {
        ui.set_util_text(draft.text);
        ui.set_util_find(draft.find);
        ui.set_util_replace(draft.replace);
        ui.set_util_format(draft.format);
        if let Some(path) = draft.reference {
            ui.set_reference_name(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .as_ref()
                    .into(),
            );
            self.reference = Some(path);
        }
        if let Some(path) = draft.watermark {
            ui.set_util_path(path.to_string_lossy().as_ref().into());
            self.watermark = Some(path);
        }
        if !draft.paths.is_empty() {
            self.batch.select(ui, draft.paths);
        }
        if let Some(source) = draft.source {
            self.select_media(ui, source);
        }
    }

    pub(crate) fn drop_files(&mut self, ui: &Workbench, mut paths: Vec<PathBuf>) {
        use crate::exports::FileKind;
        let id = ui.get_util_id();
        let count = paths.len();
        if ui.get_util_busy() {
            ui.set_notice("Finish or cancel the current job before dropping files.".into());
            return;
        }
        if count == 0 || count > crate::exports::MAX_INPUTS {
            ui.set_notice("Drop up to 64 items at once.".into());
            return;
        }
        ui.set_notice("".into());
        if id == "util-compare" {
            if count != 2 || !paths.iter().all(|p| p.is_dir()) {
                ui.set_notice("Drop two folders to compare.".into());
                return;
            }
            let right = paths.pop().unwrap();
            let left = paths.pop().unwrap();
            return self.compare(ui, left, right);
        }
        if !paths.iter().all(|p| p.is_file()) {
            ui.set_notice("Choose files for this tool.".into());
            return;
        }
        match id.as_str() {
            "util-rename" => return self.batch.select(ui, paths),
            "util-bulk"
                if paths
                    .iter()
                    .all(|p| FileKind::of(p) == Some(FileKind::Image)) =>
            {
                let format = ["JPG", "PNG", "WebP"]
                    .get(ui.get_util_format() as usize)
                    .copied()
                    .unwrap_or("JPG");
                return self.bulk(ui, format, Some(paths), false);
            }
            "util-bulk" => {
                ui.set_notice("Drop supported images.".into());
                return;
            }
            _ if count != 1 => {
                ui.set_notice("Drop one file at a time.".into());
                return;
            }
            _ => {}
        }
        let path = paths.pop().unwrap();
        let kind = FileKind::of(&path);
        let valid = match id.as_str() {
            "util-preview" => return self.quick(ui, path),
            "util-hash" => return self.hash(ui, path, ui.get_util_format() == 1),
            "util-animate" => path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("gif") || ext.eq_ignore_ascii_case("webp")
            }),
            "util-denoise" => matches!(kind, Some(FileKind::Audio | FileKind::Video)),
            "util-sync" => kind == Some(FileKind::Subtitle),
            _ => kind == Some(FileKind::Video),
        };
        if valid {
            self.select_media(ui, path)
        } else {
            ui.set_notice("This file type is unsupported by the current tool.".into())
        }
    }

    fn hash(&mut self, ui: &Workbench, path: PathBuf, long: bool) {
        let expected = ui.get_util_text().to_string();
        self.worker(ui, move |stop| data::checksum(&path, &expected, long, stop));
    }
    fn compare(&mut self, ui: &Workbench, left: PathBuf, right: PathBuf) {
        ui.set_util_path(format!("{} ↔ {}", left.display(), right.display()).into());
        self.worker(ui, move |stop| data::compare(&left, &right, stop));
    }
    fn bulk(&mut self, ui: &Workbench, value: &str, dropped: Option<Vec<PathBuf>>, folder: bool) {
        let edge = ui.get_util_text().trim().parse().unwrap_or(u32::MAX);
        let quality = ui.get_util_find().trim().parse().unwrap_or(0);
        if edge > 8192 || !(1..=100).contains(&quality) {
            ui.set_util_status("Use 0–8192 for the maximum edge and 1–100 for quality.".into());
            return;
        }
        let (files, source) = if let Some(files) = dropped {
            (files, None)
        } else if folder {
            let Some(dir) = rfd::FileDialog::new()
                .set_title("Choose the source folder")
                .pick_folder()
            else {
                return;
            };
            (Vec::new(), Some(dir))
        } else {
            let Some(files) = rfd::FileDialog::new()
                .add_filter("Images", crate::exports::FileKind::Image.extensions())
                .pick_files()
            else {
                return;
            };
            (files, None)
        };
        let Some(destination) = rfd::FileDialog::new()
            .set_title("Save new images in")
            .pick_folder()
        else {
            return;
        };
        let job = data::Batch {
            source,
            files,
            destination,
            logo: self.watermark.clone(),
            edge,
            quality,
            format: value.to_lowercase(),
        };
        self.worker(ui, move |stop| job.run(stop));
    }
    fn cancel(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Release)
        }
        if let Some(join) = self.external_worker.take() {
            let _ = join.join();
        }
        self.finish = None;
    }
    pub fn leave(&mut self, ui: &Workbench) {
        *self = Self::default();
        ui.set_leftover_selected(0);
        ui.set_review_name("".into());
        ui.set_inspecting(false);
        ui.set_util_busy(false);
        ui.set_util_preview(false);
        ui.set_util_text("".into());
        ui.set_util_image(Default::default());
        ui.set_reference_name("".into());
        ui.set_util_id("".into());
        ui.set_util_name("".into());
        ui.set_util_hint("".into());
        ui.set_util_format(0);
        ui.set_util_find("".into());
        ui.set_util_replace("".into());
        ui.set_util_rows(ModelRc::default());
        ui.set_rule_choices(ModelRc::default());
        ui.set_rule_names(ModelRc::default());
        ui.set_util_path("".into());
        ui.set_util_status("".into());
    }
    pub fn open(&mut self, ui: &Workbench, id: &str) {
        let file_tool = tools::TOOLS.iter().find(|t| t.id == id);
        let Some(name) = file_tool
            .map(|t| t.name)
            .or_else(|| tools::system_actions().find(|a| a.0 == id).map(|a| a.1))
        else {
            return;
        };
        ui.set_util_name(name.into());
        ui.set_util_id(id.into());
        let defaults = match id {
            "util-animate" => ("480", "15"),
            "util-denoise" => ("12", ""),
            "util-compress" => ("25", ""),
            "util-sync" => ("0", "1"),
            _ => ("", ""),
        };
        if !defaults.0.is_empty() {
            ui.set_util_text(defaults.0.into());
            ui.set_util_find(defaults.1.into());
        }
        if id == "util-bulk" {
            ui.set_util_text("1920".into());
            ui.set_util_find("85".into());
        }
        if id == "util-rename" {
            ui.set_util_text("{n} - {name}".into())
        }
        ui.set_util_hint(if let Some(tool) = file_tool {tool.description} else { match id {
            "util-record"=>"Record the entire desktop to MP4 for up to 30 minutes. Stop and save before leaving this tool. Leaving discards the recording.",
            "util-similar"=>"Compare images, video or audio samples locally. Review likely matches in Explorer. Nothing is deleted.",
            "util-clipboard"=>"Optional text history for this session. Copy plain, then paste with Ctrl+V. Ctrl+Alt+V pastes plain text. Turning history off clears pins.",
            "util-pin"=>"Press Ctrl+Alt+T to pin or unpin the active window. Turning this off releases your pins.",
            "util-layouts"=>"Save open window positions by application. Reopen the same apps before restoring. Multiple windows match in stacking order.",
            "util-startup"=>"Review sign-in entries and check flagged commands. Disable or restore your own entries here. Windows manages machine-wide and packaged apps.",
            "util-info"=>"Read hardware and storage information from Windows. Temperature and battery details depend on the sensors available.",
            "util-apps"=>"Choose Review to uninstall a desktop app. Check remaining files, folders and registry entries before removing anything.",
            "util-rules"=>"Enable Automation for app and device rules. App actions follow focus unless marked as running. Video rules use Windows media sessions and Auto HDR signals.",
            "util-ocr"=>"Move the pointer to the display to capture, then drag over text in the preview. Windows OCR runs locally.",
            "util-color"=>"Move the pointer to the display to capture, then click a pixel in the preview for its RGB and hex values.",
            "util-locks"=>"Check which applications Windows reports as using a file. Processes are left running.",
            "util-awake"=>"Prevent automatic sleep or keep the display lit. Leave the minutes blank for no time limit. Closing the Workbench stops this request.",
            "util-schedule"=>"Run one action after a delay. A new timer replaces the previous one. Closing the Workbench cancels it.",
            "util-audio"=>"Use Ctrl+Alt+F9 for the next output and Ctrl+Alt+F10 for the next microphone. Apps with separate routing may keep their selection.",
            "util-display"=>"Save current resolutions, positions, rotation, refresh rates and available HDR states. Use the same connected monitors.",
            "util-storage"=>"See space by category, largest top-level folders and individual files. Sizes include every file name.",
            _=>"Only nonempty files with matching sizes are hashed. Preview matches or open Explorer. Recycle rechecks both files before moving one copy.",
        }}.into());
        match id {
            "util-rules" => automation::edit(ui, "open", ""),
            "util-info" => self.worker(ui, |stop| info::report(stop)),
            "util-startup" | "util-apps" => {
                let startup = id == "util-startup";
                let filter = ui.get_util_text().to_string();
                self.worker(ui, move |stop| applications::list(startup, &filter, stop));
            }
            "util-layouts" => layouts::edit("list", "").show(ui),
            "util-audio" => audio::shortcuts(ui, false),
            "util-display" => screens::list().show(ui),
            _ => {}
        }
    }
    fn worker(
        &mut self,
        ui: &Workbench,
        work: impl FnOnce(&Arc<AtomicBool>) -> Report + Send + 'static,
    ) {
        self.cancel();
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        ui.set_leftover_selected(0);
        ui.set_util_busy(true);
        ui.set_util_rows(ModelRc::default());
        ui.set_util_status("Working…".into());
        let weak = ui.as_weak();
        let task = std::thread::Builder::new()
            .name("utility".into())
            .spawn(move || {
                let result = work(&stop);
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    if !stop.load(Ordering::Acquire) {
                        ui.set_util_busy(false);
                        result.show(&ui);
                    }
                });
            });
        if task.is_err() {
            ui.set_util_busy(false);
            ui.set_util_status("Could not start worker.".into());
        } else if matches!(
            ui.get_util_id().as_str(),
            "util-record"
                | "util-convert"
                | "util-compress"
                | "util-animate"
                | "util-crop"
                | "util-denoise"
                | "util-tonemap"
                | "util-sync"
                | "util-preview"
        ) {
            // Join after signalling cancellation so helpers cannot outlive an orderly quit.
            self.external_worker = task.ok();
        }
    }
    pub(crate) fn quick(&mut self, ui: &Workbench, path: PathBuf) {
        ui.set_util_image(Default::default());
        ui.set_util_path(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref()
                .into(),
        );
        let weak = ui.as_weak();
        self.worker(ui, move |stop| {
            use crate::exports::FileKind;
            use std::io::Read;
            let image = match FileKind::of(&path) {
                Some(kind @ (FileKind::Video | FileKind::Audio | FileKind::Pdf)) => {
                    match media::still(&path, kind, None, stop) {
                        Ok(img) => Some(img),
                        Err(msg) => return Report::message(msg),
                    }
                }
                _ => crate::images::decode(&path, stop).ok().map(|(img, _)| img),
            };
            if let Some(img) = image {
                let pixels = if img.width() > 1280 || img.height() > 800 {
                    img.thumbnail(1280, 800)
                } else {
                    img
                }
                .into_rgba8();
                let done = stop.clone();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    if !done.load(Ordering::Acquire) {
                        ui.set_util_image(slint::Image::from_rgba8(slint::SharedPixelBuffer::<
                            slint::Rgba8Pixel,
                        >::clone_from_slice(
                            pixels.as_raw(),
                            pixels.width(),
                            pixels.height(),
                        )))
                    }
                });
                return Report::message("");
            }
            let mut bytes = Vec::new();
            if std::fs::File::open(&path)
                .and_then(|f| f.take(32768).read_to_end(&mut bytes))
                .is_err()
            {
                return Report::message("Cannot read file.");
            }
            if !bytes.contains(&0)
                && std::str::from_utf8(&bytes)
                    .err()
                    .is_none_or(|e| e.error_len().is_none())
            {
                return Report::message(&String::from_utf8_lossy(&bytes));
            }
            Report::message(
                &bytes
                    .chunks(16)
                    .take(64)
                    .enumerate()
                    .map(|(i, b)| format!("{:04X}    {:02X?}", i * 16, b))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        })
    }
    pub fn action(&mut self, ui: &Workbench, action: &str, value: &str) {
        if self.inspection.is_some() && matches!(action, "util-back-results" | "util-cancel") {
            self.cancel();
            if let Some((rows, summary, path)) = self.inspection.take() {
                ui.set_util_rows(rows);
                ui.set_util_status(summary);
                ui.set_util_path(path);
            }
            ui.set_util_image(Default::default());
            ui.set_inspecting(false);
            ui.set_util_busy(false);
            return;
        }
        if action == "util-record-stop" {
            if let Some(f) = self.finish.take() {
                f.store(true, Ordering::Release);
                ui.set_util_status("Finishing recording…".into());
            }
            return;
        }
        if action == "util-cancel" {
            if self.timer.running()
                && matches!(ui.get_util_id().as_str(), "util-color" | "util-ocr")
            {
                self.timer.stop();
                ui.window().set_minimized(false);
            }
            self.cancel();
            ui.set_util_busy(false);
            ui.set_util_status("Cancelled.".into());
            return;
        }
        if ui.get_util_busy() {
            return;
        }
        let id = ui.get_util_id();
        if let Some(preview) = self.preview.take() {
            self.timer.stop();
            if action == "util-keep" {
                preview.keep()
            } else {
                drop(preview)
            }
            ui.set_util_preview(false);
            screens::list().show(ui);
            return;
        }
        match action {
            "util-preview" => {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    self.quick(ui, path)
                }
            }
            "util-frame" | "util-reference" => self.media(ui, action, value),
            "util-layout-save" | "util-layout-remove" => {
                layouts::edit(action, &ui.get_util_text()).show(ui)
            }
            "util-media-pick" | "util-media-run" | "util-nudge" | "util-sync-refresh" => {
                self.media(ui, action, value)
            }
            "util-record-start" => {
                let Some(path) = media::dest("mp4") else {
                    return;
                };
                let mode = value.to_owned();
                let fps = ui.get_util_text().to_string();
                let finish = Arc::new(AtomicBool::new(false));
                let signal = finish.clone();
                self.worker(ui, move |stop| {
                    media::output(&path, "mp4", stop, |out| {
                        record::record(out, &mode, &fps, &signal, stop)
                    })
                    .unwrap_or_else(Report::message)
                });
                if self.external_worker.is_some() {
                    self.finish = Some(finish);
                    ui.set_util_status("● Recording desktop".into());
                }
            }
            "util-hash" => {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    self.hash(ui, path, value == "SHA-512");
                }
            }
            "util-audio-keys" => audio::shortcuts(ui, true),
            "util-compare" => {
                let Some(left) = rfd::FileDialog::new()
                    .set_title("Choose the left folder")
                    .pick_folder()
                else {
                    return;
                };
                let Some(right) = rfd::FileDialog::new()
                    .set_title("Choose the right folder")
                    .pick_folder()
                else {
                    return;
                };
                self.compare(ui, left, right);
            }
            "util-mark" => {
                if self.watermark.is_some() {
                    self.watermark = None
                } else {
                    self.watermark = crate::exports::FileKind::Image.pick_file()
                }
                ui.set_util_path(
                    self.watermark
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default()
                        .into(),
                );
            }
            "util-bulk" | "util-bulk-folder" => {
                self.bulk(ui, value, None, action == "util-bulk-folder")
            }
            "util-rule-add" => automation::edit(ui, "add", value),
            "util-windows" => applications::windows(id == "util-startup"),
            "util-rule-extra" => automation::edit(ui, "extra", value),
            "util-rule-toggle" => automation::edit(ui, "toggle", ""),
            "util-capture" => {
                ui.set_util_image(Default::default());
                ui.set_util_status("".into());
                ui.set_util_busy(true);
                let weak = ui.as_weak();
                ui.window().set_minimized(true);
                self.timer.start(
                    slint::TimerMode::SingleShot,
                    std::time::Duration::from_secs(2),
                    move || {
                        if let Some(ui) = weak.upgrade() {
                            if let Some(p) = vision::snapshot() {
                                ui.set_util_image(slint::Image::from_rgba8(p))
                            } else {
                                ui.set_util_status(
                                    "Capture unavailable. The limit is 10 megapixels.".into(),
                                )
                            }
                            ui.set_util_busy(false);
                            ui.window().set_minimized(false);
                        }
                    },
                );
            }
            "util-read" => {
                if let Some(p) = ui.get_util_image().to_rgba8() {
                    if id == "util-color" {
                        vision::read(&p, value, true).show(ui)
                    } else {
                        let coords = value.to_owned();
                        self.worker(ui, move |_| vision::read(&p, &coords, false))
                    }
                }
            }
            "util-discard" => {
                ui.set_util_image(Default::default());
                ui.set_util_status("".into());
            }
            "util-locks" => {
                if let Some(p) = rfd::FileDialog::new().pick_file() {
                    ui.set_util_path(p.to_string_lossy().as_ref().into());
                    self.worker(ui, move |_| files::locks(&p));
                }
            }
            "util-rename-edit" => self.batch.edit(ui),
            "util-pick-batch" | "util-rename-preview" | "util-rename" => {
                self.batch.action(ui, action)
            }
            "util-save-screen" | "util-remove-screen" => {
                screens::edit(&ui.get_util_text(), action == "util-remove-screen").show(ui)
            }
            "util-refresh" => self.open(ui, &id),
            "util-folder" => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    ui.set_util_path(path.to_string_lossy().as_ref().into());
                    self.folder = Some(path);
                    Report::message("").show(ui)
                }
            }
            "util-scan" => {
                let Some(path) = self.folder.clone() else {
                    return;
                };
                self.worker(ui, move |stop| {
                    if id == "util-similar" {
                        similar::scan(&path, stop)
                    } else {
                        storage::scan(&path, id == "util-duplicates", stop)
                    }
                })
            }
            "util-recheck" if id == "util-apps" => {
                let job = self.review.job(None, vec![]);
                self.worker(ui, job);
            }
            "util-extra-folder" if id == "util-apps" => {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("Also check this folder for matching app files")
                    .pick_folder()
                    && self.review.extra_folder(folder)
                {
                    let job = self.review.job(None, vec![]);
                    self.worker(ui, job);
                }
            }
            "util-leftover" if id == "util-apps" => self.review.toggle(ui, value),
            "util-remove-leftovers" if id == "util-apps" => {
                if let Some(selected) = self.review.confirm_removal(ui) {
                    let job = self.review.job(None, selected);
                    self.worker(ui, job);
                }
            }
            "util-inspect" if matches!(id.as_str(), "util-duplicates" | "util-similar") => {
                let Some(row) = value
                    .parse()
                    .ok()
                    .and_then(|i| ui.get_util_rows().row_data(i))
                else {
                    return;
                };
                self.inspection =
                    Some((ui.get_util_rows(), ui.get_util_status(), ui.get_util_path()));
                ui.set_inspecting(true);
                self.quick(ui, PathBuf::from(row.detail.as_str()));
            }
            "util-recycle" if id == "util-duplicates" => {
                if let Some(item) = value.parse().ok().and_then(|i| storage::selection(ui, i)) {
                    self.worker(ui, move |stop| item.recycle(stop));
                }
            }
            "util-row" => {
                let Some(row) = value
                    .parse()
                    .ok()
                    .and_then(|i| ui.get_util_rows().row_data(i))
                else {
                    return;
                };
                if id == "util-startup" {
                    if applications::switch(&row.key, &row.button) {
                        self.open(ui, &id)
                    } else if row.button != "Windows" {
                        ui.set_util_status(
                            "Entry unchanged. Check permissions or an existing name.".into(),
                        )
                    }
                } else if id == "util-apps" && row.button == "Details" {
                    rfd::MessageDialog::new()
                        .set_title("Possible leftover")
                        .set_description(format!("{}\n\n{}", row.title, row.detail))
                        .show();
                } else if id == "util-apps" && row.button == "Review" {
                    ui.set_review_name(row.title.clone());
                    self.review.open(&row.key).show(ui)
                } else if id == "util-apps" && row.button == "Uninstall…" {
                    if !self.review.matches(&row.key) {
                        ui.set_util_status("The registration changed. Refresh the list.".into());
                        return;
                    }
                    match applications::uninstall(&row.key) {
                        Ok(child) => {
                            let job = self.review.job(Some(child), vec![]);
                            self.worker(ui, job);
                            if ui.get_util_busy() {
                                ui.set_util_status(
                                    "Waiting for uninstall to finish… Cancel stops the scan only."
                                        .into(),
                                );
                            }
                        }
                        Err(reason) => ui.set_util_status(reason.into()),
                    }
                } else if id == "util-rules" {
                    automation::edit(ui, "remove", value)
                } else if id == "util-audio" {
                    audio::select(&row.key).show(ui)
                } else if id == "util-layouts" {
                    layouts::edit("restore", &row.key).show(ui)
                } else if id == "util-display" {
                    let prefs = crate::hdr::Preferences::path()
                        .map(|p| crate::hdr::Preferences::load(&p))
                        .unwrap_or_default();
                    self.preview = prefs
                        .layouts
                        .get(row.key.as_str())
                        .and_then(|l| screens::Restore::switch(l, true));
                    if self.preview.is_some() {
                        let weak = ui.as_weak();
                        self.timer.start(
                            slint::TimerMode::SingleShot,
                            std::time::Duration::from_secs(15),
                            move || {
                                if let Some(ui) = weak.upgrade() {
                                    ui.invoke_action("util-revert".into(), "".into())
                                }
                            },
                        );
                        ui.set_util_preview(true);
                        ui.set_util_status(
                            "Reverting in 15 seconds unless you keep this profile.".into(),
                        );
                    } else {
                        ui.set_util_status(
                            "Could not apply this layout to the connected displays.".into(),
                        )
                    }
                } else if row.button == "Show" && Path::new(row.detail.as_str()).exists() {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(format!("/select,{}", row.detail))
                        .spawn();
                }
            }
            _ => {}
        }
    }
}
