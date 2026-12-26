//! Transient, per-registration review. Only native snapshots authorize removal.
mod locations;
mod registry;
use super::{Key, PACKAGES, Report, Row, confirm, on_fixed_drive, package, registration, wide};
use crate::{Workbench, utility::storage};
use locations::Location;
use slint::Model;
use std::{
    fs::{self, File, OpenOptions},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    process::Child,
    ptr::null_mut,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_PATH_NOT_FOUND, WAIT_OBJECT_0,
        WAIT_TIMEOUT,
    },
    Storage::FileSystem::*,
    System::{Registry::*, Threading::WaitForSingleObject},
};

const LIMIT: usize = 512;
const DEPTH: u8 = 8;
const MAX_PATH: usize = 1024;
const MARKER: &str = "leftover";

#[derive(Clone, Default)]
struct App {
    key: String,
    title: String,
    publisher: String,
    install: PathBuf,
    hints: Vec<PathBuf>,
    extra: Option<PathBuf>,
}
fn segment(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 160
        && name.trim() == name
        && !name.ends_with('.')
        && !name
            .chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|~"#.contains(c))
        && !matches!(
            name.split('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "con" | "aux" | "prn" | "nul" | "com1" | "lpt1"
        )
}
fn product(name: &str) -> bool {
    segment(name)
        && !name.starts_with(['.', '$'])
        && name.chars().count() >= 3
        && !matches!(
            name.to_ascii_lowercase().as_str(),
            "software"
                | "classes"
                | "microsoft"
                | "windows"
                | "windowsapps"
                | "packages"
                | "wow6432node"
                | "clients"
                | "policies"
                | "registeredapplications"
                | "internet explorer"
                | "explorer"
                | "services"
                | "drivers"
                | "system"
                | "system32"
                | "rockykit"
                | "common files"
                | "common"
                | "programs"
                | "program files"
                | "program files (x86)"
                | "apps"
                | "games"
                | "tools"
                | "profiles"
                | "libraries"
                | "programdata"
                | "appdata"
                | "local"
                | "roaming"
                | "users"
                | "public"
                | "default"
                | "desktop"
                | "downloads"
                | "documents"
                | "temp"
                | "tmp"
                | "cache"
                | "logs"
                | "data"
                | "shared"
                | "application data"
                | "startup"
                | "start menu"
                | "vendor"
                | "packages.old"
        )
}
impl App {
    fn from_key(key: &str, k: &Key) -> Self {
        let mut app = Self {
            key: key.into(),
            title: k.read("DisplayName").trim().into(),
            publisher: k.read("Publisher").trim().into(),
            install: PathBuf::from(k.read("InstallLocation").trim().trim_matches('"')),
            ..Default::default()
        };
        app.capture(k);
        app
    }
    fn registered(&self) -> Option<bool> {
        let (hive, path) = registration(&self.key)?;
        let mut key = null_mut();
        match unsafe { RegOpenKeyExW(hive, wide(&path).as_ptr(), 0, KEY_READ, &mut key) } {
            0 => {
                drop(Key(key));
                Some(true)
            }
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Some(false),
            _ => None,
        }
    }
    fn details(&self) -> Report {
        let Some(k) = package(&self.key) else {
            return Report::message("Registration unavailable. Scan again after uninstalling.");
        };
        if k.read("DisplayName").trim() != self.title || self.title.is_empty() {
            return Report::message("This registration changed. Refresh the list.");
        }
        Report {
            summary: format!(
                "{} · When the uninstaller exits, RockyKit will check for leftovers.",
                self.title
            ),
            rows: vec![Row {
                title: self.title.clone(),
                detail: if self.install.as_os_str().is_empty() {
                    self.publisher.clone()
                } else {
                    self.install.to_string_lossy().into_owned()
                },
                button: "Uninstall…".into(),
                key: self.key.clone(),
                ..Default::default()
            }],
        }
    }
    // Require positive evidence of removal. A denied read is never proof.
    fn eligible(
        &self,
        stop: &AtomicBool,
        limited: &mut bool,
    ) -> Result<Vec<Location>, &'static str> {
        if self.registered() != Some(false) {
            return Err(
                "Registration still present or unavailable. Finish uninstalling and scan again.",
            );
        }
        if !product(&self.title) {
            return Err("The application name is too broad for automatic cleanup.");
        }
        let denied = "Could not rule out a shared installation. No changes made.";
        let mut roots = self.locations(stop, limited);
        for (_, hive, base) in PACKAGES {
            let mut raw = null_mut();
            match unsafe { RegOpenKeyExW(hive, wide(base).as_ptr(), 0, KEY_READ, &mut raw) } {
                0 => {}
                ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => continue,
                _ => return Err(denied),
            }
            let parent = Key(raw);
            let mut done = false;
            for i in 0..4096 {
                if stop.load(Ordering::Relaxed) {
                    return Err("Cancelled.");
                }
                let mut buf = [0; 256];
                let mut n = buf.len() as u32;
                match unsafe {
                    RegEnumKeyExW(
                        parent.0,
                        i,
                        buf.as_mut_ptr(),
                        &mut n,
                        std::ptr::null(),
                        null_mut(),
                        null_mut(),
                        null_mut(),
                    )
                } {
                    ERROR_NO_MORE_ITEMS => {
                        done = true;
                        break;
                    }
                    0 => {}
                    _ => return Err(denied),
                }
                let name = String::from_utf16(&buf[..n as usize]).map_err(|_| denied)?;
                let k = Key::open(parent.0, &name).ok_or(denied)?;
                let location = k.read("InstallLocation");
                let location = location
                    .trim()
                    .trim_matches('"')
                    .trim_end_matches(['\\', '/']);
                if k.read("DisplayName")
                    .trim()
                    .eq_ignore_ascii_case(&self.title)
                    || k.read("Publisher").trim().eq_ignore_ascii_case(&self.title)
                    || (!self.install.as_os_str().is_empty()
                        && location.eq_ignore_ascii_case(
                            self.install.to_string_lossy().trim_end_matches(['\\', '/']),
                        ))
                {
                    return Err(
                        "Another registration uses this name or install folder. Cleanup is unavailable.",
                    );
                }
                if !location.is_empty() && !roots.is_empty() {
                    let other = location.replace('/', "\\");
                    let before = roots.len();
                    roots.retain(|root| !root.overlaps(Path::new(&other)));
                    *limited |= before != roots.len();
                }
            }
            if !done {
                return Err(denied);
            }
        }
        Ok(roots)
    }
    fn relative_names(&self) -> Vec<PathBuf> {
        let mut names = vec![PathBuf::from(&self.title)];
        if product(&self.publisher) && !self.publisher.eq_ignore_ascii_case(&self.title) {
            names.push(Path::new(&self.publisher).join(&self.title));
        }
        names
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    volume: u32,
    index: u64,
    created: u64,
    modified: u64,
    size: u64,
    dir: bool,
}
fn stamp(file: &File) -> Option<Stamp> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return None;
    }
    let meta = file.metadata().ok()?;
    let index = (info.nFileIndexHigh as u64) << 32 | info.nFileIndexLow as u64;
    if index == 0
        || meta.file_attributes()
            & (storage::SKIP
                | FILE_ATTRIBUTE_SYSTEM
                | FILE_ATTRIBUTE_READONLY
                | FILE_ATTRIBUTE_HIDDEN)
            != 0
        || !meta.is_dir() && (!meta.is_file() || info.nNumberOfLinks != 1)
    {
        return None;
    }
    Some(Stamp {
        volume: info.dwVolumeSerialNumber,
        index,
        created: meta.creation_time(),
        modified: if meta.is_dir() {
            0
        } else {
            meta.last_write_time()
        },
        size: if meta.is_dir() { 0 } else { meta.len() },
        dir: meta.is_dir(),
    })
}
fn local(path: &Path) -> bool {
    on_fixed_drive(path)
        && path.to_str().is_some_and(|s| {
            s.len() <= MAX_PATH && s.get(3..).is_some_and(|rest| rest.split('\\').all(segment))
        })
        && path
            .ancestors()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .all(|part| {
                fs::symlink_metadata(part).is_ok_and(|m| m.file_attributes() & storage::SKIP == 0)
            })
}
fn open_entry(path: &Path, access: u32) -> Option<File> {
    if !local(path) {
        return None;
    }
    OpenOptions::new()
        .access_mode(access)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .ok()
}
fn remove_disk(path: &Path, expected: Stamp, stop: &AtomicBool) -> bool {
    if expected.dir {
        let Some(dir) = open_entry(path, DELETE | FILE_READ_ATTRIBUTES) else {
            return false;
        };
        if stamp(&dir) != Some(expected) || stop.load(Ordering::Acquire) {
            return false;
        }
        // Windows rejects nonempty directories. Never delete contents recursively.
        let delete = FILE_DISPOSITION_INFO { DeleteFile: true };
        unsafe {
            SetFileInformationByHandle(
                dir.as_raw_handle(),
                FileDispositionInfo,
                (&raw const delete).cast(),
                size_of_val(&delete) as u32,
            ) != 0
        }
    } else {
        if !storage::recycle::local_file(path) {
            return false;
        }
        let Some(file) = storage::ordinary(path, FILE_SHARE_READ | FILE_SHARE_DELETE) else {
            return false;
        };
        stamp(&file) == Some(expected) && storage::recycle::one(path, &file, stop).is_ok()
    }
}

enum Target {
    Disk(PathBuf, Stamp, &'static str),
    Registry(registry::Entry),
}
struct Candidate {
    depth: u8,
    target: Target,
}
impl Candidate {
    fn still_matched(&self, roots: &[Location]) -> bool {
        match &self.target {
            Target::Disk(path, ..) => roots.iter().any(|root| locations::below(path, &root.path)),
            Target::Registry(_) => true, // Entry::remove reopens the original key and checks its value.
        }
    }
    fn row(&self) -> Row {
        let (kind, title, detail, value) = match &self.target {
            Target::Disk(path, s, why) => (
                if s.dir { "Folder" } else { "File" },
                format!(
                    "{}  ·  {why}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
                path.to_string_lossy().into_owned(),
                if s.dir {
                    String::new()
                } else {
                    storage::bytes(s.size)
                },
            ),
            Target::Registry(entry) => entry.labels(),
        };
        Row {
            title: format!("{}{} · {title}", "  ".repeat(self.depth as usize), kind),
            detail,
            value,
            button: "Details".into(),
            key: MARKER.into(),
            ..Default::default()
        }
    }
    fn remove(&self, stop: &AtomicBool) -> bool {
        match &self.target {
            Target::Disk(path, stamp, _) => remove_disk(path, *stamp, stop),
            Target::Registry(entry) => entry.remove(),
        }
    }
}

#[derive(Default)]
struct Scan {
    items: Vec<Candidate>,
    visited: usize,
    limited: bool,
    registry_bytes: usize,
}
impl Scan {
    fn room(&mut self, depth: u8, stop: &AtomicBool) -> bool {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        if depth > DEPTH || self.items.len() >= LIMIT || self.visited >= 4096 {
            self.limited = true;
            return false;
        }
        self.visited += 1;
        true
    }
    fn disk(&mut self, path: PathBuf, depth: u8, stop: &AtomicBool, why: &'static str) {
        if !self.room(depth, stop) {
            return;
        }
        let Some(s) = open_entry(&path, FILE_READ_ATTRIBUTES)
            .as_ref()
            .and_then(stamp)
        else {
            return;
        };
        let dir = s.dir.then(|| fs::read_dir(&path));
        self.items.push(Candidate {
            depth,
            target: Target::Disk(path, s, why),
        });
        if let Some(entries) = dir {
            let Ok(entries) = entries else {
                self.limited = true;
                return;
            };
            for entry in entries {
                if self.visited >= 4096
                    || self.items.len() >= LIMIT
                    || depth >= DEPTH
                    || stop.load(Ordering::Relaxed)
                {
                    self.limited = true;
                    break;
                }
                match entry {
                    Ok(entry) => self.disk(entry.path(), depth + 1, stop, why),
                    Err(_) => {
                        self.limited = true;
                        break;
                    }
                }
            }
        }
    }
}

#[derive(Default)]
pub(in crate::utility) struct Review {
    app: Option<App>,
    results: Arc<OnceLock<Vec<Candidate>>>,
}
impl Review {
    pub(in crate::utility) fn open(&mut self, key: &str) -> Report {
        *self = Self::default();
        let Some(k) = package(key) else {
            return Report::message("Registration unavailable. Refresh the list.");
        };
        let app = App::from_key(key, &k);
        let report = app.details();
        self.app = Some(app);
        report
    }
    pub(in crate::utility) fn extra_folder(&mut self, folder: PathBuf) -> bool {
        if let Some(app) = self.app.as_mut() {
            app.extra = Some(folder);
            return true;
        }
        false
    }
    pub(in crate::utility) fn matches(&self, key: &str) -> bool {
        self.app.as_ref().is_some_and(|app| {
            app.key == key
                && package(key).is_some_and(|k| k.read("DisplayName").trim() == app.title)
        })
    }
    pub(in crate::utility) fn toggle(&self, ui: &Workbench, value: &str) {
        let Some(items) = self.results.get() else {
            return;
        };
        let rows = ui.get_util_rows();
        if !showing(&rows, items.len()) {
            return;
        }
        let selected = rows.iter().map(|r| r.selected).collect::<Vec<_>>();
        let mut next = selected.clone();
        if value == "clear" {
            next.fill(false)
        } else if let Ok(index) = value.parse::<usize>() {
            choose(items, &mut next, index);
        }
        for (i, (&old, &new)) in selected.iter().zip(&next).enumerate() {
            if old != new
                && let Some(mut row) = rows.row_data(i)
            {
                row.selected = new;
                rows.set_row_data(i, row);
            }
        }
        ui.set_leftover_selected(next.iter().filter(|v| **v).count() as i32);
    }
    pub(in crate::utility) fn confirm_removal(&self, ui: &Workbench) -> Option<Vec<usize>> {
        let items = self.results.get()?;
        let rows = ui.get_util_rows();
        if !showing(&rows, items.len()) {
            return None;
        }
        let selected: Vec<_> = rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.selected.then_some(i))
            .collect();
        if selected.is_empty() {
            return None;
        }
        let (mut files, mut dirs, mut keys) = (0, 0, 0);
        for &i in &selected {
            match &items[i].target {
                Target::Disk(_, s, _) if s.dir => dirs += 1,
                Target::Disk(..) => files += 1,
                Target::Registry(_) => keys += 1,
            }
        }
        let title = &self.app.as_ref()?.title;
        confirm("Remove selected leftovers",&format!(
            "Remove the selected items for {title}?\n\nRecycle {files} files.\n\
             Permanently remove {dirs} empty folders and {keys} registry entries.\n\n\
             These may include shared settings or personal data. Changed files and nonempty containers will be skipped."
        )).then_some(selected)
    }
    pub(in crate::utility) fn job(
        &mut self,
        mut child: Option<Child>,
        selected: Vec<usize>,
    ) -> impl FnOnce(&Arc<AtomicBool>) -> Report + Send + 'static + use<> {
        let app = self.app.clone();
        let out = Arc::new(OnceLock::new());
        let previous = std::mem::replace(&mut self.results, out.clone());
        move |stop| {
            let Some(app) = app else {
                return Report::message("Choose Review beside an application first.");
            };
            if let Some(child) = child.as_mut() {
                // A cancelled review drops our handle, never terminates the vendor process.
                while !stop.load(Ordering::Relaxed) {
                    match unsafe { WaitForSingleObject(child.as_raw_handle(), 500) } {
                        WAIT_OBJECT_0 => break,
                        WAIT_TIMEOUT => continue,
                        _ => {
                            return Report::message(
                                "Could not wait for the uninstaller. Scan again when it closes.",
                            );
                        }
                    }
                }
            }
            if stop.load(Ordering::Relaxed) {
                return Report::message("Cancelled.");
            }
            if app.registered() == Some(true) {
                let mut report = app.details();
                report.summary = "Still registered. Finish uninstalling, then scan again.".into();
                return report;
            }
            let mut limited = false;
            let roots = match app.eligible(stop, &mut limited) {
                Ok(roots) => roots,
                Err(reason) => return Report::message(reason),
            };
            let mut prefix = String::new();
            if !selected.is_empty() {
                let Some(items) = previous.get() else {
                    return Report::message("Scan again before removing items.");
                };
                let mut removed = 0;
                // Children precede their parent during removal. Never delete unlisted contents.
                for &idx in selected.iter().rev() {
                    if stop.load(Ordering::Acquire) || app.registered() != Some(false) {
                        break;
                    }
                    if let Some(item) = items.get(idx)
                        && item.still_matched(&roots)
                        && item.remove(stop)
                    {
                        removed += 1;
                    }
                }
                prefix = format!(
                    "{removed} removed · {} skipped or unconfirmed. ",
                    selected.len() - removed
                );
                if app.registered() != Some(false) {
                    return Report::message(&format!(
                        "{prefix}Registration changed. Refresh the list."
                    ));
                }
            }
            drop(previous);
            let mut scan = Scan {
                limited,
                registry_bytes: 2 << 20,
                ..Default::default()
            };
            // Cap registry results so a large settings tree cannot hide all file results.
            for path in app.relative_names() {
                let Some(name) = path.to_str() else {
                    continue;
                };
                for root in registry::Root::ALL {
                    scan.registry(root, &format!(r"{}\{name}", root.base()), 0, stop);
                }
            }
            for root in roots {
                scan.disk(root.path, 0, stop, root.why);
            }
            let partial = if scan.limited { " · partial scan" } else { "" };
            let summary = format!(
                "{prefix}{} · {} possible leftovers{partial}. Check carefully for shared data.",
                app.title,
                scan.items.len()
            );
            let rows = scan.items.iter().map(Candidate::row).collect();
            let _ = out.set(scan.items);
            Report { summary, rows }
        }
    }
}

fn showing(rows: &slint::ModelRc<crate::UtilityRow>, len: usize) -> bool {
    rows.row_count() == len && rows.row_data(0).is_some_and(|r| r.key == MARKER)
}
fn choose(items: &[Candidate], picked: &mut [bool], index: usize) {
    if index >= items.len() || items.len() != picked.len() {
        return;
    }
    let select = !picked[index];
    let mut depth = items[index].depth;
    picked[index] = select;
    for i in index + 1..items.len() {
        if items[i].depth <= depth {
            break;
        }
        picked[i] = select;
    }
    if !select {
        for i in (0..index).rev() {
            if items[i].depth < depth {
                picked[i] = false;
                depth = items[i].depth;
            }
            if depth == 0 {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests;
