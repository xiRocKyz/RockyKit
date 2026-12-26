use super::{Report, Row, storage};
use image::{
    DynamicImage, ImageFormat,
    codecs::jpeg::JpegEncoder,
    imageops::{FilterType, overlay},
};
use sha2::{Digest, Sha256, Sha512};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::Storage::FileSystem::*;

pub(super) fn checksum(p: &Path, expected: &str, sha512: bool, stop: &AtomicBool) -> Report {
    fn run<D: Digest>(p: &Path, stop: &AtomicBool) -> Option<String> {
        let mut h = D::new();
        let mut f = File::open(p).ok()?;
        let meta = f.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        let mut buf = vec![0; 128 * 1024];
        let mut remaining = meta.len();
        while remaining > 0 {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            let n = remaining.min(buf.len() as u64) as usize;
            f.read_exact(&mut buf[..n]).ok()?;
            h.update(&buf[..n]);
            remaining -= n as u64
        }
        let end = f.metadata().ok()?;
        if meta.len() != end.len() || meta.last_write_time() != end.last_write_time() {
            return None;
        }
        Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
    let Some(result) = (if sha512 {
        run::<Sha512>(p, stop)
    } else {
        run::<Sha256>(p, stop)
    }) else {
        return Report::message("File unavailable or changed during hashing.");
    };
    let expected = expected.trim();
    let status = if expected.is_empty() {
        "Digest calculated"
    } else if result.eq_ignore_ascii_case(expected) {
        "Verified · digests match"
    } else {
        "Mismatch · check the expected value and algorithm"
    };
    Report {
        summary: status.into(),
        rows: vec![Row {
            title: result.clone(),
            key: result,
            detail: p.to_string_lossy().into_owned(),
            ..Default::default()
        }],
    }
}
const SKIP: u32 = FILE_ATTRIBUTE_REPARSE_POINT
    | FILE_ATTRIBUTE_OFFLINE
    | FILE_ATTRIBUTE_RECALL_ON_OPEN
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
#[derive(Default)]
pub(super) struct Tree {
    pub(super) files: BTreeMap<PathBuf, u64>,
    names: usize,
    entries: usize,
}
impl Tree {
    pub(super) fn read(
        &mut self,
        base: &Path,
        p: &Path,
        d: u32,
        cancel: &AtomicBool,
    ) -> Option<()> {
        if d > 32 || fs::symlink_metadata(p).ok()?.file_attributes() & SKIP != 0 {
            return None;
        }
        for entry in fs::read_dir(p).ok()? {
            self.entries += 1;
            if self.entries > 50_000 || cancel.load(Ordering::Relaxed) {
                return None;
            }
            let entry = entry.ok()?;
            let m = entry.metadata().ok()?;
            if m.file_attributes() & SKIP != 0 {
                continue;
            }
            if m.is_dir() {
                self.read(base, &entry.path(), d + 1, cancel)?
            } else if m.is_file() {
                let relative = entry.path().strip_prefix(base).ok()?.to_owned();
                self.names += relative.as_os_str().len();
                if self.names > 6 << 20 {
                    return None;
                }
                self.files.insert(relative, m.len());
            }
        }
        Some(())
    }
}
pub(super) fn compare(left: &Path, right: &Path, cancel: &AtomicBool) -> Report {
    let mut a = Tree::default();
    let mut b = Tree::default();
    if a.read(left, left, 0, cancel).is_none() || b.read(right, right, 0, cancel).is_none() {
        return Report::message(
            "Choose smaller, readable folders. Limit of 50,000 entries per folder.",
        );
    }
    let mut rows = vec![];
    let mut matches = 0;
    let mut diff = 0;
    let mut buf = vec![0; 128 * 1024];
    for key in a
        .files
        .keys()
        .chain(b.files.keys().filter(|k| !a.files.contains_key(*k)))
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let (label, root, n) = match (a.files.get(key), b.files.get(key)) {
            (Some(&n), None) => ("Only on left", left, n),
            (None, Some(&n)) => ("Only on right", right, n),
            (Some(&n), Some(&m)) if n != m => ("Size differs", left, n),
            (Some(&n), Some(_)) => {
                match (
                    storage::digest(&left.join(key), n, &mut buf, cancel),
                    storage::digest(&right.join(key), n, &mut buf, cancel),
                ) {
                    (Some(l), Some(r)) if l == r => {
                        matches += 1;
                        continue;
                    }
                    (Some(_), Some(_)) => ("Content differs", left, n),
                    _ => ("Unreadable or linked", left, n),
                }
            }
            _ => continue,
        };
        diff += 1;
        if rows.len() < 500 {
            rows.push(Row::file(
                format!("{label} · {}", key.display()),
                &root.join(key),
                n,
            ))
        }
    }
    Report {
        summary: format!(
            "{matches} matching · {diff} differences or unreadable files · first 500 shown"
        ),
        rows,
    }
}

pub(super) struct Batch {
    pub files: Vec<PathBuf>,
    pub destination: PathBuf,
    pub logo: Option<PathBuf>,
    pub edge: u32,
    pub quality: u8,
    pub format: String,
}
impl Batch {
    pub fn run(self, stop: &AtomicBool) -> Report {
        if self.files.is_empty()
            || self.files.len() > 250
            || self.edge > 8192
            || !(1..=100).contains(&self.quality)
        {
            return Report::message(
                "Choose up to 250 images, an edge up to 8192 and quality 1–100.",
            );
        }
        let logo = if let Some(path) = &self.logo {
            let Ok((img, _)) = crate::images::decode(path, stop) else {
                return Report::message("Choose a readable watermark image.");
            };
            Some(img.thumbnail(1024, 1024))
        } else {
            None
        };
        let mut done = 0;
        let mut seen = BTreeSet::new();
        for path in &self.files {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let Some(stem) = path.file_stem() else {
                continue;
            };
            let mut name = stem.to_owned();
            name.push(format!("-export.{}", self.format));
            let dest = self.destination.join(name);
            if !seen.insert(dest.clone()) || dest.exists() {
                continue;
            }
            let Ok((mut image, _)) = crate::images::decode(path, stop) else {
                continue;
            };
            if self.edge > 0 && image.width().max(image.height()) > self.edge {
                image = image.resize(self.edge, self.edge, FilterType::Triangle)
            }
            if let Some(mark) = &logo {
                let mark = mark.thumbnail((image.width() / 4).max(1), (image.height() / 4).max(1));
                let x = image.width() - mark.width();
                let y = image.height() - mark.height();
                overlay(&mut image, &mark, x.into(), y.into());
            }
            let Ok(mut tmp) = tempfile::NamedTempFile::new_in(&self.destination) else {
                break;
            };
            let result = match self.format.as_str() {
                "jpg" => JpegEncoder::new_with_quality(&mut tmp, self.quality)
                    .encode_image(&DynamicImage::ImageRgb8(image.into_rgb8())),
                "webp" => image.write_to(&mut tmp, ImageFormat::WebP),
                _ => image.write_to(&mut tmp, ImageFormat::Png),
            };
            if result.is_ok()
                && tmp.flush().is_ok()
                && !stop.load(Ordering::Relaxed)
                && tmp.persist_noclobber(dest).is_ok()
            {
                done += 1
            }
        }
        Report::message(&format!(
            "Exported {done} of {}. Name conflicts and unsupported files were skipped.",
            self.files.len()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_contents_and_verifies_hashes() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let stop = false.into();
        for dir in [&a, &b] {
            fs::write(dir.path().join("same"), "abc").unwrap()
        }
        fs::write(a.path().join("x"), "a").unwrap();
        fs::write(b.path().join("x"), "b").unwrap();
        fs::write(a.path().join("y"), "").unwrap();
        let r = compare(a.path(), b.path(), &stop);
        assert_eq!(r.rows.len(), 2);
        assert!(r.summary.contains("1 matching"));
        let r = checksum(
            &a.path().join("same"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            false,
            &stop,
        );
        assert!(r.summary.starts_with("Verified"));
    }
    #[test]
    fn bulk_resizes_without_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("image.png");
        image::RgbImage::new(64, 32).save(&p).unwrap();
        let batch = || {
            Batch {
                files: vec![p.clone()],
                destination: dir.path().to_owned(),
                logo: Some(p.clone()),
                edge: 16,
                quality: 85,
                format: "jpg".into(),
            }
            .run(&false.into())
        };
        assert!(batch().summary.contains("1 of 1"));
        assert_eq!(
            image::image_dimensions(dir.path().join("image-export.jpg")).unwrap(),
            (16, 8)
        );
        assert!(batch().summary.contains("0 of 1"))
    }
}
