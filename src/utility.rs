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
use crate::{UtilityRow, Workbench, tools::SYSTEM_ACTIONS};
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
                })
                .collect::<Vec<_>>(),
        )));
    }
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
        ui.set_inspecting(false);
        ui.set_util_busy(false);
        ui.set_util_preview(false);
        ui.set_util_text("".into());
        ui.set_util_image(Default::default());
        ui.set_reference_name("".into());
        ui.set_util_choice("".into());
        ui.set_util_find("".into());
        ui.set_util_replace("".into());
        ui.set_util_rows(ModelRc::default());
        ui.set_rule_choices(ModelRc::default());
        ui.set_rule_names(ModelRc::default());
        ui.set_util_choices(ModelRc::default());
        ui.set_util_path("".into());
        ui.set_util_status("".into());
    }
    pub fn open(&mut self, ui: &Workbench, id: &str) {
        let mut choices = SYSTEM_ACTIONS
            .iter()
            .filter(|a| a.0.starts_with("util-"))
            .map(|a| SharedString::from(a.1))
            .collect::<Vec<_>>();
        choices.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        let Some(entry) = SYSTEM_ACTIONS.iter().find(|a| a.0 == id) else {
            return;
        };
        let Some(index) = choices.iter().position(|s| s == entry.1) else {
            return;
        };
        ui.set_util_choice(choices[index].clone());
        ui.set_util_choices(ModelRc::new(VecModel::from(choices)));
        ui.set_util_index(index as i32);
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
        ui.set_util_hint(match id {
            "util-record"=>"Record the entire desktop to MP4 for up to 30 minutes. Stop and save before leaving this tool. Leaving discards the recording.",
            "util-similar"=>"Compare images, video or audio samples locally. Review likely matches in Explorer. Nothing is deleted.",
            "util-compress"=>"Estimate a video bitrate from the duration and target size. MP4 output size varies with the content.",
            "util-convert"=>"Choose a format and encoder. Hardware choices require a compatible GPU and driver.",
            "util-crop"=>"Crop in pixels from the upper left, then resize proportionally. Leave either field blank to skip it. Use even dimensions.",
            "util-sync"=>"Preview cue times before and after adjustments. Negative values move subtitles earlier. Scale applies before the offset.",
            "util-tonemap"=>"Map tagged HDR video to standard BT.709 MP4. Choose a tone curve for the highlights.",
            "util-animate"=>"Reduce frame rate and width for looping WebP or GIF output. Processes the first two minutes.",
            "util-denoise"=>"Reduce steady noise on the first audio track. Higher settings can affect speech.",
            "util-clipboard"=>"Optional text history for this session. Copy plain, then paste with Ctrl+V. Ctrl+Alt+V pastes plain text. Turning history off clears pins.",
            "util-pin"=>"Press Ctrl+Alt+T to pin or unpin the active window. Turning this off releases your pins.",
            "util-preview"=>"Choose a file or enable Ctrl+Alt+Space for one selected file in Explorer. Preview images or text, plus PDF, video and audio with optional components.",
            "util-layouts"=>"Save open window positions by application. Reopen the same apps before restoring. Multiple windows match in stacking order.",
            "util-hash"=>"Calculate a checksum or compare it with the expected hexadecimal digest.",
            "util-compare"=>"Compare relative paths and sizes, then hash equal-sized files. Links and offline placeholders are skipped.",
            "util-bulk"=>"Export a folder tree or up to 250 selected images, one at a time. Optional image watermark in the lower right. Existing files stay intact.",
            "util-startup"=>"Review sign-in entries and check flagged commands. Disable or restore your own entries here. Windows manages machine-wide and packaged apps.",
            "util-info"=>"Read hardware and storage information from Windows. Temperature and battery details depend on the sensors available.",
            "util-apps"=>"Review installed desktop applications and possible leftover folders. Use Windows Apps for packaged software.",
            "util-rules"=>"Enable Automation for app and device rules. App actions follow focus unless marked as running. Video rules use Windows media sessions and Auto HDR signals.",
            "util-ocr"=>"Move the pointer to the display to capture, then drag over text in the preview. Windows OCR runs locally.",
            "util-color"=>"Move the pointer to the display to capture, then click a pixel in the preview for its RGB and hex values.",
            "util-locks"=>"Check which applications Windows reports as using a file. Processes are left running.",
            "util-rename"=>"Preview changes as you type. Use {name} for the original stem and {n} for a sequence. Find and replace applies to the stem. Extensions are preserved.",
            "util-awake"=>"Prevent automatic sleep or keep the display lit. Leave the minutes blank for no time limit. Closing the Workbench stops this request.",
            "util-schedule"=>"Run one action after a delay. A new timer replaces the previous one. Closing the Workbench cancels it.",
            "util-audio"=>"Use Ctrl+Alt+F9 for the next output and Ctrl+Alt+F10 for the next microphone. Apps with separate routing may keep their selection.",
            "util-display"=>"Save current resolutions, positions, rotation, refresh rates and available HDR states. Use the same connected monitors.",
            "util-storage"=>"See space by category, largest top-level folders and individual files. Sizes include every file name.",
            _=>"Only nonempty files with matching sizes are hashed. Preview matches or open Explorer. Recycle rechecks both files before moving one copy.",
        }.into());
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
                    let expected = ui.get_util_text().to_string();
                    let long = value == "SHA-512";
                    self.worker(ui, move |stop| data::checksum(&path, &expected, long, stop));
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
                ui.set_util_path(format!("{} ↔ {}", left.display(), right.display()).into());
                self.worker(ui, move |stop| data::compare(&left, &right, stop));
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
                let edge = ui.get_util_text().trim().parse().unwrap_or(u32::MAX);
                let quality = ui.get_util_find().trim().parse().unwrap_or(0);
                if edge > 8192 || !(1..=100).contains(&quality) {
                    ui.set_util_status(
                        "Use 0–8192 for the maximum edge and 1–100 for quality.".into(),
                    );
                    return;
                }
                let (files, source) = if action == "util-bulk-folder" {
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
            "util-recheck" => self.review.refresh().show(ui),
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
                } else if id == "util-apps" && row.button == "Recheck" {
                    self.review.refresh().show(ui)
                } else if id == "util-apps" && row.button == "Review" {
                    self.review.open(&row.key).show(ui)
                } else if id == "util-apps" && row.button == "Uninstall…" {
                    ui.set_util_status(applications::uninstall(&row.key).into())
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
