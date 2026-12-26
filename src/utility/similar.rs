use super::{Report, Row, data::Tree, media};
use crate::exports::{FileKind, run_process_bounded};
use image::imageops::FilterType;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
struct Sample {
    kind: FileKind,
    seconds: f64,
    values: Vec<u8>,
}
impl Sample {
    fn similar(&self, rhs: &Self) -> bool {
        if self.kind != rhs.kind
            || (self.seconds - rhs.seconds).abs() > 0.8
            || self.values.len() != rhs.values.len()
            || self.values.is_empty()
        {
            return false;
        }
        let mut difference = 0;
        let threshold = self.values.len() * if self.kind == FileKind::Audio { 8 } else { 6 };
        for (&a, &b) in self.values.iter().zip(&rhs.values) {
            difference += a.abs_diff(b) as usize;
            if difference > threshold {
                return false;
            }
        }
        true
    }
}
fn sample(path: &Path, kind: FileKind, stop: &AtomicBool) -> Option<Sample> {
    if kind == FileKind::Image {
        let (img, _) = crate::images::decode(path, stop).ok()?;
        let values = img
            .resize_exact(12, 12, FilterType::Triangle)
            .into_rgb8()
            .into_raw();
        return Some(Sample {
            kind,
            seconds: 0.,
            values,
        });
    }
    let exe = media::binary().ok()?;
    let seconds = media::duration(&exe, path, stop).ok()?;
    let mut values = Vec::new();
    for fraction in [0.25, 0.65] {
        let f = tempfile::NamedTempFile::new().ok()?;
        let mut cmd = media::command(&exe);
        cmd.args(["-ss", &format!("{:.4}", seconds * fraction)]);
        media::input(&mut cmd, path);
        if kind == FileKind::Audio {
            cmd.args(["-vn", "-t", "2", "-ac", "1", "-ar", "8000", "-f", "s16le"]);
        } else {
            cmd.args([
                "-an",
                "-frames:v",
                "1",
                "-vf",
                "scale=12:12:flags=area",
                "-pix_fmt",
                "rgb24",
                "-f",
                "rawvideo",
            ]);
        }
        cmd.args(["-threads", "1"]).arg(f.path());
        run_process_bounded(
            &mut cmd,
            f.path(),
            32000,
            stop,
            Instant::now() + Duration::from_secs(15),
        )
        .ok()?;
        let buf = std::fs::read(f.path()).ok()?;
        if kind == FileKind::Audio {
            // Log-scaled energy in successive 25 ms windows.
            if buf.len() < 400 {
                return None;
            }
            values.extend(buf.chunks_exact(400).map(|chunk| {
                let level = chunk
                    .chunks_exact(2)
                    .map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs() as u32)
                    .sum::<u32>()
                    / 200;
                ((1. + level as f32).log2() * 16.) as u8
            }));
        } else if buf.len() == 432 {
            values.extend(buf)
        } else {
            return None;
        }
    }
    Some(Sample {
        kind,
        seconds,
        values,
    })
}
pub(super) fn scan(base: &Path, stop: &AtomicBool) -> Report {
    let mut tree = Tree::default();
    if tree.read(base, base, 0, stop).is_none() {
        return Report::message("Choose a smaller readable folder with up to 50,000 entries.");
    }
    let mut groups: Vec<(Sample, Vec<(PathBuf, u64)>)> = vec![];
    let (mut count, mut skipped, mut capped) = (0, 0, false);
    for (path, n) in tree.files {
        if stop.load(Ordering::Relaxed) {
            return Report::message("Cancelled.");
        }
        let Some(kind @ (FileKind::Audio | FileKind::Image | FileKind::Video)) =
            FileKind::of(&path)
        else {
            continue;
        };
        if count >= 1000 {
            capped = true;
            break;
        }
        count += 1;
        let path = base.join(path);
        let Some(s) = sample(&path, kind, stop) else {
            skipped += 1;
            continue;
        };
        if let Some((_, g)) = groups.iter_mut().find(|(v, _)| s.similar(v)) {
            g.push((path, n))
        } else {
            groups.push((s, vec![(path, n)]))
        }
    }
    let mut rows = vec![];
    let mut total = 0;
    for (_, g) in groups.into_iter().filter(|g| g.1.len() > 1) {
        total += 1;
        for (p, n) in g {
            if rows.len() < 250 {
                rows.push(Row::file(
                    format!(
                        "Group {total} · {}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    &p,
                    n,
                ))
            }
        }
    }
    Report {
        summary: format!(
            "{total} possible groups · {} sampled · {skipped} skipped · showing up to 250 files{} · audio and video require FFmpeg",
            count - skipped,
            if capped {
                " · first 1,000 files only"
            } else {
                ""
            }
        ),
        rows,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rescaled_images_group_by_pixels() {
        let d = tempfile::tempdir().unwrap();
        for (i, v) in [120u8, 122, 255].into_iter().enumerate() {
            let img = image::RgbImage::from_pixel(64 + i as u32, 64, image::Rgb([v, 0, 80]));
            img.save(d.path().join(format!("{i}.png"))).unwrap();
        }
        let report = scan(d.path(), &AtomicBool::new(false));
        assert_eq!(report.rows.len(), 2)
    }
}
