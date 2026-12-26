use super::{Report, Row, Session};
use crate::{
    Workbench,
    exports::{self, FileKind},
    subtitles,
};
use std::{
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, &'static str>;
const FAILED: &str =
    "Could not process this file. Check the input, output space and selected encoder.";
const OUTPUT_LIMIT: u64 = 16 * 1024 * 1024 * 1024;
pub(super) fn binary() -> Result<PathBuf> {
    #[cfg(test)]
    {
        Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/release/components/ffmpeg/bin/ffmpeg.exe"))
    }
    #[cfg(not(test))]
    {
        exports::engine("ffmpeg", "bin", "ffmpeg")
            .map_err(|_| "Install the optional FFmpeg component to use this tool.")
    }
}
pub(super) fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-filter_threads",
        "1",
        "-filter_complex_threads",
        "1",
    ]);
    cmd
}
pub(super) fn input(cmd: &mut Command, path: &Path) {
    cmd.args([
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        &format!(
            "{},gif,webp_anim,webp_pipe,gif_pipe,png_pipe,jpeg_pipe,bmp_pipe,tiff_pipe",
            exports::MEDIA_FORMATS
        ),
        "-threads",
        "2",
        "-i",
    ])
    .arg(path);
}
pub(super) fn duration(exe: &Path, path: &Path, stop: &AtomicBool) -> Result<f64> {
    let mut file = tempfile::NamedTempFile::new().map_err(|_| FAILED)?;
    let mut cmd = exports::probe_command(exe, path, None, "format=duration");
    cmd.stdout(file.as_file().try_clone().map_err(|_| FAILED)?);
    exports::run_process_bounded(
        &mut cmd,
        file.path(),
        4096,
        stop,
        Instant::now() + Duration::from_secs(15),
    )
    .map_err(|_| FAILED)?;
    file.rewind().map_err(|_| FAILED)?;
    let info: serde_json::Value = serde_json::from_reader(file.take(4096)).map_err(|_| FAILED)?;
    info["format"]["duration"]
        .as_str()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|d| *d > 0. && *d <= 86400.)
        .ok_or("Cannot determine duration. Choose a clip of up to 24 hours.")
}
pub(super) fn still(
    path: &Path,
    kind: FileKind,
    ms: Option<u64>,
    stop: &AtomicBool,
) -> Result<image::DynamicImage> {
    let temp = tempfile::Builder::new()
        .suffix(".png")
        .tempfile()
        .map_err(|_| FAILED)?;
    let limit = Instant::now() + Duration::from_secs(20);
    if kind == FileKind::Pdf {
        let renderer = exports::engine("poppler", "Library/bin", "pdftoppm")
            .map_err(|_| "PDF preview requires the optional Poppler component.")?;
        crate::pdf_poppler::render(&renderer, path, temp.path(), "1", "1024", stop, limit)
            .map_err(|_| "Cannot preview this PDF.")?;
    } else {
        let exe = binary()?;
        let mut cmd = command(&exe);
        if kind == FileKind::Video {
            let pos = match ms {
                Some(n) => format!("{}.{:03}", n / 1000, n % 1000),
                None => format!("{:.3}", duration(&exe, path, stop).unwrap_or(0.) * 0.25),
            };
            cmd.args(["-ss", &pos]);
        }
        input(&mut cmd, path);
        if kind == FileKind::Video {
            cmd.args([
                "-an",
                "-vf",
                "scale=960:540:force_original_aspect_ratio=decrease",
            ]);
        } else {
            cmd.args(["-filter_complex","[0:a:0]atrim=duration=15,aresample=8000,aformat=channel_layouts=mono,showwavespic=s=960x180:colors=0xBCFF43[wave]","-map","[wave]"]);
        }
        cmd.args(["-frames:v", "1", "-threads", "1", "-update", "1"])
            .arg(temp.path());
        exports::run_process_bounded(&mut cmd, temp.path(), 4 * 1024 * 1024, stop, limit)
            .map_err(|_| "Could not preview the selected media.")?;
    }
    crate::images::decode(temp.path(), stop)
        .map(|(img, _)| img)
        .map_err(|_| "No preview at this position.")
}
fn bitrate(mib: u32, seconds: f64) -> Result<String> {
    let rate = (f64::from(mib) * 8388.608 * 0.975 / seconds - 128.).floor();
    if !(1..=16384).contains(&mib) || !(80.0..=200000.).contains(&rate) {
        return Err("Choose a target giving 80 to 200,000 kbps of video and 128 kbps of audio.");
    }
    Ok(format!("{rate}k"))
}
fn width(v: &str) -> Result<u32> {
    v.trim()
        .parse::<u32>()
        .ok()
        .filter(|x| (16..=7680).contains(x) && x % 2 == 0)
        .ok_or("Choose an even width from 16 to 7680.")
}
fn geometry(crop: &str, w: &str) -> Result<String> {
    let mut filters = vec![];
    if !crop.trim().is_empty() {
        let invalid = "Use four even pixel values for x, y, width, height.";
        let nums = crop
            .split(',')
            .take(5)
            .map(|v| {
                v.trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n <= 16384 && *n % 2 == 0)
                    .ok_or(invalid)
            })
            .collect::<Result<Vec<_>>>()?;
        let [x, y, cw, ch] = nums.as_slice() else {
            return Err(invalid);
        };
        if *cw < 2 || *ch < 2 {
            return Err(invalid);
        }
        filters.push(format!("crop={cw}:{ch}:{x}:{y}"))
    }
    if !w.trim().is_empty() {
        filters.push(format!("scale={}:-2", width(w)?))
    }
    if filters.is_empty() {
        return Err("Enter crop values or a width.");
    }
    Ok(filters.join(","))
}
struct Job {
    tool: String,
    option: String,
    a: String,
    b: String,
}
impl Job {
    fn extension(&self) -> &'static str {
        match (self.tool.as_str(), self.option.as_str()) {
            ("util-animate", "GIF") => "gif",
            ("util-animate", _) => "webp",
            ("util-denoise", "FLAC") => "flac",
            ("util-denoise", _) => "wav",
            ("util-convert", "VP9 · WebM") => "webm",
            ("util-convert", "HEVC · MKV") => "mkv",
            ("util-sync", "WebVTT") => "vtt",
            ("util-sync", _) => "srt",
            _ => "mp4",
        }
    }
    fn timing(&self) -> Result<subtitles::Timing> {
        let offset = self
            .a
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|v| v.unsigned_abs() <= 86_400_000)
            .ok_or("Enter a signed millisecond offset up to one day.")?;
        subtitles::Timing::new(offset, &self.b)
            .map_err(|_| "Choose a timing scale from 0.1 to 10 or a ratio such as 1000/1001.")
    }
    fn transcode(&self, path: &Path, out: &Path, stop: &AtomicBool) -> Result<()> {
        let ext = self.extension();
        if self.tool == "util-sync" {
            return subtitles::export(path, out, ext, self.timing()?, stop)
                .map_err(|_| "Check SRT or VTT formatting and the 8 MiB input limit.");
        }
        let exe = binary()?;
        let mut cmd = command(&exe);
        input(&mut cmd, path);
        let option = self.option.as_str();
        let mut codec = "libx264";
        let mut filter = String::new();
        match self.tool.as_str() {
            "util-compress" => {
                let size = self
                    .a
                    .trim()
                    .parse()
                    .map_err(|_| "Enter a whole target size in MiB.")?;
                let rate = bitrate(size, duration(&exe, path, stop)?)?;
                cmd.args(["-b:v", &rate]);
            }
            "util-convert" => {
                codec = match option {
                    "NVIDIA · MP4" => "h264_nvenc",
                    "Intel · MP4" => "h264_qsv",
                    "AMD · MP4" => "h264_amf",
                    "HEVC · MKV" => "libx265",
                    "VP9 · WebM" => "libvpx-vp9",
                    _ => "libx264",
                }
            }
            "util-crop" => filter = geometry(&self.a, &self.b)?,
            "util-tonemap" => {
                let curve = match option {
                    "Reinhard" => "reinhard",
                    "Mobius" => "mobius",
                    _ => "hable",
                };
                filter = format!(
                    "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap={curve}:desat=2,zscale=t=bt709:m=bt709:r=tv,format=yuv420p"
                );
                cmd.args([
                    "-colorspace",
                    "bt709",
                    "-color_trc",
                    "bt709",
                    "-color_primaries",
                    "bt709",
                ]);
            }
            "util-animate" => {
                let w = width(&self.a)?;
                let fps = self
                    .b
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|n| (1..=30).contains(n) && w <= 1920)
                    .ok_or("Use 1–30 frames per second and a width up to 1920.")?;
                let mut f = format!("fps={fps},scale=min(iw\\,{w}):-1:flags=lanczos");
                cmd.args(["-t", "120", "-an"]);
                if ext == "gif" {
                    f.push_str(",split[a][b];[a]palettegen=stats_mode=single:max_colors=128[p];[b][p]paletteuse=new=1:dither=bayer");
                    cmd.args(["-loop", "0"]);
                } else {
                    cmd.args(["-c:v", "libwebp_anim", "-quality", "75", "-loop", "0"]);
                }
                cmd.args(["-vf", &f]);
            }
            "util-denoise" => {
                let nr = self
                    .a
                    .trim()
                    .parse::<u8>()
                    .ok()
                    .filter(|n| (1..=30).contains(n))
                    .ok_or("Set noise reduction between 1 and 30 dB.")?;
                cmd.args([
                    "-map",
                    "0:a:0",
                    "-vn",
                    "-af",
                    &format!("afftdn=nr={nr}:tn=1"),
                ]);
            }
            _ => return Err("Unknown operation."),
        }
        if matches!(ext, "mp4" | "mkv" | "webm") {
            if !filter.is_empty() {
                cmd.args(["-vf", &filter]);
            }
            cmd.args([
                "-map",
                "0:v:0",
                "-map",
                "0:a:0?",
                "-c:v",
                codec,
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                if ext == "webm" { "libopus" } else { "aac" },
                "-b:a",
                "128k",
            ]);
            if matches!(codec, "libx264" | "libx265") {
                cmd.args(["-preset", "veryfast"]);
            }
            if codec == "libx265" {
                cmd.args(["-x265-params", "pools=2:frame-threads=1"]);
            }
        }
        cmd.args(["-map_metadata", "-1", "-threads", "2"]).arg(out);
        exports::run_process_bounded(
            &mut cmd,
            out,
            OUTPUT_LIMIT,
            stop,
            Instant::now() + Duration::from_secs(14400),
        )
        .map_err(|_| FAILED)
    }
}

pub(super) struct Cue {
    start: u64,
    end: u64,
    text: String,
}
fn cues(path: &Path) -> Result<Vec<Cue>> {
    let mut bytes = vec![];
    std::fs::File::open(path)
        .and_then(|f| f.take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes))
        .map_err(|_| FAILED)?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("Subtitles exceed 8 MiB.");
    }
    let text = subtitles::decode(&bytes).map_err(|_| "Choose UTF-8 or UTF-16 subtitles.")?;
    let mut lines = text.lines();
    let mut result = Vec::new();
    while let Some(line) = lines.next() {
        if let Some((a, b)) = line.split_once("-->")
            && let Some(start) = subtitles::parse_timestamp(a.trim())
            && let Some(end) = b
                .split_whitespace()
                .next()
                .and_then(subtitles::parse_timestamp)
        {
            result.push(Cue {
                start,
                end,
                text: lines.next().unwrap_or_default().chars().take(160).collect(),
            });
            if result.len() == 200 {
                break;
            }
        }
    }
    if result.is_empty() {
        return Err("Choose SRT or WebVTT subtitles.");
    }
    Ok(result)
}
fn preview(items: &[Cue], timing: subtitles::Timing) -> Report {
    let span = items.last().map_or(1, |v| timing.apply(v.end).max(1));
    let rows = items
        .iter()
        .map(|cue| {
            let start = timing.apply(cue.start);
            let end = timing.apply(cue.end);
            let time = |n| subtitles::timestamp(n, true);
            Row {
                key: start.to_string(),
                title: cue.text.clone(),
                detail: format!("{}  →  {} – {}", time(cue.start), time(start), time(end)),
                value: if end <= start {
                    "Omitted".into()
                } else {
                    String::new()
                },
                bar: (start as f64 / span as f64).min(1.) as f32,
                ..Default::default()
            }
        })
        .collect();
    Report {
        summary: format!(
            "Previewing {} cues · export processes the entire file",
            items.len()
        ),
        rows,
    }
}
pub(super) fn dest(ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Choose a new file")
        .add_filter(ext, &[ext])
        .set_file_name(format!("RockyKit-output.{ext}"))
        .save_file()
        .map(|p| p.with_extension(ext))
}
pub(super) fn output(
    path: &Path,
    ext: &str,
    stop: &AtomicBool,
    run: impl FnOnce(&Path) -> Result<()>,
) -> Result<Report> {
    let exists = "Choose a new file name. Existing files are preserved.";
    if path.exists() {
        return Err(exists);
    }
    let tmp = tempfile::Builder::new()
        .suffix(&format!(".{ext}"))
        .tempfile_in(path.parent().ok_or(FAILED)?)
        .map_err(|_| FAILED)?;
    run(tmp.path())?;
    let bytes = tmp.as_file().metadata().map_err(|_| FAILED)?.len();
    if stop.load(Ordering::Acquire) || bytes == 0 {
        return Err(FAILED);
    }
    tmp.persist_noclobber(path).map_err(|_| exists)?;
    Ok(Report {
        summary: "Export complete.".into(),
        rows: vec![Row::file("Saved file".into(), path, bytes)],
    })
}
impl Session {
    pub(super) fn select_media(&mut self, ui: &Workbench, file: PathBuf) {
        if ui.get_util_id() == "util-sync" {
            match cues(&file) {
                Ok(items) => self.cues = items,
                Err(e) => {
                    ui.set_util_status(e.into());
                    return;
                }
            }
        }
        ui.set_util_path(
            file.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref()
                .into(),
        );
        self.source = Some(file);
        Report::message("").show(ui);
        if ui.get_util_id() == "util-sync" {
            self.media(ui, "util-sync-refresh", "");
        }
    }

    pub(super) fn media(&mut self, ui: &Workbench, action: &str, value: &str) {
        let tool = ui.get_util_id().to_string();
        if tool == "util-sync" {
            ui.set_util_image(Default::default());
            if action == "util-reference" {
                if let Some(path) = FileKind::Video.pick_file() {
                    ui.set_reference_name(
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .as_ref()
                            .into(),
                    );
                    self.reference = Some(path);
                }
                return;
            }
        }
        if action == "util-media-pick" {
            let Some(file) = (match tool.as_str() {
                "util-sync" => FileKind::Subtitle.pick_file(),
                "util-animate" => rfd::FileDialog::new()
                    .add_filter("Animation", &["gif", "webp"])
                    .pick_file(),
                "util-denoise" => rfd::FileDialog::new()
                    .add_filter(
                        "Audio or video",
                        &[FileKind::Audio.extensions(), FileKind::Video.extensions()].concat(),
                    )
                    .pick_file(),
                _ => FileKind::Video.pick_file(),
            }) else {
                return;
            };
            return self.select_media(ui, file);
        }
        if action == "util-nudge" {
            let Ok(ms) = ui.get_util_text().trim().parse::<i64>() else {
                ui.set_util_status("Enter an offset in milliseconds.".into());
                return;
            };
            ui.set_util_text(
                ms.saturating_add(if value == "+" { 100 } else { -100 })
                    .clamp(-86400000, 86400000)
                    .to_string()
                    .into(),
            );
        }
        let job = Job {
            tool,
            option: value.into(),
            a: ui.get_util_text().to_string(),
            b: ui.get_util_find().to_string(),
        };
        let Some(path) = self.source.clone() else {
            return;
        };
        if action == "util-frame" && job.tool == "util-sync" {
            use slint::ComponentHandle;
            use std::sync::atomic::Ordering;
            let Some(reference) = self.reference.clone() else {
                return;
            };
            let Some(i) = value.parse::<usize>().ok().filter(|&i| i < self.cues.len()) else {
                return;
            };
            let Ok(t) = job.timing() else {
                ui.set_util_status("Check the offset and scale.".into());
                return;
            };
            let mut report = preview(&self.cues, t);
            let start = t.apply(self.cues[i].start);
            report.summary = format!(
                "{} · {}",
                subtitles::timestamp(start, true),
                self.cues[i].text
            );
            let weak = ui.as_weak();
            self.worker(ui, move |stop| {
                match still(&reference, FileKind::Video, Some(start), stop) {
                    Ok(img) => {
                        let pixels = img.into_rgba8();
                        let done = stop.clone();
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            if !done.load(Ordering::Acquire) {
                                ui.set_util_image(slint::Image::from_rgba8(
                                    slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                                        pixels.as_raw(),
                                        pixels.width(),
                                        pixels.height(),
                                    ),
                                ))
                            }
                        });
                    }
                    Err(message) => report.summary = message.into(),
                }
                report
            });
            return;
        }
        if action != "util-media-run" {
            if job.tool == "util-sync" {
                match job.timing() {
                    Ok(t) => preview(&self.cues, t),
                    Err(e) => Report::message(e),
                }
                .show(ui)
            }
            return;
        }
        let ext = job.extension();
        let Some(out) = dest(ext) else { return };
        self.worker(ui, move |stop| {
            output(&out, ext, stop, |tmp| job.transcode(&path, tmp, stop))
                .unwrap_or_else(Report::message)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_and_sync() {
        assert_eq!(
            geometry("10,20,640,360", "320").unwrap(),
            "crop=640:360:10:20,scale=320:-2"
        );
        assert!(geometry("0,0,22,46;movie=x", "").is_err());
        assert!(geometry("", "9999").is_err());
        assert!(bitrate(0, 1.).is_err());
        assert_eq!(bitrate(10, 60.).unwrap(), "1235k");
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("test.srt");
        std::fs::write(&p, "1\n00:00:00,100 --> 00:00:00,900\nTest\n").unwrap();
        let c = cues(&p).unwrap();
        let row = &preview(&c, subtitles::Timing::shift(-1000)).rows[0];
        assert_eq!(row.value, "Omitted");
        assert!(output(&p, "srt", &AtomicBool::new(false), |_| panic!()).is_err());
    }
    #[test]
    #[ignore = "requires bundled FFmpeg"]
    fn media_jobs() {
        use std::os::windows::process::CommandExt;
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("sample.mp4");
        let status = command(&binary().unwrap())
            .creation_flags(0x08000000)
            .args([
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=192x108:rate=10",
                "-f",
                "lavfi",
                "-i",
                "anullsrc",
                "-t",
                "1",
                "-threads",
                "2",
                "-color_trc",
                "smpte2084",
                "-c:v",
                "libx264",
                "-x264-params",
                "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc",
                "-colorspace",
                "bt2020nc",
                "-color_primaries",
                "bt2020",
            ])
            .arg(&src)
            .status()
            .unwrap();
        assert!(status.success());
        let stop = AtomicBool::new(false);
        assert!(still(&src, FileKind::Video, Some(100), &stop).is_ok());
        assert!(still(&src, FileKind::Audio, None, &stop).is_ok());
        std::fs::copy(&src, dir.path().join("copy.mp4")).unwrap();
        assert_eq!(
            crate::utility::similar::scan(dir.path(), &stop).rows.len(),
            2
        );
        for (tool, option, a, b) in [
            ("compress", "", "1", ""),
            ("convert", "VP9 · WebM", "", ""),
            ("convert", "HEVC · MKV", "", ""),
            ("crop", "", "4,4,80,60", "64"),
            ("denoise", "FLAC", "10", ""),
            ("tonemap", "Hable", "", ""),
            ("animate", "GIF", "96", "8"),
            ("animate", "WebP", "96", "8"),
            ("animate", "GIF", "64", "4"),
        ] {
            let job = Job {
                tool: format!("util-{tool}"),
                option: option.into(),
                a: a.into(),
                b: b.into(),
            };
            let file = dir.path().join(format!("{tool}-{a}.{}", job.extension()));
            let input = match (tool, option, a) {
                ("animate", "WebP", _) => dir.path().join("animate-96.gif"),
                ("animate", "GIF", "64") => dir.path().join("animate-96.webp"),
                _ => src.clone(),
            };
            if let Err(e) = output(&file, job.extension(), &stop, |tmp| {
                job.transcode(&input, tmp, &stop)
            }) {
                panic!("{tool} {option} {a}: {e}")
            }
            if tool == "tonemap" {
                let tags = exports::probe_command(
                    &binary().unwrap(),
                    &file,
                    Some("v:0"),
                    "stream=color_transfer,color_primaries,color_space",
                )
                .creation_flags(0x08000000)
                .output()
                .unwrap();
                assert_eq!(
                    String::from_utf8_lossy(&tags.stdout)
                        .matches("bt709")
                        .count(),
                    3
                );
            }
        }
    }
}
