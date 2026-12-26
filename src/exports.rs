use crate::{Workbench, state::State, tools::positive_integer};
use slint::ComponentHandle;
use std::io::{Read, Seek, SeekFrom};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub const MAX_INPUTS: usize = 64;
pub(crate) const MEDIA_FORMATS: &str = "mov,matroska,webm,avi,wav,mp3,flac,ogg,aac";
const MAX_MEDIA_REPORT_BYTES: u64 = 256 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Pdf,
    Video,
    Audio,
    Image,
    Subtitle,
    Font,
    Any,
    Generated,
}

impl FileKind {
    pub fn pick_file(self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter(self.label(), self.extensions())
            .pick_file()
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Pdf => &["pdf"],
            Self::Video => &["mp4", "mov", "mkv", "webm", "avi"],
            Self::Audio => &["wav", "mp3", "flac", "m4a", "ogg", "opus", "aac"],
            Self::Image => &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"],
            Self::Subtitle => &["srt", "vtt"],
            Self::Font => &["ttf", "otf", "ttc", "otc"],
            Self::Any | Self::Generated => &[],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Image => "Image",
            Self::Subtitle => "Subtitles",
            Self::Font => "OpenType and TrueType fonts",
            Self::Any => "All files",
            Self::Generated => "Generated image",
        }
    }

    pub fn of(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?;
        [
            Self::Pdf,
            Self::Video,
            Self::Audio,
            Self::Image,
            Self::Subtitle,
            Self::Font,
        ]
        .into_iter()
        .find(|kind| {
            kind.extensions()
                .iter()
                .any(|suffix| ext.eq_ignore_ascii_case(suffix))
        })
    }
}

pub struct ExportTool {
    pub id: &'static str,
    pub input: FileKind,
    pub extension: &'static str,
}

impl ExportTool {
    pub fn from_id(id: &str) -> Option<Self> {
        let (id, input, extension) = match id {
            "pdf-pages" => ("pdf-pages", FileKind::Pdf, "pdf"),
            "pdf-merge" => ("pdf-merge", FileKind::Pdf, "pdf"),
            "pdf-rotate" => ("pdf-rotate", FileKind::Pdf, "pdf"),
            "pdf-compress" => ("pdf-compress", FileKind::Pdf, "pdf"),
            "pdf-crop" => ("pdf-crop", FileKind::Pdf, "pdf"),
            "pdf-number" => ("pdf-number", FileKind::Pdf, "pdf"),
            "pdf-images" => ("pdf-images", FileKind::Image, "pdf"),
            "pdf-render" => ("pdf-render", FileKind::Pdf, "png"),
            "pdf-render-zip" => ("pdf-render-zip", FileKind::Pdf, "zip"),
            "pdf-preflight" => ("pdf-preflight", FileKind::Pdf, "txt"),
            "video-gif" => ("video-gif", FileKind::Video, "gif"),
            "video-mute" => ("video-mute", FileKind::Video, "mkv"),
            "audio-export" => ("audio-export", FileKind::Video, "mp3"),
            "video-trim" => ("video-trim", FileKind::Video, "mp4"),
            "video-frame" => ("video-frame", FileKind::Video, "png"),
            "video-contact" => ("video-contact", FileKind::Video, "png"),
            "audio-trim" => ("audio-trim", FileKind::Audio, "wav"),
            "audio-normalise" => ("audio-normalise", FileKind::Audio, "wav"),
            "audio-waveform" => ("audio-waveform", FileKind::Audio, "png"),
            "audio-convert" => ("audio-convert", FileKind::Audio, "wav"),
            "image-convert" => ("image-convert", FileKind::Image, "png"),
            "image-resize" => ("image-resize", FileKind::Image, "png"),
            "image-crop" => ("image-crop", FileKind::Image, "png"),
            "image-compress" => ("image-compress", FileKind::Image, "jpg"),
            "image-strip" => ("image-strip", FileKind::Image, "png"),
            "pdf-booklet" => ("pdf-booklet", FileKind::Pdf, "pdf"),
            "pdf-nup" => ("pdf-nup", FileKind::Pdf, "pdf"),
            "pdf-text" => ("pdf-text", FileKind::Pdf, "txt"),
            "subtitle-convert" => ("subtitle-convert", FileKind::Subtitle, "srt"),
            "subtitle-burn" => ("subtitle-burn", FileKind::Video, "mp4"),
            "font-info" => ("font-info", FileKind::Font, "json"),
            "zip-create" => ("zip-create", FileKind::Any, "zip"),
            "audio-info" => ("audio-info", FileKind::Audio, "json"),
            "video-info" => ("video-info", FileKind::Video, "json"),
            "audio-fade" => ("audio-fade", FileKind::Audio, "wav"),
            "image-tiles" => ("image-tiles", FileKind::Image, "zip"),
            "image-clip" => ("image-clip", FileKind::Image, "png"),
            "image-social" => ("image-social", FileKind::Image, "png"),
            "image-stitch" => ("image-stitch", FileKind::Image, "png"),
            "image-favicon" => ("image-favicon", FileKind::Image, "ico"),
            "image-base64" => ("image-base64", FileKind::Image, "txt"),
            "image-matte" => ("image-matte", FileKind::Image, "png"),
            "image-carousel" => ("image-carousel", FileKind::Image, "zip"),
            "image-watermark" => ("image-watermark", FileKind::Image, "png"),
            "image-mask" => ("image-mask", FileKind::Image, "png"),
            "image-dither" => ("image-dither", FileKind::Image, "png"),
            "image-noise" => ("image-noise", FileKind::Image, "png"),
            "image-palette" => ("image-palette", FileKind::Image, "txt"),
            "image-cvd" => ("image-cvd", FileKind::Image, "png"),
            "qr" => ("qr", FileKind::Generated, "png"),
            "placeholder" => ("placeholder", FileKind::Generated, "png"),
            "barcode" => ("barcode", FileKind::Generated, "png"),
            _ => return None,
        };
        Some(Self {
            id,
            input,
            extension,
        })
    }

    pub fn multiple(&self) -> bool {
        matches!(
            self.id,
            "pdf-merge" | "pdf-images" | "image-stitch" | "image-watermark" | "zip-create"
        )
    }

    pub fn requires_files(&self) -> bool {
        self.input != FileKind::Generated
    }

    pub fn accepts_path(&self, path: &Path) -> bool {
        self.input == FileKind::Any
            || match FileKind::of(path) {
                Some(kind) => {
                    kind == self.input || self.id == "subtitle-burn" && kind == FileKind::Subtitle
                }
                None => false,
            }
    }

    pub fn validate_selection(&self, paths: &[PathBuf]) -> Result<(), &'static str> {
        if self.id == "subtitle-burn" {
            subtitle_inputs(paths).map(|_| ())
        } else {
            self.validate_inputs(paths)
        }
    }

    pub fn validate_inputs(&self, paths: &[PathBuf]) -> Result<(), &'static str> {
        if self.id == "subtitle-burn" {
            return match subtitle_inputs(paths)? {
                (Some(_), Some(_)) => Ok(()),
                _ => Err("Choose one video and one SRT or WebVTT file."),
            };
        }
        if !self.requires_files() {
            return if paths.is_empty() {
                Ok(())
            } else {
                Err("This generator uses text input.")
            };
        }
        if self.id == "pdf-merge" && !(2..=MAX_INPUTS).contains(&paths.len()) {
            return Err("Choose 2–64 PDFs to merge.");
        }
        if self.id == "pdf-images" && !(1..=MAX_INPUTS).contains(&paths.len()) {
            return Err("Choose 1–64 images.");
        }
        if self.input == FileKind::Any {
            return if (1..=MAX_INPUTS).contains(&paths.len()) {
                Ok(())
            } else {
                Err("Choose 1–64 files.")
            };
        }
        if self.id == "image-stitch"
            && !(2..=crate::image_exports::MAX_STITCH_INPUTS).contains(&paths.len())
        {
            return Err("Choose 2–16 images to stitch.");
        }
        if self.id == "image-watermark" && paths.len() != 2 {
            return Err("Choose a base image and a watermark image.");
        }
        if !self.multiple() && paths.len() != 1 {
            return Err("This tool accepts one file at a time.");
        }
        if paths
            .iter()
            .any(|path| FileKind::of(path) != Some(self.input))
        {
            return Err(match self.input {
                FileKind::Pdf => "Choose a PDF for this tool.",
                FileKind::Video => "Choose an MP4, MOV, MKV, WebM or AVI for this tool.",
                FileKind::Audio => "Choose a WAV, MP3, FLAC, M4A, Ogg, Opus or AAC for this tool.",
                FileKind::Image => "Choose a PNG, JPEG, WebP, BMP, GIF or TIFF.",
                FileKind::Subtitle => "Choose an SRT or WebVTT file.",
                FileKind::Font => "Choose a TTF, OTF, TTC or OTC font.",
                FileKind::Any | FileKind::Generated => unreachable!(),
            });
        }
        Ok(())
    }

    pub fn choose_inputs(&self) -> Option<Vec<PathBuf>> {
        if !self.requires_files() {
            return None;
        }
        if self.input == FileKind::Any {
            rfd::FileDialog::new().pick_files()
        } else if self.id == "image-watermark" {
            let pick = |title| {
                rfd::FileDialog::new()
                    .set_title(title)
                    .add_filter(self.input.label(), self.input.extensions())
                    .pick_file()
            };
            Some(vec![
                pick("Choose base image")?,
                pick("Choose watermark image")?,
            ])
        } else if self.multiple() {
            rfd::FileDialog::new()
                .add_filter(self.input.label(), self.input.extensions())
                .pick_files()
        } else {
            self.input.pick_file().map(|path| vec![path])
        }
    }

    pub fn fields(&self) -> (&'static str, &'static str) {
        match self.id {
            "pdf-pages" | "pdf-rotate" => ("Page range", ""),
            "pdf-crop" => ("Page range", "Margins (points)"),
            "pdf-number" => ("Page range", "Starting number"),
            "pdf-render" => ("Page number", "Long edge (pixels)"),
            "pdf-render-zip" => ("Page range", "Long edge (pixels)"),
            "video-gif" => ("Start (seconds)", "Duration (1–30 seconds)"),
            "video-trim" | "audio-trim" => ("Start (seconds)", "Duration (seconds)"),
            "video-frame" => ("Time (seconds)", ""),
            "video-contact" => ("Frame interval (seconds)", ""),
            "audio-normalise" => ("Target loudness (LUFS)", ""),
            "image-resize" => ("Maximum width (pixels)", "Maximum height (pixels)"),
            "image-crop" => ("Left, top, width, height (pixels)", ""),
            "image-compress" => ("JPEG quality (1–100)", ""),
            "pdf-booklet" => ("Sheet margin (points)", ""),
            "pdf-nup" => ("Pages per sheet (2, 4, 6 or 9)", "Sheet margin (points)"),
            "pdf-text" => ("Page range", ""),
            "subtitle-convert" => ("Offset (seconds)", "Timing multiplier or ratio"),
            "subtitle-burn" => ("Offset (seconds)", ""),
            "audio-fade" => ("Fade in (seconds)", "Fade out (seconds)"),
            "image-tiles" => ("Columns", "Rows"),
            "image-matte" => ("Width × height (pixels)", "Hex colour or transparent"),
            "image-carousel" => ("Tiles (2–10)", ""),
            "image-watermark" => ("Size (% of image)", "Opacity (1–100%)"),
            "image-noise" => ("Amount (1–100)", "Seed"),
            "image-palette" => ("Maximum colours (1–12)", ""),
            "qr" => ("QR content", "Pixels per module (4–32)"),
            "placeholder" => ("Width × height (pixels)", "Fill colour (hex)"),
            "barcode" => ("Barcode value", ""),
            _ => ("", ""),
        }
    }

    pub fn drop_prompt(&self) -> &'static str {
        match (self.id, self.input) {
            ("pdf-merge", _) => "Drop 2–64 PDFs here",
            ("pdf-images", _) => "Drop 1–64 images here",
            ("image-stitch", _) => "Drop 2–16 images here",
            ("image-watermark", _) => {
                "Drop two images here to assign the base and watermark in filename order"
            }
            ("subtitle-burn", _) => "Drop one video and one SRT or WebVTT, together or separately",
            (_, FileKind::Pdf) => "Drop a PDF here",
            (_, FileKind::Video) => "Drop a video here",
            (_, FileKind::Audio) => "Drop an audio file here",
            (_, FileKind::Image) => "Drop an image here",
            (_, FileKind::Subtitle) => "Drop an SRT or WebVTT file here",
            (_, FileKind::Font) => "Drop a TTF, OTF, TTC or OTC font here",
            (_, FileKind::Any) => "Drop 1–64 files here",
            (_, FileKind::Generated) => "",
        }
    }

    fn selectable_extensions(&self) -> Option<&'static [&'static str]> {
        match self.id {
            "image-convert" => Some(&["png", "jpg", "webp", "bmp", "gif", "tiff"]),
            "audio-convert" => Some(&["wav", "mp3", "flac"]),
            "subtitle-convert" => Some(&["srt", "vtt"]),
            _ => None,
        }
    }

    fn engine(&self) -> Result<Option<PathBuf>, String> {
        match self.id {
            "pdf-crop" | "pdf-number" | "pdf-images" | "pdf-booklet" | "pdf-nup"
            | "subtitle-convert" | "font-info" => Ok(None),
            "pdf-render" | "pdf-render-zip" | "pdf-preflight" | "pdf-text" => {
                engine("poppler", "Library/bin", "pdftoppm").map(Some)
            }
            _ if matches!(
                self.input,
                FileKind::Image | FileKind::Any | FileKind::Generated
            ) =>
            {
                Ok(None)
            }
            _ if self.input == FileKind::Pdf => engine("qpdf", "bin", "qpdf").map(Some),
            _ => engine("ffmpeg", "bin", "ffmpeg").map(Some),
        }
    }
}

fn subtitle_inputs(paths: &[PathBuf]) -> Result<(Option<&Path>, Option<&Path>), &'static str> {
    let (mut video, mut subtitles) = (None, None);
    if paths.is_empty() || paths.len() > 2 {
        return Err("Choose one video and one SRT or WebVTT file.");
    }
    for path in paths {
        match FileKind::of(path) {
            Some(FileKind::Video) if video.is_none() => video = Some(path.as_path()),
            Some(FileKind::Subtitle) if subtitles.is_none() => subtitles = Some(path.as_path()),
            _ => return Err("Choose one video and one SRT or WebVTT file."),
        }
    }
    Ok((video, subtitles))
}

fn pages(s: &str) -> Result<&str, String> {
    let endpoint = |n: &str| {
        n == "z"
            || n.parse::<u32>()
                .is_ok_and(|v| v > 0 && n.bytes().all(|c| c.is_ascii_digit()))
    };
    if s.is_empty()
        || s.len() > 1024
        || !s.split(',').all(|range| {
            range
                .split_once('-')
                .map_or_else(|| endpoint(range), |(a, b)| endpoint(a) && endpoint(b))
        })
    {
        return Err("Enter page numbers or ranges such as 3,1-2 or 1-z.".into());
    }
    Ok(s)
}
fn seconds(s: &str, max: f64, min: f64) -> Result<String, String> {
    numeric_option(s, min, max, "Time (seconds)")
}

fn numeric_option(s: &str, min: f64, max: f64, label: &str) -> Result<String, String> {
    let n = s
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("{label} must be a number."))?;
    if !(min..=max).contains(&n) {
        return Err(format!("{label} must be between {min} and {max}."));
    }
    Ok(n.to_string())
}
pub(crate) fn engine(name: &str, location: &str, executable: &str) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let file = exe
        .parent()
        .unwrap()
        .join("components")
        .join(name)
        .join(location)
        .join(format!("{executable}{}", std::env::consts::EXE_SUFFIX));
    if !file.is_file() {
        return Err(format!(
            "Missing {name}. Install the optional components using scripts/install-components.ps1."
        ));
    }
    Ok(file)
}
pub fn choose(ui: &Workbench, state: &Rc<RefCell<State>>) {
    if ui.get_busy() {
        return;
    }
    let Some(tool) = ExportTool::from_id(&ui.get_page()) else {
        return;
    };
    let id = tool.id;
    let selected = tool
        .selectable_extensions()
        .and_then(|choices| choices.get(ui.get_mode() as usize).copied());
    let ext = selected.unwrap_or(tool.extension);
    let inputs = state.borrow().export_inputs(id).to_vec();
    let input = ui.get_source().to_string();
    let (source, secondary) = match id {
        "pdf-booklet" => (ui.get_mode().to_string(), input),
        "pdf-nup" => (
            ui.get_mode().to_string(),
            format!("{input}|{}", ui.get_secondary()),
        ),
        "pdf-text" => (input, ui.get_mode().to_string()),
        "image-stitch" | "image-social" | "image-mask" | "image-dither" | "image-cvd" => {
            (ui.get_mode().to_string(), String::new())
        }
        "image-carousel" | "image-watermark" | "image-noise" => (
            format!("{}|{input}", ui.get_mode()),
            ui.get_secondary().to_string(),
        ),
        "barcode" => (input, ui.get_mode().to_string()),
        "subtitle-convert" => (format!("{input}|{}", ui.get_secondary()), ext.to_owned()),
        _ => (
            selected.map(str::to_owned).unwrap_or(input),
            ui.get_secondary().to_string(),
        ),
    };
    let validation = tool
        .validate_inputs(&inputs)
        .map_err(str::to_owned)
        .and_then(|_| match id {
            "video-gif" => seconds(&source, 86400., 0.)
                .and_then(|_| seconds(&secondary, 30., 1.))
                .map(|_| ()),
            "pdf-rotate" | "pdf-pages" => pages(&source).map(|_| ()),
            "pdf-crop" => pages(&source)
                .and_then(|_| crate::pdf::margins(&secondary))
                .map(|_| ()),
            "pdf-number" => pages(&source)
                .and_then(|_| positive_integer(&secondary, 999999, "Starting number"))
                .map(|_| ()),
            "pdf-render" => render_options(&source, &secondary).map(|_| ()),
            "pdf-render-zip" => pages(&source)
                .and_then(|_| crate::pdf_poppler::dimension(&secondary))
                .map(|_| ()),
            "video-trim" | "audio-trim" => seconds(&source, 86400., 0.)
                .and_then(|_| seconds(&secondary, 3600., 0.1))
                .map(|_| ()),
            "video-frame" => seconds(&source, 86400., 0.).map(|_| ()),
            "video-contact" => positive_integer(&source, 60, "Frame interval").map(|_| ()),
            "audio-normalise" => numeric_option(&source, -36., -8., "Loudness (LUFS)").map(|_| ()),
            "image-resize" => positive_integer(&source, 8192, "Maximum width")
                .and_then(|_| positive_integer(&secondary, 8192, "Maximum height"))
                .map(|_| ()),
            "image-crop" => crate::images::crop_rectangle(&source).map(|_| ()),
            "image-compress" => positive_integer(&source, 100, "JPEG quality").map(|_| ()),
            "pdf-booklet" => crate::pdf_booklet::margin(&secondary).map(|_| ()),
            "pdf-nup" => grid_settings(&secondary).map(|_| ()),
            "pdf-text" => pages(&source).map(|_| ()),
            "subtitle-convert" => subtitle_timing(&source).map(|_| ()),
            "subtitle-burn" => subtitle_offset(&source).map(|_| ()),
            "audio-fade" => seconds(&source, 300., 0.)
                .and_then(|_| seconds(&secondary, 300., 0.))
                .map(|_| ()),
            "image-tiles" => crate::image_exports::grid(&source, &secondary).map(|_| ()),
            "image-carousel" => crate::image_exports::carousel_options(&source).map(|_| ()),
            "qr" => positive_integer(&secondary, 32, "Pixels per module")
                .and_then(|n| {
                    if n < 4 {
                        Err("Choose at least four pixels per module.".into())
                    } else {
                        Ok(n)
                    }
                })
                .and_then(|_| crate::image_exports::qr_payload(&source))
                .map(|_| ()),
            "placeholder" => crate::image_exports::placeholder_size(&source)
                .and_then(|_| crate::tools::rgb(&secondary))
                .map(|_| ()),
            "barcode" => crate::image_exports::barcode(&source, &secondary).map(|_| ()),
            _ => crate::image_effects::Effect::parse(id, &source, &secondary).map(|_| ()),
        });
    let binary = match validation.and_then(|_| tool.engine()) {
        Ok(b) => b,
        Err(e) => {
            ui.set_notice(e.into());
            return;
        }
    };
    let source_file = if id == "subtitle-burn" {
        subtitle_inputs(&inputs).ok().and_then(|(video, _)| video)
    } else {
        inputs.first().map(PathBuf::as_path)
    };
    let filename = match source_file.and_then(Path::file_stem) {
        Some(stem) => format!("{}-{id}.{ext}", stem.to_string_lossy()),
        None => format!("{id}.{ext}"),
    };
    let Some(output) = rfd::FileDialog::new()
        .set_title("Save to a new file")
        .add_filter(ext, &[ext])
        .set_file_name(filename)
        .save_file()
    else {
        return;
    };
    if output.exists() {
        ui.set_notice("Choose a new output filename.".into());
        return;
    }
    let token = Arc::new(AtomicBool::new(false));
    state.borrow_mut().cancel = Some(token.clone());
    ui.set_export_running(true);
    ui.set_tasks_open(true);
    ui.set_busy(true);
    ui.set_progress(0);
    ui.set_notice("".into());
    ui.set_task_state(format!("Exporting {}…", ui.get_tool_name()).into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let progress = |percent| {
            let _ = weak.upgrade_in_event_loop(move |ui| ui.set_progress(percent));
        };
        let result = convert_with_progress(
            binary.as_deref(),
            id,
            &inputs,
            &output,
            (&source, &secondary),
            &token,
            progress,
        );
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let ok = result.is_ok();
            let msg = result
                .err()
                .unwrap_or_else(|| format!("Saved {}", output.display()));
            ui.set_busy(false);
            ui.set_export_running(false);
            ui.set_progress(if ok { 100 } else { 0 });
            ui.set_task_state(msg.into());
            ui.invoke_action("finished".into(), "".into());
        });
    });
}
fn render_options(page: &str, dimension: &str) -> Result<(String, String), String> {
    let page = positive_integer(page, 100000, "Page number")?;
    Ok((page.to_string(), crate::pdf_poppler::dimension(dimension)?))
}

fn subtitle_offset(value: &str) -> Result<i64, String> {
    let delay = value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|n| (-3600.0..=3600.0).contains(n))
        .ok_or("Enter a subtitle offset between −3600 and 3600 seconds.")?;
    Ok((delay * 1000.0).round() as i64)
}

fn subtitle_timing(value: &str) -> Result<crate::subtitles::Timing, String> {
    let (offset, multiplier) = value.split_once('|').unwrap_or((value, "1"));
    crate::subtitles::Timing::new(subtitle_offset(offset)?, multiplier)
}

fn grid_settings(value: &str) -> Result<(crate::pdf_booklet::Layout, &str), String> {
    let (grid, margin) = value
        .split_once('|')
        .ok_or("Enter a grid and sheet margin.")?;
    let layout = crate::pdf_booklet::Layout::grid(grid)?;
    crate::pdf_booklet::margin(margin)?;
    Ok((layout, margin))
}

#[cfg(test)]
fn convert(
    binary: Option<&Path>,
    id: &str,
    inputs: &[PathBuf],
    out: &Path,
    a: &str,
    b: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    convert_with_progress(binary, id, inputs, out, (a, b), cancel, |_| {})
}

fn convert_with_progress(
    binary: Option<&Path>,
    id: &str,
    inputs: &[PathBuf],
    out: &Path,
    (a, b): (&str, &str),
    cancel: &AtomicBool,
    progress: impl FnMut(i32),
) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let generated = matches!(id, "qr" | "placeholder" | "barcode");
    if (inputs.is_empty() && !generated) || inputs.len() > MAX_INPUTS {
        return Err("Choose between one and 64 files.".into());
    }
    for input in inputs {
        let m = input.metadata().map_err(io)?;
        if !m.is_file() || m.len() > 2_147_483_648 {
            return Err("Choose regular files up to 2 GiB each.".into());
        }
    }
    if out.exists() {
        return Err("Choose a new output filename.".into());
    }
    let dir = out.parent().ok_or("Invalid output directory.")?;
    let tmp = tempfile::NamedTempFile::new_in(dir)
        .map_err(io)?
        .into_temp_path();
    if generated {
        if cancel.load(Ordering::Relaxed) {
            return Err("Export cancelled.".into());
        }
        crate::image_exports::generate(id, &tmp, a, b)?;
    } else {
        let first = &inputs[0];
        match id {
            "pdf-crop" | "pdf-number" => crate::pdf::edit(id, first, &tmp, a, b, cancel)?,
            "pdf-images" => crate::pdf::from_images(inputs, &tmp, cancel)?,
            "pdf-booklet" | "pdf-nup" => {
                let sheet = if id == "pdf-booklet" {
                    (crate::pdf_booklet::Layout::Booklet, b)
                } else {
                    grid_settings(b)?
                };
                crate::pdf_booklet::export(first, &tmp, a, sheet, cancel, progress)?;
            }
            "subtitle-convert" => {
                crate::subtitles::export(first, &tmp, b, subtitle_timing(a)?, cancel)?
            }
            "font-info" => crate::font_info::export(first, &tmp, cancel, progress)?,
            "zip-create" => crate::archive::create(inputs, &tmp, cancel, progress)?,
            "image-tiles" => crate::image_exports::tiles(first, &tmp, a, b, cancel, progress)?,
            "image-carousel" => crate::image_exports::carousel(first, &tmp, a, cancel, progress)?,
            "image-stitch" => crate::image_exports::stitch(inputs, &tmp, a, cancel, progress)?,
            "image-favicon" => crate::image_exports::favicon(first, &tmp, cancel)?,
            "image-base64" => crate::image_exports::data_url(first, &tmp, cancel)?,
            id if id.starts_with("image-") => {
                if let Some(effect) = crate::image_effects::Effect::parse(id, a, b)? {
                    effect.export(inputs, &tmp, cancel, progress)?;
                } else {
                    crate::images::export(id, first, &tmp, a, b, cancel)?;
                }
            }
            "pdf-render-zip" => crate::pdf_poppler::archive(
                binary.ok_or("Missing Poppler renderer.")?,
                first,
                &tmp,
                a,
                b,
                cancel,
                progress,
            )?,
            "pdf-preflight" => crate::pdf_poppler::preflight(
                binary.ok_or("Missing Poppler renderer.")?,
                first,
                &tmp,
                cancel,
            )?,
            "pdf-text" => crate::pdf_poppler::extract_text(
                binary.ok_or("Missing Poppler renderer.")?,
                first,
                &tmp,
                pages(a)?,
                b,
                cancel,
                progress,
            )?,
            "audio-info" | "video-info" => media_report(
                binary.ok_or("Missing FFmpeg component.")?,
                first,
                &tmp,
                id == "audio-info",
                cancel,
            )?,
            _ => run_external(
                binary.ok_or("Missing export engine.")?,
                id,
                inputs,
                &tmp,
                a,
                b,
                cancel,
            )?,
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Export cancelled.".into());
    }
    if tmp.metadata().map_err(io)?.len() == 0 {
        return Err("The selection produced no output.".into());
    }
    tmp.persist_noclobber(out).map_err(|e| e.to_string())?;
    Ok(())
}

fn run_external(
    binary: &Path,
    id: &str,
    inputs: &[PathBuf],
    tmp: &Path,
    a: &str,
    b: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(600);
    let mut staged_subtitles = None;
    let subtitle_offset_ms = if id == "subtitle-burn" {
        subtitle_offset(a)?
    } else {
        0
    };
    let first = if id == "subtitle-burn" {
        let (Some(video), Some(captions)) = subtitle_inputs(inputs)? else {
            return Err("Choose one video and one SRT or WebVTT file.".into());
        };
        let directory = tempfile::tempdir_in(tmp.parent().ok_or("Invalid output directory.")?)
            .map_err(|err| err.to_string())?;
        crate::subtitles::export(
            captions,
            &directory.path().join("captions.srt"),
            "srt",
            crate::subtitles::Timing::shift(subtitle_offset_ms),
            cancel,
        )?;
        staged_subtitles = Some(directory);
        video
    } else {
        &inputs[0]
    };
    if id == "pdf-render" {
        let (page, dimension) = render_options(a, b)?;
        return crate::pdf_poppler::render(binary, first, tmp, &page, &dimension, cancel, deadline);
    }
    let mut cmd = Command::new(binary);
    if id.starts_with("pdf-") {
        match id {
            "pdf-merge" => {
                cmd.args(["--empty", "--pages"]);
                for input in inputs {
                    cmd.arg(input);
                }
                cmd.arg("--");
            }
            "pdf-pages" => {
                cmd.arg(first).args(["--pages", ".", pages(a)?, "--"]);
            }
            "pdf-rotate" => {
                cmd.arg(format!("--rotate=+90:{}", pages(a)?)).arg(first);
            }
            "pdf-compress" => {
                cmd.args([
                    "--recompress-flate",
                    "--compression-level=9",
                    "--object-streams=generate",
                ])
                .arg(first);
            }
            _ => return Err("Unknown PDF operation.".into()),
        }
    } else {
        cmd.args([
            "-nostdin",
            "-hide_banner",
            "-abort_on",
            "empty_output",
            "-loglevel",
            "error",
            "-y",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            MEDIA_FORMATS,
            "-threads",
            "2",
        ]);
        if matches!(
            id,
            "video-gif" | "video-trim" | "video-frame" | "audio-trim"
        ) {
            cmd.args(["-ss", &seconds(a, 86400., 0.)?]);
        }
        let interval = if id == "video-contact" {
            let seconds = positive_integer(a, 60, "Frame interval")?;
            cmd.args(["-t", &(seconds * 9 + 1).to_string()]);
            seconds
        } else {
            0
        };
        if id == "audio-waveform" {
            cmd.args(["-t", "300"]);
        }
        if let Some(directory) = &staged_subtitles {
            cmd.current_dir(directory.path());
        }
        cmd.arg("-i")
            .arg(std::path::absolute(first).map_err(|err| err.to_string())?);
        match id {
            "video-gif" => {
                cmd.args(["-t",&seconds(b,30.,1.)?,"-map","0:v:0","-an","-vf","fps=12,scale=w='min(480,iw)':h='min(480,ih)':force_original_aspect_ratio=decrease","-loop","0","-f","gif"]);
            }
            "video-mute" => {
                cmd.args(["-map", "0:v:0", "-c:v", "copy", "-an", "-f", "matroska"]);
            }
            "video-trim" => {
                cmd.args(["-t", &seconds(b, 3600., 0.1)?]);
                mp4_output(&mut cmd, "pad=ceil(iw/2)*2:ceil(ih/2)*2");
            }
            "subtitle-burn" => {
                // The graph receives an app-owned literal filename, never a user path.
                cmd.args(["-map_metadata", "-1"]);
                mp4_output(
                    &mut cmd,
                    "subtitles=filename=captions.srt,pad=ceil(iw/2)*2:ceil(ih/2)*2",
                );
            }
            "video-frame" => {
                cmd.args([
                    "-map",
                    "0:V:0",
                    "-frames:v",
                    "1",
                    "-c:v",
                    "png",
                    "-f",
                    "image2pipe",
                ]);
            }
            "video-contact" => {
                let tiles = format!(
                    "select='isnan(prev_selected_t)+gte(t-prev_selected_t,{interval})',scale=240:134:force_original_aspect_ratio=decrease,pad=240:134:(ow-iw)/2:(oh-ih)/2,tile=3x3"
                );
                cmd.args([
                    "-map",
                    "0:V:0",
                    "-vf",
                    &tiles,
                    "-frames:v",
                    "1",
                    "-an",
                    "-c:v",
                    "png",
                    "-f",
                    "image2pipe",
                ]);
            }
            "audio-trim" => {
                cmd.args(["-t", &seconds(b, 3600., 0.1)?]);
                audio_output(&mut cmd, "wav")?;
            }
            "audio-normalise" => {
                let loudness = numeric_option(a, -36., -8., "Loudness (LUFS)")?;
                cmd.args([
                    "-af",
                    &format!("loudnorm=I={loudness}:LRA=11:TP=-1.5"),
                    "-ar",
                    "48000",
                ]);
                audio_output(&mut cmd, "wav")?;
            }
            "audio-fade" => {
                let fade_in = seconds(a, 300., 0.)?.parse::<f64>().unwrap();
                let fade_out = seconds(b, 300., 0.)?.parse::<f64>().unwrap();
                let duration = audio_duration(binary, first, tmp, cancel, deadline)?;
                if fade_in + fade_out > duration {
                    return Err(format!(
                        "The fades exceed the {duration:.2} second audio track."
                    ));
                }
                let mut filters = Vec::new();
                if fade_in > 0.0 {
                    filters.push(format!("afade=t=in:st=0:d={fade_in:.6}"));
                }
                if fade_out > 0.0 {
                    filters.push(format!(
                        "afade=t=out:st={:.6}:d={fade_out:.6}",
                        duration - fade_out
                    ));
                }
                if !filters.is_empty() {
                    cmd.args(["-af", &filters.join(",")]);
                }
                audio_output(&mut cmd, "wav")?;
            }
            "audio-waveform" => {
                cmd.args([
                    "-filter_complex",
                    "[0:a:0]aresample=12000,aformat=channel_layouts=mono,showwavespic=s=960x240:colors=0x4D7F6D[wave]",
                    "-map", "[wave]", "-frames:v", "1", "-c:v", "png", "-f", "image2pipe",
                ]);
            }
            "audio-convert" => audio_output(&mut cmd, a)?,
            "audio-export" => {
                cmd.args([
                    "-map",
                    "0:a:0",
                    "-vn",
                    "-c:a",
                    "libmp3lame",
                    "-q:a",
                    "3",
                    "-f",
                    "mp3",
                ]);
            }
            _ => return Err("Unknown media operation.".into()),
        }
    }
    cmd.arg(std::path::absolute(tmp).map_err(|err| err.to_string())?)
        .stdout(Stdio::null());
    if staged_subtitles.is_some() {
        return run_process_bounded(&mut cmd, tmp, 2 * 1024 * 1024 * 1024, cancel, deadline);
    }
    run_process(&mut cmd, tmp, id.starts_with("pdf-"), cancel, deadline)
}

fn mp4_output(cmd: &mut Command, filter: &str) {
    cmd.args([
        "-map",
        "0:V:0",
        "-map",
        "0:a:0?",
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-threads:v",
        "2",
        "-vf",
        filter,
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-movflags",
        "+faststart",
        "-f",
        "mp4",
    ]);
}

fn audio_output(cmd: &mut Command, format: &str) -> Result<(), String> {
    cmd.args(["-map", "0:a:0", "-vn", "-map_metadata", "-1"]);
    match format {
        "wav" => cmd.args(["-c:a", "pcm_s16le", "-f", "wav"]),
        "mp3" => cmd.args(["-c:a", "libmp3lame", "-q:a", "3", "-f", "mp3"]),
        "flac" => cmd.args(["-c:a", "flac", "-f", "flac"]),
        _ => return Err("Choose WAV, MP3 or FLAC.".into()),
    };
    Ok(())
}

fn audio_duration(
    ffmpeg: &Path,
    input: &Path,
    tmp: &Path,
    cancel: &AtomicBool,
    deadline: Instant,
) -> Result<f64, String> {
    let parent = tmp.parent().ok_or("Invalid export directory.")?;
    let mut capture = tempfile::tempfile_in(parent).map_err(|err| err.to_string())?;
    let mut command = probe_command(
        ffmpeg,
        input,
        Some("a:0"),
        "stream=duration:format=duration",
    );
    command.stdout(capture.try_clone().map_err(|err| err.to_string())?);
    run_process(&mut command, tmp, false, cancel, deadline)?;
    capture.rewind().map_err(|err| err.to_string())?;
    let mut data = Vec::new();
    capture
        .take(4096)
        .read_to_end(&mut data)
        .map_err(|err| err.to_string())?;
    let info: serde_json::Value =
        serde_json::from_slice(&data).map_err(|_| "Could not read the audio duration.")?;
    let stream = info["streams"]
        .get(0)
        .ok_or("The file has no audio track.")?;
    let duration = [&stream["duration"], &info["format"]["duration"]]
        .into_iter()
        .filter_map(|value| value.as_str().and_then(|v| v.parse::<f64>().ok()))
        .find(|&duration| duration.is_finite() && duration > 0.0)
        .ok_or("Could not read the audio duration.")?;
    Ok(duration)
}

pub(crate) fn probe_command(
    ffmpeg: &Path,
    input: &Path,
    streams: Option<&str>,
    entries: &str,
) -> Command {
    let mut command =
        Command::new(ffmpeg.with_file_name(format!("ffprobe{}", std::env::consts::EXE_SUFFIX)));
    command.args([
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        MEDIA_FORMATS,
    ]);
    if let Some(streams) = streams {
        command.args(["-select_streams", streams]);
    }
    command
        .args(["-show_entries", entries, "-of", "json", "-i"])
        .arg(input);
    command
}

fn media_report(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    audio_only: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    const ENTRIES: &str = concat!(
        "format=format_name,format_long_name,duration,size,bit_rate:",
        "stream=index,codec_type,codec_name,profile,width,height,pix_fmt,",
        "avg_frame_rate,sample_rate,channels,channel_layout,bit_rate,duration:",
        "stream_disposition=attached_pic"
    );
    let mut command = probe_command(ffmpeg, input, audio_only.then_some("a"), ENTRIES);
    command.stdout(std::fs::File::create(output).map_err(|err| err.to_string())?);
    run_process_bounded(
        &mut command,
        output,
        MAX_MEDIA_REPORT_BYTES,
        cancel,
        Instant::now() + Duration::from_secs(45),
    )?;
    let data = std::fs::read(output).map_err(|err| err.to_string())?;
    let info: serde_json::Value =
        serde_json::from_slice(&data).map_err(|_| "Could not read the media report.")?;
    let expected = if audio_only { "audio" } else { "video" };
    let has_track = info["streams"].as_array().is_some_and(|streams| {
        streams.iter().any(|stream| {
            stream["codec_type"] == expected
                && stream["disposition"]["attached_pic"].as_u64() != Some(1)
        })
    });
    if !has_track {
        return Err(format!("The file has no {expected} track."));
    }
    Ok(())
}

pub fn run_process(
    cmd: &mut Command,
    tmp: &Path,
    accept_qpdf_warning: bool,
    cancel: &AtomicBool,
    deadline: Instant,
) -> Result<(), String> {
    run_process_inner(cmd, tmp, accept_qpdf_warning, cancel, deadline, None)
}

pub fn run_process_bounded(
    cmd: &mut Command,
    output: &Path,
    limit: u64,
    cancel: &AtomicBool,
    deadline: Instant,
) -> Result<(), String> {
    run_process_inner(cmd, output, false, cancel, deadline, Some(limit))
}

fn run_process_inner(
    cmd: &mut Command,
    tmp: &Path,
    accept_qpdf_warning: bool,
    cancel: &AtomicBool,
    deadline: Instant,
    limit: Option<u64>,
) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let mut log =
        tempfile::tempfile_in(tmp.parent().ok_or("Invalid output directory.")?).map_err(io)?;
    cmd.stdin(Stdio::null())
        .stderr(log.try_clone().map_err(io)?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Export cancelled.".into());
    }
    let mut child = cmd.spawn().map_err(io)?;
    loop {
        if cancel.load(Ordering::Relaxed) || Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Export cancelled or time limit reached.".into());
        }
        let status = child.try_wait().map_err(io)?;
        if let Some(limit) = limit
            && tmp.metadata().is_ok_and(|meta| meta.len() > limit)
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "Export output exceeded the {} KiB limit.",
                limit / 1024
            ));
        }
        if let Some(status) = status {
            if !(status.success() || accept_qpdf_warning && status.code() == Some(3)) {
                log.seek(SeekFrom::Start(0)).map_err(io)?;
                let mut message = Vec::new();
                log.take(512).read_to_end(&mut message).map_err(io)?;
                return Err(format!(
                    "Export failed. {}",
                    String::from_utf8_lossy(&message).trim()
                ));
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(80))
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageDecoder, ImageEncoder, ImageFormat};
    #[test]
    #[cfg(windows)]
    #[ignore = "requires system Windows fonts"]
    fn exports_opentype_font_and_collection_reports() {
        let directory = tempfile::tempdir().unwrap();
        let fonts = PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts");
        let cancel = AtomicBool::new(false);
        let export = |name, destination| {
            let path = directory.path().join(destination);
            convert(
                None,
                "font-info",
                &[fonts.join(name)],
                &path,
                "",
                "",
                &cancel,
            )
            .unwrap();
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(path).unwrap()).unwrap()
        };
        let segoe = export("segoeui.ttf", "single.json");
        assert_eq!(segoe["collection"], false);
        assert_eq!(segoe["faces"][0]["names"]["family"], "Segoe UI");
        assert!(segoe["faces"][0]["glyph_count"].as_u64().unwrap() > 1000);
        assert!(
            segoe["faces"][0]["metrics"]["units_per_em"]
                .as_u64()
                .unwrap()
                > 0
        );
        let collection = export("cambria.ttc", "collection.json");
        assert_eq!(collection["collection"], true);
        assert!(collection["faces"].as_array().unwrap().len() >= 2);
        assert!(collection["faces"][1]["names"]["family"].is_string());
        let bad = directory.path().join("invalid.ttf");
        std::fs::write(&bad, b"not a font").unwrap();
        let rejected = directory.path().join("invalid.json");
        assert!(convert(None, "font-info", &[bad], &rejected, "", "", &cancel).is_err());
        assert!(!rejected.exists());
    }

    #[test]
    fn validates_ranges_and_times() {
        assert!(pages("3,1-2,z").is_ok());
        for s in ["", "0", "1--2", "--empty", "1,"] {
            assert!(pages(s).is_err())
        }
        assert!(seconds("NaN", 30., 1.).is_err());
        assert!(seconds("0", 30., 1.).is_err());
    }

    #[test]
    fn fileless_and_tiled_image_exports_and_subtitles() {
        let sandbox = tempfile::tempdir().unwrap();
        let file = |name: &str| sandbox.path().join(name);
        let cancel = AtomicBool::new(false);
        let qr = file("qr.png");
        convert(None, "qr", &[], &qr, "RockyKit", "10", &cancel).unwrap();
        let qr = image::open(qr).unwrap().into_luma8();
        assert_eq!(qr.dimensions(), (290, 290));
        assert_eq!(
            (qr.get_pixel(39, 39).0, qr.get_pixel(40, 40).0),
            ([255], [0])
        );

        let placeholder = file("placeholder.png");
        convert(
            None,
            "placeholder",
            &[],
            &placeholder,
            "7 × 5",
            "#A0B0C0",
            &cancel,
        )
        .unwrap();
        let png = image::open(&placeholder).unwrap().into_rgb8();
        assert_eq!(png.dimensions(), (7, 5));
        assert_eq!(png.get_pixel(6, 4).0, [160, 176, 192]);
        let tiles = file("tiles.zip");
        convert(
            None,
            "image-tiles",
            &[placeholder],
            &tiles,
            "3",
            "2",
            &cancel,
        )
        .unwrap();
        let mut tiles = zip::ZipArchive::new(std::fs::File::open(tiles).unwrap()).unwrap();
        assert_eq!(tiles.len(), 6);
        let mut total = 0;
        for index in 0..tiles.len() {
            let mut entry = tiles.by_index(index).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let tile =
                image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap();
            total += tile.width() * tile.height();
        }
        assert_eq!(total, 35);

        let source = file("source.srt");
        std::fs::write(&source, "1\n00:00:00,500 --> 00:00:01,500\nTest\n").unwrap();
        let target = file("out.vtt");
        convert(
            None,
            "subtitle-convert",
            &[source],
            &target,
            "-0.75",
            "vtt",
            &cancel,
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(target).unwrap(),
            "WEBVTT\n\n00:00:00.000 --> 00:00:00.750\nTest\n\n"
        );
    }

    #[test]
    fn image_composition_and_generators_export_real_files() {
        use base64::{Engine, engine::general_purpose::STANDARD};

        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| folder.path().join(name);
        let first = file("01.png");
        let second = file("02.png");
        let mut pixels = image::RgbaImage::new(12, 10);
        let translucent = image::Rgba([210, 80, 25, 127]);
        pixels.put_pixel(3, 4, translucent);
        pixels.put_pixel(5, 5, translucent);
        pixels.save(&first).unwrap();
        image::RgbImage::from_pixel(3, 4, image::Rgb([40, 100, 220]))
            .save(&second)
            .unwrap();

        let token = AtomicBool::new(false);
        let export = |id, inputs: &[PathBuf], output, a, b| {
            convert(None, id, inputs, &file(output), a, b, &token).unwrap();
        };
        let one = std::slice::from_ref(&first);
        export("image-clip", one, "clip.png", "", "");
        let clip = image::open(file("clip.png")).unwrap().into_rgba8();
        assert_eq!(clip.dimensions(), (3, 2));
        assert_eq!(*clip.get_pixel(0, 0), translucent);
        export("image-social", one, "social.png", "1", "");
        assert_eq!(
            image::image_dimensions(file("social.png")).unwrap(),
            (8, 10)
        );

        export(
            "image-stitch",
            &[first.clone(), second],
            "stitch.png",
            "0",
            "",
        );
        let stitch = image::open(file("stitch.png")).unwrap().into_rgba8();
        assert_eq!(stitch.dimensions(), (15, 10));
        assert_eq!(stitch.get_pixel(12, 0)[3], 0);
        assert_eq!(stitch.get_pixel(12, 3).0, [40, 100, 220, 255]);

        export("image-favicon", one, "favicon.ico", "", "");
        let icon = ico::IconDir::read(std::fs::File::open(file("favicon.ico")).unwrap()).unwrap();
        let sizes: Vec<_> = icon
            .entries()
            .iter()
            .map(|frame| (frame.width(), frame.height()))
            .collect();
        assert_eq!(
            sizes,
            [
                (16, 16),
                (32, 32),
                (48, 48),
                (64, 64),
                (128, 128),
                (256, 256)
            ]
        );
        assert_eq!(icon.entries()[5].decode().unwrap().rgba_data()[3], 0);

        export("image-base64", one, "data.txt", "", "");
        let data = std::fs::read_to_string(file("data.txt")).unwrap();
        let body = data.strip_prefix("data:image/png;base64,").unwrap();
        assert_eq!(
            STANDARD.decode(body).unwrap(),
            std::fs::read(first).unwrap()
        );

        export("barcode", &[], "barcode.png", "590123412345", "0");
        let barcode = image::open(file("barcode.png")).unwrap().into_luma8();
        assert_eq!(barcode.dimensions(), ((95 + 24) * 3, 144));
        assert_eq!(barcode.get_pixel(35, 40)[0], 255);
        assert_eq!(barcode.get_pixel(36, 40)[0], 0);
        assert!(crate::image_exports::barcode("5901234123450", "0").is_err());
        assert!(crate::image_exports::barcode("AB-12", "1").is_ok());
        assert!(crate::image_exports::barcode("AB@ab12", "2").is_ok());
    }

    #[test]
    fn effects_and_palette_exports_preserve_geometry_and_alpha() {
        let workspace = tempfile::tempdir().unwrap();
        let file = |name: &str| workspace.path().join(name);
        let cancel = AtomicBool::new(false);
        let source = file("source.png");
        let pixel = image::Rgba([110, 110, 110, 180]);
        image::RgbaImage::from_pixel(12, 8, pixel)
            .save(&source)
            .unwrap();
        let inputs = std::slice::from_ref(&source);
        let export = |id, output, a, b| {
            convert(None, id, inputs, &file(output), a, b, &cancel).unwrap();
        };
        let bitmap = |name| image::open(file(name)).unwrap().into_rgba8();

        export("image-matte", "matte.png", "16x16", "transparent");
        let matte = bitmap("matte.png");
        assert_eq!(matte.dimensions(), (16, 16));
        assert_eq!(matte.get_pixel(0, 0)[3], 0);
        assert_eq!(*matte.get_pixel(8, 8), pixel);

        export("image-mask", "circle.png", "0", "");
        let circle = bitmap("circle.png");
        assert_eq!(circle.dimensions(), (8, 8));
        assert_eq!(circle.get_pixel(0, 0)[3], 0);
        assert_eq!(*circle.get_pixel(4, 4), pixel);
        assert!(circle.pixels().any(|p| (1..180).contains(&p[3])));

        export("image-dither", "dither.png", "0", "");
        let dither = bitmap("dither.png");
        assert!(dither.pixels().any(|p| p[0] == 255));
        assert!(dither.pixels().any(|p| p[0] == 0));
        assert!(
            dither
                .pixels()
                .all(|p| p[3] == 180 && p[0] == p[1] && p[1] == p[2])
        );

        export("image-noise", "noise.png", "1|48", "42");
        export("image-noise", "noise-again.png", "1|48", "42");
        export("image-noise", "noise-other.png", "1|48", "43");
        assert_eq!(bitmap("noise.png"), bitmap("noise-again.png"));
        assert_ne!(bitmap("noise.png"), bitmap("noise-other.png"));
        assert!(bitmap("noise.png").pixels().all(|p| p[3] == 180));

        let artwork = file("palette.png");
        let red = image::Rgba([255, 0, 0, 255]);
        let blue = image::Rgba([0, 0, 255, 128]);
        let clear = image::Rgba([0, 255, 0, 0]);
        image::RgbaImage::from_fn(6, 6, |x, _| [red, blue, clear][(x / 2) as usize])
            .save(&artwork)
            .unwrap();
        let palette = file("palette.txt");
        convert(
            None,
            "image-palette",
            std::slice::from_ref(&artwork),
            &palette,
            "6",
            "",
            &cancel,
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(palette).unwrap(),
            "#FF0000\n#0000FF\n"
        );
        convert(
            None,
            "image-cvd",
            &[artwork],
            &file("simulated.png"),
            "0",
            "",
            &cancel,
        )
        .unwrap();
        let cvd = bitmap("simulated.png");
        assert_eq!(cvd.get_pixel(0, 0).0, [109, 95, 0, 255]);
        assert_eq!(cvd.get_pixel(3, 0)[3], 128);
    }

    #[test]
    fn carousel_and_watermark_exports_use_ordered_pixels() {
        let workspace = tempfile::tempdir().unwrap();
        let file = |name: &str| workspace.path().join(name);
        let cancel = AtomicBool::new(false);

        let panorama = file("panorama.png");
        let ramp = image::RgbImage::from_fn(26, 14, |x, y| image::Rgb([x as u8, 0, y as u8]));
        ramp.save(&panorama).unwrap();
        let zip = file("carousel.zip");
        convert(
            None,
            "image-carousel",
            &[panorama],
            &zip,
            "1|3",
            "",
            &cancel,
        )
        .unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
        assert_eq!(zip.len(), 3);
        for index in 0..3 {
            let mut bytes = Vec::new();
            zip.by_index(index)
                .unwrap()
                .read_to_end(&mut bytes)
                .unwrap();
            let tile = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
                .unwrap()
                .into_rgb8();
            assert_eq!(tile.dimensions(), (8, 10));
            let x = 1 + 8 * index as u32;
            assert_eq!(tile.get_pixel(0, 0), ramp.get_pixel(x, 2));
            assert_eq!(tile.get_pixel(7, 9), ramp.get_pixel(x + 7, 11));
        }

        let base = file("z-base.png");
        let mark = file("a-mark.png");
        let background = image::Rgba([40, 50, 60, 255]);
        image::RgbaImage::from_pixel(48, 32, background)
            .save(&base)
            .unwrap();
        image::RgbaImage::from_pixel(6, 4, image::Rgba([240, 60, 60, 128]))
            .save(&mark)
            .unwrap();
        let output = file("watermarked.png");
        convert(
            None,
            "image-watermark",
            &[base, mark],
            &output,
            "0|50",
            "50",
            &cancel,
        )
        .unwrap();
        let result = image::open(output).unwrap().into_rgba8();
        assert_eq!(result.dimensions(), (48, 32));
        assert_eq!(*result.get_pixel(0, 0), background);
        assert!((89..=91).contains(&result.get_pixel(47, 31)[0]));
        assert_eq!(result.get_pixel(47, 31)[3], 255);
    }

    #[test]
    fn image_exports_preserve_pixels_and_enforce_bounds() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| folder.path().join(name);
        let input = file("source.png");
        let mut pixels = image::RgbaImage::from_pixel(64, 32, image::Rgba([42, 80, 129, 255]));
        pixels.put_pixel(1, 2, image::Rgba([220, 90, 45, 255]));
        let mut encoder =
            image::codecs::png::PngEncoder::new(std::fs::File::create(&input).unwrap());
        let exif = b"II*\0\x08\0\0\0\0\0\0\0\0\0".to_vec();
        encoder.set_exif_metadata(exif.clone()).unwrap();
        encoder
            .write_image(&pixels, 64, 32, image::ExtendedColorType::Rgba8)
            .unwrap();
        let exif_at = |path: &Path| {
            image::ImageReader::open(path)
                .unwrap()
                .into_decoder()
                .unwrap()
                .exif_metadata()
                .unwrap()
        };
        assert_eq!(exif_at(&input), Some(exif));
        let token = AtomicBool::new(false);
        for (id, name, options, format, size) in [
            (
                "image-convert",
                "converted.webp",
                ("webp", ""),
                ImageFormat::WebP,
                (64, 32),
            ),
            (
                "image-convert",
                "converted.jpg",
                ("jpg", ""),
                ImageFormat::Jpeg,
                (64, 32),
            ),
            (
                "image-convert",
                "converted.png",
                ("png", ""),
                ImageFormat::Png,
                (64, 32),
            ),
            (
                "image-convert",
                "converted.bmp",
                ("bmp", ""),
                ImageFormat::Bmp,
                (64, 32),
            ),
            (
                "image-convert",
                "converted.gif",
                ("gif", ""),
                ImageFormat::Gif,
                (64, 32),
            ),
            (
                "image-convert",
                "converted.tiff",
                ("tiff", ""),
                ImageFormat::Tiff,
                (64, 32),
            ),
            (
                "image-crop",
                "cropped.png",
                ("1,2,4,5", ""),
                ImageFormat::Png,
                (4, 5),
            ),
            (
                "image-resize",
                "resized.png",
                ("32", "32"),
                ImageFormat::Png,
                (32, 16),
            ),
            (
                "image-compress",
                "compressed.jpg",
                ("50", ""),
                ImageFormat::Jpeg,
                (64, 32),
            ),
            (
                "image-strip",
                "stripped.png",
                ("", ""),
                ImageFormat::Png,
                (64, 32),
            ),
        ] {
            let output = file(name);
            convert(
                None,
                id,
                std::slice::from_ref(&input),
                &output,
                options.0,
                options.1,
                &token,
            )
            .unwrap();
            assert_eq!(
                image::guess_format(&std::fs::read(&output).unwrap()).unwrap(),
                format
            );
            assert_eq!(image::image_dimensions(output).unwrap(), size);
            let (decoded, decoded_format) = crate::images::decode(&file(name), &token).unwrap();
            assert_eq!(decoded_format, format);
            assert_eq!((decoded.width(), decoded.height()), size);
        }
        assert_eq!(exif_at(&file("stripped.png")), None);
        assert_eq!(
            image::open(file("stripped.png")).unwrap().into_rgba8(),
            pixels
        );
        assert_eq!(
            image::open(file("cropped.png"))
                .unwrap()
                .into_rgba8()
                .get_pixel(0, 0),
            pixels.get_pixel(1, 2)
        );
        let rejected = file("rejected.png");
        assert!(
            convert(
                None,
                "image-crop",
                &[input],
                &rejected,
                "60,30,10,10",
                "",
                &token
            )
            .is_err()
        );
        assert!(!rejected.exists());
    }
}
#[cfg(test)]
mod installed_components {
    use super::*;
    #[test]
    #[ignore = "requires installed qpdf and Poppler"]
    fn renders_a_five_leaf_booklet() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/components");
        let qpdf = root.join("qpdf/bin/qpdf.exe");
        let renderer = root.join("poppler/Library/bin/pdftoppm.exe");
        let sandbox = tempfile::tempdir().unwrap();
        let file = |name: &str| sandbox.path().join(name);
        let cancel = AtomicBool::new(false);
        let override_source = std::env::var_os("ROCKYKIT_BOOKLET_REVIEW_SOURCE").map(PathBuf::from);
        let source = if let Some(source) = &override_source {
            source.clone()
        } else {
            let manual = root.join("qpdf/share/doc/qpdf/qpdf-manual.pdf");
            let source = file("original.pdf");
            convert(
                Some(&qpdf),
                "pdf-pages",
                &[manual],
                &source,
                "1-5",
                "",
                &cancel,
            )
            .unwrap();
            source
        };
        let output = file("booklet.pdf");
        convert(None, "pdf-booklet", &[source], &output, "0", "18", &cancel).unwrap();
        let result = Command::new(&qpdf)
            .arg("--check")
            .arg(&output)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let document = lopdf::Document::load(&output).unwrap();
        let pages = document.get_pages();
        assert_eq!(pages.len(), 4);
        let first = document.get_dictionary(pages[&1]).unwrap();
        let page_bounds = first.get(b"MediaBox").unwrap().as_array().unwrap();
        assert!(page_bounds[2].as_float().unwrap() > page_bounds[3].as_float().unwrap());
        for page in 1..=4 {
            let destination = override_source
                .as_ref()
                .map(|path| {
                    path.parent()
                        .unwrap()
                        .join(format!("sheet-side-{page}.png"))
                })
                .unwrap_or_else(|| file(&format!("rendered-{page}.png")));
            convert(
                Some(&renderer),
                "pdf-render",
                std::slice::from_ref(&output),
                &destination,
                &page.to_string(),
                "700",
                &cancel,
            )
            .unwrap();
            assert_eq!(image::image_dimensions(&destination).unwrap(), (700, 495));
        }
    }
    #[test]
    #[ignore = "requires installed Windows optional components"]
    fn nup_and_text_exports() {
        use lopdf::{Dictionary, Document, Object, Stream, dictionary};

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/components");
        let qpdf = root.join("qpdf/bin/qpdf.exe");
        let renderer = root.join("poppler/Library/bin/pdftoppm.exe");
        let workspace = tempfile::tempdir().unwrap();
        let file = |name: &str| workspace.path().join(name);
        let cancel = AtomicBool::new(false);

        let mut doc = Document::with_version("1.4");
        let tree = doc.new_object_id();
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Bold"
        });
        let resources = dictionary! { "Font" => dictionary! { "F1" => font } };
        let colors = [
            "0.2 0.5 0.70",
            "0.75 0.25 0.20",
            "0.2 0.60 0.35",
            "0.5 0.30 0.65",
            "0.7 0.52 0.12",
        ];
        let mut kids = Vec::new();
        for (index, color) in colors.iter().enumerate() {
            let text = format!(
                "{color} rg\n0 0 220 300 re f\n1 1 1 rg\nBT /F1 26 Tf 48 150 Td (Page {}) Tj ET",
                index + 1
            );
            let content = doc.add_object(Stream::new(Dictionary::new(), text.into_bytes()));
            let page = doc.add_object(dictionary! {
                "Type" => "Page", "Parent" => tree, "Contents" => content,
                "Rotate" => if index == 2 { 90 } else { 0 },
            });
            kids.push(Object::Reference(page));
        }
        doc.objects.insert(tree, dictionary! {
            "Type" => "Pages", "Kids" => kids, "Count" => 5,
            "MediaBox" => vec![0.into(), 0.into(), 220.into(), 300.into()], "Resources" => resources,
        }.into());
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
        doc.trailer.set("Root", catalog);
        let input = file("source.pdf");
        doc.save(&input).unwrap();

        let imposed = file("nup.pdf");
        convert(
            None,
            "pdf-nup",
            std::slice::from_ref(&input),
            &imposed,
            "0",
            "4|24",
            &cancel,
        )
        .unwrap();
        assert!(
            Command::new(qpdf)
                .arg("--check")
                .arg(&imposed)
                .output()
                .unwrap()
                .status
                .success()
        );
        let output = Document::load(&imposed).unwrap();
        assert_eq!(output.get_pages().len(), 2);
        let bounds = output
            .get_dictionary(output.get_pages()[&1])
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap();
        assert!(bounds[3].as_float().unwrap() > bounds[2].as_float().unwrap());

        let review_dir = std::env::var_os("ROCKYKIT_NUP_REVIEW_DIR").map(PathBuf::from);
        for page in [1, 2] {
            let name = format!("nup-sheet-{page}.png");
            let png = file(&name);
            convert(
                Some(&renderer),
                "pdf-render",
                std::slice::from_ref(&imposed),
                &png,
                &page.to_string(),
                "680",
                &cancel,
            )
            .unwrap();
            let bitmap = image::open(&png).unwrap().into_rgb8();
            assert_eq!(bitmap.dimensions(), (481, 680));
            let pixel = |x, y| bitmap.get_pixel(x, y).0;
            assert_eq!(pixel(4, 4), [255, 255, 255]);
            if page == 1 {
                assert!(pixel(120, 80)[2] > 150);
                assert!(pixel(360, 80)[0] > 180 && pixel(360, 80)[1] < 80);
                assert!(pixel(120, 480)[1] > 140 && pixel(120, 480)[0] < 80);
                assert!(pixel(360, 430)[2] > 150 && pixel(360, 430)[1] < 100);
            } else {
                assert!(pixel(120, 80)[0] > 160 && pixel(120, 80)[2] < 50);
                assert_eq!(pixel(360, 80), [255, 255, 255]);
                assert_eq!(pixel(120, 430), [255, 255, 255]);
            }
            if let Some(directory) = &review_dir {
                std::fs::copy(png, directory.join(name)).unwrap();
            }
        }

        let text = file("selected.txt");
        convert(
            Some(&renderer),
            "pdf-text",
            std::slice::from_ref(&input),
            &text,
            "1,3-4",
            "1",
            &cancel,
        )
        .unwrap();
        let text = std::fs::read_to_string(text).unwrap();
        let lines: Vec<_> = text
            .lines()
            .map(|line| line.trim_matches(|ch: char| ch.is_whitespace()))
            .filter(|line| !line.is_empty())
            .collect();
        assert_eq!(lines, ["Page 1", "Page 3", "Page 4"]);
        let on_sheet = file("imposed.txt");
        convert(
            Some(&renderer),
            "pdf-text",
            &[imposed],
            &on_sheet,
            "z",
            "0",
            &cancel,
        )
        .unwrap();
        assert_eq!(std::fs::read_to_string(on_sheet).unwrap().trim(), "Page 5");
    }

    #[test]
    #[ignore = "requires installed FFmpeg with libass"]
    fn subtitle_burn_and_media_reports() {
        let ffmpeg = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/release/components/ffmpeg/bin/ffmpeg.exe");
        let workspace = tempfile::tempdir().unwrap();
        let folder = workspace.path().join("source [one], it's ready");
        std::fs::create_dir(&folder).unwrap();
        let file = |name: &str| folder.join(name);
        let cancel = AtomicBool::new(false);
        let clip = file("original clip.mp4");
        let source = Command::new(&ffmpeg)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=320x180:r=10",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440",
                "-t",
                "2",
                "-c:v",
                "libx264",
                "-c:a",
                "aac",
            ])
            .arg(&clip)
            .output()
            .unwrap();
        assert!(
            source.status.success(),
            "{}",
            String::from_utf8_lossy(&source.stderr)
        );

        let caption = file("captions [2], it's here.vtt");
        let text = "WEBVTT\n\n00:00:00.100 --> 00:00:00.900\nROCKYKIT CAPTION\n";
        let text: Vec<_> = [0xff, 0xfe]
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        std::fs::write(&caption, text).unwrap();
        let subtitled = file("with captions.mp4");
        convert(
            Some(&ffmpeg),
            "subtitle-burn",
            &[caption, clip],
            &subtitled,
            "0.5",
            "",
            &cancel,
        )
        .unwrap();

        let report = file("video.json");
        convert(
            Some(&ffmpeg),
            "video-info",
            std::slice::from_ref(&subtitled),
            &report,
            "",
            "",
            &cancel,
        )
        .unwrap();
        let video: serde_json::Value =
            serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap();
        assert_eq!(video["streams"][0]["codec_name"], "h264");
        assert_eq!(video["streams"][0]["width"], 320);
        assert_eq!(video["streams"][1]["codec_name"], "aac");
        assert_eq!(video["streams"].as_array().unwrap().len(), 2);

        let wav = file("audio.wav");
        convert(
            Some(&ffmpeg),
            "audio-trim",
            std::slice::from_ref(&subtitled),
            &wav,
            "0",
            "1",
            &cancel,
        )
        .unwrap();
        let report = file("audio.json");
        convert(
            Some(&ffmpeg),
            "audio-info",
            &[wav],
            &report,
            "",
            "",
            &cancel,
        )
        .unwrap();
        let audio: serde_json::Value =
            serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap();
        assert_eq!(audio["streams"][0]["sample_rate"], "44100");
        assert_eq!(audio["streams"][0]["codec_name"], "pcm_s16le");
        assert_eq!(audio["streams"][0]["channels"], 1);

        for (index, (time, has_caption)) in [("0.3", false), ("1.0", true), ("1.7", false)]
            .into_iter()
            .enumerate()
        {
            let frame = file(&format!("frame-{index}.png"));
            convert(
                Some(&ffmpeg),
                "video-frame",
                std::slice::from_ref(&subtitled),
                &frame,
                time,
                "",
                &cancel,
            )
            .unwrap();
            let bitmap = image::open(frame).unwrap().into_luma8();
            let bright = bitmap.pixels().filter(|pixel| pixel[0] > 180).count();
            assert_eq!(bright > 50, has_caption, "{time}: {bright} bright pixels");
        }
    }

    #[test]
    #[ignore = "requires installed Windows optional components"]
    fn pdf_edit_and_image_exports() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/components");
        let poppler = root.join("poppler/Library/bin");
        let renderer = poppler.join("pdftoppm.exe");
        let qpdf = root.join("qpdf/bin/qpdf.exe");
        let sandbox = tempfile::tempdir().unwrap();
        let path = |name| sandbox.path().join(name);
        let cancel = AtomicBool::new(false);

        let image = path("photo.png");
        let mut original = image::RgbaImage::from_pixel(144, 96, image::Rgba([45, 113, 170, 255]));
        for y in 12..44 {
            for x in 18..66 {
                original.put_pixel(x, y, image::Rgba([255, 0, 0, 0]));
            }
        }
        original.save(&image).unwrap();
        let jpeg = path("second.jpg");
        image::RgbImage::from_pixel(100, 80, image::Rgb([160, 66, 25]))
            .save(&jpeg)
            .unwrap();
        let document = path("photos.pdf");
        convert(
            None,
            "pdf-images",
            &[image, jpeg],
            &document,
            "",
            "",
            &cancel,
        )
        .unwrap();
        let parsed = lopdf::Document::load(&document).unwrap();
        assert_eq!(parsed.get_pages().len(), 2);
        let from_images = path("photos.png");
        convert(
            Some(&renderer),
            "pdf-render",
            std::slice::from_ref(&document),
            &from_images,
            "1",
            "720",
            &cancel,
        )
        .unwrap();
        let rendered = image::open(&from_images).unwrap().into_rgb8();
        assert_eq!(rendered.dimensions(), (720, 480));
        assert_eq!(rendered.get_pixel(220, 140).0, [255, 255, 255]);
        assert_eq!(rendered.get_pixel(500, 140).0, [45, 113, 170]);

        let archive = path("pages.zip");
        let mut progress = Vec::new();
        convert_with_progress(
            Some(&renderer),
            "pdf-render-zip",
            std::slice::from_ref(&document),
            &archive,
            ("2,1,2", "540"),
            &cancel,
            |percent| progress.push(percent),
        )
        .unwrap();
        assert_eq!(progress, [49, 99]);
        let mut archive = zip::ZipArchive::new(std::fs::File::open(archive).unwrap()).unwrap();
        assert_eq!(archive.len(), 2);
        for (index, name, dims) in [
            (0, "page-00001.png", (540, 360)),
            (1, "page-00002.png", (540, 432)),
        ] {
            let mut entry = archive.by_index(index).unwrap();
            assert_eq!(entry.name().unwrap(), name);
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let png = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap();
            assert_eq!((png.width(), png.height()), dims);
        }
        let interrupted = path("interrupted.zip");
        let token = AtomicBool::new(false);
        assert!(
            convert_with_progress(
                Some(&renderer),
                "pdf-render-zip",
                std::slice::from_ref(&document),
                &interrupted,
                ("1-z", "540"),
                &token,
                |_| token.store(true, Ordering::Relaxed),
            )
            .is_err()
        );
        assert!(!interrupted.exists());

        let cropped = path("cropped.pdf");
        convert(
            None,
            "pdf-crop",
            std::slice::from_ref(&document),
            &cropped,
            "1",
            "10,15,5,8",
            &cancel,
        )
        .unwrap();
        let parsed = lopdf::Document::load(&cropped).unwrap();
        let pages = parsed.get_pages();
        let page_crop = |page| parsed.get_dictionary(pages[&page]).unwrap().get(b"CropBox");
        let values: Vec<_> = page_crop(1)
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_float().unwrap())
            .collect();
        assert_eq!(values, [8., 5., 93., 62.]);
        assert!(page_crop(2).is_err());

        let numbered = path("numbered.pdf");
        let display_source = std::env::var_os("ROCKYKIT_PDF_REVIEW_SOURCE").map(PathBuf::from);
        let base = display_source.as_deref().unwrap_or(&document);
        convert(
            None,
            "pdf-number",
            &[base.to_owned()],
            &numbered,
            "1-z",
            "8",
            &cancel,
        )
        .unwrap();
        let parcel = lopdf::Document::load(&numbered).unwrap();
        assert!(parcel.extract_text(&[1]).unwrap().contains('8'));
        assert!(parcel.extract_text(&[2]).unwrap().contains('9'));
        let report = path("preflight.txt");
        convert(
            Some(&renderer),
            "pdf-preflight",
            std::slice::from_ref(&numbered),
            &report,
            "",
            "",
            &cancel,
        )
        .unwrap();
        let report = std::fs::read_to_string(report).unwrap();
        assert!(report.contains("Pages inspected: 1–2 of 2"));
        assert!(report.contains("TrimBox"));
        assert!(report.contains("Helvetica"));
        assert!(report.contains("x-ppi") && report.contains("y-ppi"));
        for output in [&document, &cropped, &numbered] {
            assert!(
                Command::new(&qpdf)
                    .arg("--check")
                    .arg(output)
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
        }
        let invalid = path("invalid.pdf");
        assert!(
            convert(
                None,
                "pdf-crop",
                std::slice::from_ref(&document),
                &invalid,
                "1-z",
                "100",
                &cancel
            )
            .is_err()
        );
        assert!(!invalid.exists());
        let out_of_range = path("invalid.png");
        assert!(
            convert(
                Some(&renderer),
                "pdf-render",
                &[document],
                &out_of_range,
                "50",
                "500",
                &cancel
            )
            .is_err()
        );
        assert!(!out_of_range.exists());

        if let Some(source) = display_source {
            let review = source.parent().unwrap();
            let specimen = review.join("crop-preview.pdf");
            convert(
                None,
                "pdf-crop",
                std::slice::from_ref(&source),
                &specimen,
                "1-z",
                "24,36,30,18",
                &cancel,
            )
            .unwrap();
            for (pdf, name, page) in [
                (&numbered, "numbered-page-1.png", "1"),
                (&numbered, "numbered-page-2.png", "2"),
                (&specimen, "cropped-page-1.png", "1"),
                (&specimen, "cropped-page-2.png", "2"),
            ] {
                convert(
                    Some(&renderer),
                    "pdf-render",
                    std::slice::from_ref(pdf),
                    &review.join(name),
                    page,
                    "700",
                    &cancel,
                )
                .unwrap();
            }
            std::fs::copy(from_images, review.join("image-page.png")).unwrap();
        }
    }

    #[test]
    #[ignore = "requires installed Windows optional components"]
    fn real_exports() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/components");
        let pdf = root.join("qpdf/bin/qpdf.exe");
        let ff = root.join("ffmpeg/bin/ffmpeg.exe");
        let manual = root.join("qpdf/share/doc/qpdf/qpdf-manual.pdf");
        let dir = tempfile::tempdir().unwrap();
        let file = |s: &str| dir.path().join(s);
        let token = AtomicBool::new(false);
        let small = file("sample.pdf");
        convert(
            Some(&pdf),
            "pdf-pages",
            &[manual],
            &small,
            "2,1",
            "",
            &token,
        )
        .unwrap();
        let merged = file("merged.pdf");
        convert(
            Some(&pdf),
            "pdf-merge",
            &[small.clone(), small.clone()],
            &merged,
            "",
            "",
            &token,
        )
        .unwrap();
        let count = Command::new(&pdf)
            .arg("--show-npages")
            .arg(&merged)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&count.stdout).trim(), "4");
        for mode in ["pdf-compress", "pdf-rotate"] {
            let result = file(mode);
            convert(
                Some(&pdf),
                mode,
                std::slice::from_ref(&small),
                &result,
                "1-z",
                "",
                &token,
            )
            .unwrap();
            assert!(
                Command::new(&pdf)
                    .arg("--check")
                    .arg(result)
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
        }
        let clip = file("clip.mp4");
        assert!(
            Command::new(&ff)
                .args([
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc=size=64x48:rate=12",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440",
                    "-t",
                    "3",
                    "-c:v",
                    "mpeg4",
                    "-c:a",
                    "aac"
                ])
                .arg(&clip)
                .status()
                .unwrap()
                .success()
        );
        let probe = root.join("ffmpeg/bin/ffprobe.exe");
        let wav = file("source.wav");
        assert!(
            Command::new(&ff)
                .args(["-loglevel", "error", "-i"])
                .arg(&clip)
                .args(["-map", "0:a:0", "-c:a", "pcm_s16le"])
                .arg(&wav)
                .output()
                .unwrap()
                .status
                .success()
        );
        let contact = file("contact.png");
        convert(
            Some(&ff),
            "video-contact",
            std::slice::from_ref(&clip),
            &contact,
            "1",
            "",
            &token,
        )
        .unwrap();
        assert_eq!(image::image_dimensions(&contact).unwrap(), (720, 402));
        let waveform = file("waveform.png");
        convert(
            Some(&ff),
            "audio-waveform",
            std::slice::from_ref(&wav),
            &waveform,
            "",
            "",
            &token,
        )
        .unwrap();
        assert_eq!(image::image_dimensions(waveform).unwrap(), (960, 240));
        let faded = file("faded.wav");
        convert(
            Some(&ff),
            "audio-fade",
            std::slice::from_ref(&wav),
            &faded,
            "0.5",
            "0.5",
            &token,
        )
        .unwrap();
        let samples = Command::new(&ff)
            .args(["-v", "error", "-i"])
            .arg(&faded)
            .args(["-ac", "1", "-ar", "8000", "-f", "s16le", "pipe:1"])
            .output()
            .unwrap();
        assert!(samples.status.success());
        let pcm = samples
            .stdout
            .chunks_exact(2)
            .map(|bytes| i16::from_le_bytes([bytes[0], bytes[1]]).unsigned_abs() as u64)
            .collect::<Vec<_>>();
        let signal = |offset| pcm[offset..offset + 400].iter().sum::<u64>();
        let middle = signal(pcm.len() / 2);
        assert!(middle > 0 && signal(0) < middle / 4 && signal(pcm.len() - 400) < middle / 4);
        for (id, output, a, b, expected) in [
            ("audio-trim", "audio-trim.wav", "0.25", "0.6", "pcm_s16le"),
            ("audio-normalise", "normalised.wav", "-16", "", "pcm_s16le"),
            ("audio-convert", "from-wav.wav", "wav", "", "pcm_s16le"),
            ("audio-convert", "from-wav.mp3", "mp3", "", "mp3"),
            ("audio-convert", "from-wav.flac", "flac", "", "flac"),
        ] {
            let output = file(output);
            convert(
                Some(&ff),
                id,
                std::slice::from_ref(&wav),
                &output,
                a,
                b,
                &token,
            )
            .unwrap();
            let stream = Command::new(&probe)
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=codec_name,sample_rate:format=duration",
                    "-of",
                    "json",
                ])
                .arg(output)
                .output()
                .unwrap();
            assert!(stream.status.success());
            let parsed: serde_json::Value = serde_json::from_slice(&stream.stdout).unwrap();
            assert_eq!(parsed["streams"][0]["codec_name"], expected);
            if id == "audio-trim" {
                let seconds = parsed["format"]["duration"]
                    .as_str()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap();
                assert!((seconds - 0.6).abs() < 0.015);
            }
            if id == "audio-normalise" {
                assert_eq!(parsed["streams"][0]["sample_rate"], "48000");
            }
        }
        let trimmed = file("trimmed.mp4");
        convert(
            Some(&ff),
            "video-trim",
            std::slice::from_ref(&clip),
            &trimmed,
            "0.25",
            "0.5",
            &token,
        )
        .unwrap();
        let info = Command::new(&probe)
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration:stream=codec_name",
                "-of",
                "json",
            ])
            .arg(trimmed)
            .output()
            .unwrap();
        assert!(info.status.success());
        let info: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
        assert_eq!(info["streams"][0]["codec_name"], "h264");
        assert_eq!(info["streams"][1]["codec_name"], "aac");
        let length: f64 = info["format"]["duration"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!((0.45..0.60).contains(&length));

        let frame = file("frame.png");
        convert(
            Some(&ff),
            "video-frame",
            std::slice::from_ref(&clip),
            &frame,
            "1.25",
            "",
            &token,
        )
        .unwrap();
        assert_eq!(image::image_dimensions(frame).unwrap(), (64, 48));
        let out_of_range = file("empty.mp4");
        assert!(
            convert(
                Some(&ff),
                "video-trim",
                std::slice::from_ref(&clip),
                &out_of_range,
                "9",
                "1",
                &token,
            )
            .is_err()
        );
        assert!(!out_of_range.exists());

        for (mode, ext, want) in [
            ("video-gif", "gif", "gif"),
            ("video-mute", "mkv", "mpeg4"),
            ("audio-export", "mp3", "mp3"),
        ] {
            let dest = file(ext);
            convert(
                Some(&ff),
                mode,
                std::slice::from_ref(&clip),
                &dest,
                "0",
                "1",
                &token,
            )
            .unwrap();
            let result = Command::new(&probe)
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=codec_name",
                    "-of",
                    "csv=p=0",
                ])
                .arg(&dest)
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), want);
            assert!(
                convert(
                    Some(&ff),
                    mode,
                    std::slice::from_ref(&clip),
                    &dest,
                    "0",
                    "1",
                    &token
                )
                .is_err()
            );
        }
        token.store(true, Ordering::Relaxed);
        let cancelled = file("cancelled.pdf");
        assert!(
            convert(
                Some(&pdf),
                "pdf-pages",
                &[small],
                &cancelled,
                "1",
                "",
                &token
            )
            .is_err()
        );
        assert!(!cancelled.exists());
    }
}
