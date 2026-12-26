use super::{Report, Row};
use sha2::{Digest, Sha256};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
    fs::{self, OpenOptions},
    io::Read,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::Storage::FileSystem::*;

pub(super) mod recycle;

pub(super) const SKIP: u32 = FILE_ATTRIBUTE_REPARSE_POINT
    | FILE_ATTRIBUTE_OFFLINE
    | FILE_ATTRIBUTE_RECALL_ON_OPEN
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
const MAX_ENTRIES: usize = 500_000;
const MAX_FILES: usize = 80_000;
const MAX_NAMES: usize = 12 << 20;
const TOP: usize = 60;

#[derive(Default)]
struct Scan {
    visited: usize,
    skipped: usize,
    limited: bool,
    count: usize,
    total: u64,
    types: [u64; 7],
    files: BinaryHeap<Reverse<(u64, PathBuf)>>,
    folders: BinaryHeap<Reverse<(u64, PathBuf)>>,
    candidates: Vec<(u64, PathBuf)>,
    names: usize,
}

fn top(heap: &mut BinaryHeap<Reverse<(u64, PathBuf)>>, size: u64, path: &Path) {
    if heap.len() == TOP {
        if heap.peek().unwrap().0.0 >= size {
            return;
        }
        heap.pop();
    }
    heap.push(Reverse((size, path.to_owned())));
}
fn category(p: &Path) -> usize {
    let ext = p.extension().and_then(|v| v.to_str()).unwrap_or_default();
    [
        "mkv mp4 mov avi webm m4v",
        "jpg jpeg png bmp gif webp heic raw tif tiff",
        "mp3 wav ogg opus flac aac m4a",
        "zip 7z rar gz tar iso",
        "doc docx pdf txt xlsx csv pptx",
        "exe msi dll sys",
    ]
    .iter()
    .position(|group| group.split(' ').any(|x| x.eq_ignore_ascii_case(ext)))
    .unwrap_or(6)
}

impl Scan {
    fn visit(&mut self, dir: &Path, depth: usize, duplicates: bool, cancel: &AtomicBool) -> u64 {
        let mut size = 0u64;
        let Ok(entries) = fs::read_dir(dir) else {
            self.skipped += 1;
            return 0;
        };
        for entry in entries {
            if self.limited || cancel.load(Ordering::Relaxed) {
                break;
            }
            if self.visited >= MAX_ENTRIES {
                self.limited = true;
                break;
            }
            self.visited += 1;
            let Ok(entry) = entry else {
                self.skipped += 1;
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                self.skipped += 1;
                continue;
            };
            if meta.file_attributes() & SKIP != 0 {
                self.skipped += 1;
                continue;
            }
            let path = entry.path();
            if meta.is_dir() {
                if depth >= 32 {
                    self.skipped += 1;
                    continue;
                }
                let sub = self.visit(&path, depth + 1, duplicates, cancel);
                size = size.saturating_add(sub);
                if !duplicates && depth == 0 {
                    top(&mut self.folders, sub, &path)
                }
            } else if meta.is_file() {
                let n = meta.len();
                size = size.saturating_add(n);
                self.count += 1;
                if !duplicates {
                    let t = category(&path);
                    self.types[t] = self.types[t].saturating_add(n);
                    top(&mut self.files, n, &path);
                } else if n != 0 {
                    self.names += path.as_os_str().len();
                    if self.names > MAX_NAMES || self.candidates.len() >= MAX_FILES {
                        self.limited = true;
                        break;
                    }
                    self.candidates.push((n, path));
                }
            }
        }
        size
    }
}

pub(super) fn bytes(n: u64) -> String {
    for (scale, label) in [
        (1 << 40, "TiB"),
        (1 << 30, "GiB"),
        (1 << 20, "MiB"),
        (1 << 10, "KiB"),
    ] {
        if n >= scale {
            return format!("{:.2} {label}", n as f64 / scale as f64);
        }
    }
    format!("{n} B")
}

pub(super) fn digest(
    path: &Path,
    size: u64,
    buf: &mut [u8],
    stop: &AtomicBool,
) -> Option<[u8; 32]> {
    let mut f = ordinary(path, FILE_SHARE_READ)?;
    sha256(&mut f, size, buf, stop)
}
pub(super) fn ordinary(path: &Path, sharing: u32) -> Option<fs::File> {
    let f = OpenOptions::new()
        .read(true)
        .share_mode(sharing)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_SEQUENTIAL_SCAN)
        .open(path)
        .ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
        || info.dwFileAttributes & SKIP != 0
        || !f.metadata().ok()?.is_file()
    {
        return None;
    }
    Some(f)
}
fn sha256(f: &mut fs::File, size: u64, buf: &mut [u8], stop: &AtomicBool) -> Option<[u8; 32]> {
    if buf.is_empty() || f.metadata().ok()?.len() != size {
        return None;
    }
    let mut hash = Sha256::new();
    let mut left = size;
    while left != 0 {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let n = (buf.len() as u64).min(left) as usize;
        f.read_exact(&mut buf[..n]).ok()?;
        hash.update(&buf[..n]);
        left -= n as u64;
    }
    Some(hash.finalize().into())
}
fn hex(digest: &[u8; 32]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(64);
    for byte in digest {
        let _ = write!(&mut result, "{byte:02x}");
    }
    result
}
pub(super) struct Selection {
    selected: PathBuf,
    retained: PathBuf,
    key: String,
}
pub(super) fn selection(ui: &crate::Workbench, index: usize) -> Option<Selection> {
    use slint::Model;
    if ui.get_util_id() != "util-duplicates" {
        return None;
    }
    let rows = ui.get_util_rows();
    let row = rows.row_data(index)?;
    if row.key.len() != 64 {
        return None;
    }
    let kept = rows
        .iter()
        .find(|item| item.key == row.key && item.detail != row.detail)?;
    if !super::confirm(
        "Move one duplicate to the Recycle Bin?",
        &format!(
            "Move this file to the Recycle Bin?\n\n{}\n\nKeep this matching copy\n\n{}\n\nBoth files will be verified again.",
            row.detail, kept.detail
        ),
    ) {
        return None;
    }
    Some(Selection {
        selected: PathBuf::from(row.detail.as_str()),
        retained: PathBuf::from(kept.detail.as_str()),
        key: row.key.to_string(),
    })
}
impl Selection {
    fn verified(&self, stop: &AtomicBool) -> Option<(fs::File, fs::File)> {
        if self.selected == self.retained || self.key.len() != 64 || stop.load(Ordering::Relaxed) {
            return None;
        }
        // Keep both files write-locked and prevent changes to the retained name
        // until the shell finishes. Hard links are excluded by ordinary().
        let mut retained = ordinary(&self.retained, FILE_SHARE_READ)?;
        let mut selected = ordinary(&self.selected, FILE_SHARE_READ | FILE_SHARE_DELETE)?;
        let size = retained.metadata().ok()?.len();
        if size == 0 {
            return None;
        }
        let mut buffer = vec![0; 128 * 1024];
        let digest = sha256(&mut retained, size, &mut buffer, stop)?;
        if hex(&digest) != self.key || sha256(&mut selected, size, &mut buffer, stop)? != digest {
            return None;
        }
        Some((retained, selected))
    }
    pub(super) fn recycle(self, stop: &AtomicBool) -> Report {
        if !recycle::local_file(&self.retained) || !recycle::local_file(&self.selected) {
            return Report::message("Only ordinary files on fixed local drives can be recycled.");
        }
        let Some((_retained, selected)) = self.verified(stop) else {
            return Report::message(
                "A file changed or is unavailable. Scan again before recycling.",
            );
        };
        if !stop.load(Ordering::Acquire) && recycle::one(&self.selected, &selected, stop).is_ok() {
            Report::message("Moved one copy to the Recycle Bin. Scan again to refresh the groups.")
        } else {
            Report::message("Could not confirm recycling. Check the folder and scan again.")
        }
    }
}

pub(super) fn scan(root: &Path, duplicates: bool, stop: &AtomicBool) -> Report {
    if !fs::symlink_metadata(root).is_ok_and(|m| m.is_dir() && m.file_attributes() & SKIP == 0) {
        return Report::message("Choose a local folder without a link or placeholder.");
    }
    let mut s = Scan::default();
    s.total = s.visit(root, 0, duplicates, stop);
    let mut rows = Vec::new();
    let mut summary = if duplicates {
        let mut buf = vec![0; 128 * 1024];
        s.candidates.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let mut groups = 0;
        let mut extra = 0u64;
        for chunk in s.candidates.chunk_by(|a, b| a.0 == b.0) {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            if chunk.len() < 2 {
                continue;
            }
            let mut hashes = BTreeMap::<[u8; 32], Vec<&Path>>::new();
            for (n, p) in chunk {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                if let Some(id) = digest(p, *n, &mut buf, stop) {
                    hashes.entry(id).or_default().push(p)
                } else {
                    s.skipped += 1
                }
            }
            for (digest, paths) in hashes.into_iter().filter(|(_, g)| g.len() > 1) {
                groups += 1;
                let size = chunk[0].0;
                extra = extra.saturating_add(size.saturating_mul((paths.len() - 1) as u64));
                let shown = &paths[..paths.len().min(500 - rows.len())];
                let key = if shown.len() >= 2 && shown.iter().all(|p| p.to_str().is_some()) {
                    hex(&digest)
                } else {
                    String::new()
                };
                for path in shown {
                    let mut row = Row::file(
                        format!("Group {groups}  ·  {} copies", paths.len()),
                        path,
                        size,
                    );
                    row.key = key.clone();
                    rows.push(row);
                }
            }
        }
        format!(
            "{} files · {groups} matching groups · {} in extra copies",
            s.count,
            bytes(extra)
        )
    } else {
        let mut types: Vec<_> = [
            "Video",
            "Images",
            "Audio",
            "Archives",
            "Documents",
            "Programs",
            "Other",
        ]
        .into_iter()
        .zip(s.types)
        .collect();
        types.sort_by_key(|t| Reverse(t.1));
        for (name, n) in types {
            if n > 0 {
                rows.push(Row {
                    title: name.into(),
                    detail: "File category".into(),
                    value: bytes(n),
                    bar: n as f32 / s.total as f32,
                    ..Default::default()
                })
            }
        }
        for (name, heap) in [("Folder", s.folders), ("File", s.files)] {
            for Reverse((n, p)) in heap.into_sorted_vec() {
                let mut row = Row::file(
                    format!(
                        "{name}  ·  {}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    &p,
                    n,
                );
                row.bar = n as f32 / s.total.max(1) as f32;
                rows.push(row);
            }
        }
        format!(
            "{} files · {} logical size · largest folders and files",
            s.count,
            bytes(s.total)
        )
    };
    if rows.len() == 500 {
        summary.push_str(" · first 500 results")
    }
    if s.skipped > 0 {
        summary.push_str(&format!(" · {} skipped", s.skipped))
    }
    if s.limited {
        summary.push_str(" · scan limit reached, choose a smaller folder")
    }
    Report { summary, rows }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verifies_both_files_against_original_without_deleting() {
        let dir = tempfile::tempdir().unwrap();
        let selected = dir.path().join("a");
        let retained = dir.path().join("b");
        fs::write(&selected, b"same").unwrap();
        fs::write(&retained, b"same").unwrap();
        let stop = AtomicBool::new(false);
        let report = scan(dir.path(), true, &stop);
        let mut choice = Selection {
            selected,
            retained,
            key: report.rows[0].key.clone(),
        };
        assert_eq!(choice.key.len(), 64);
        assert!(choice.verified(&stop).is_some());
        fs::write(&choice.selected, b"diff").unwrap();
        assert!(choice.verified(&stop).is_none());
        fs::write(&choice.retained, b"diff").unwrap();
        assert!(choice.verified(&stop).is_none());
        choice.retained = choice.selected.clone();
        assert!(choice.verified(&stop).is_none());
    }
    #[test]
    fn ranks_subfolders_and_checks_equal_sizes_by_content() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        fs::create_dir(base.join("large")).unwrap();
        for (name, data) in [
            ("large/a.mp4", "same"),
            ("b", "same"),
            ("c", "diff"),
            ("large/d", "111111"),
            ("e", ""),
        ] {
            fs::write(base.join(name), data).unwrap();
        }
        let stop = AtomicBool::new(false);
        let storage = scan(base, false, &stop);
        assert!(storage.summary.contains("18 B"));
        assert!(
            storage
                .rows
                .iter()
                .any(|r| r.title.starts_with("Folder") && r.value == "10 B")
        );
        let dup = scan(base, true, &stop);
        assert_eq!(dup.rows.len(), 2);
        assert!(dup.summary.contains("4 B"));
        stop.store(true, Ordering::Relaxed);
        assert!(scan(base, true, &stop).rows.is_empty());
    }
}
