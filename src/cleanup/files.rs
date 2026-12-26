use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io,
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};
use windows_sys::Win32::{
    Storage::FileSystem::*,
    System::{
        Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        SystemInformation::GetWindowsDirectoryW,
        WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
    },
    UI::Shell::{
        SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO,
        SHQueryRecycleBinW,
    },
};

const MAX_ENTRIES: usize = 50_000;
const MAX_FILES: usize = 8192;
const MAX_PATH_BYTES: usize = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
const SKIP: u32 = FILE_ATTRIBUTE_REPARSE_POINT
    | FILE_ATTRIBUTE_OFFLINE
    | FILE_ATTRIBUTE_RECALL_ON_OPEN
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
    | FILE_ATTRIBUTE_SYSTEM
    | FILE_ATTRIBUTE_READONLY;

fn root(letter: u8) -> [u16; 4] {
    [letter as u16, 58, 92, 0]
}
pub(super) fn drives() -> Vec<u8> {
    let mask = unsafe { GetLogicalDrives() };
    let mut drives: Vec<_> = (b'A'..=b'Z')
        .filter(|d| {
            mask & (1 << (d - b'A')) != 0
                && matches!(
                    unsafe { GetDriveTypeW(root(*d).as_ptr()) },
                    DRIVE_FIXED | DRIVE_REMOVABLE
                )
        })
        .collect();
    drives.sort_by_key(|&d| d != b'C');
    drives
}

fn volume(drive: u8) -> Option<u32> {
    if !drive.is_ascii_uppercase() {
        return None;
    }
    let mut serial = 0;
    let path = root(drive);
    if !matches!(
        unsafe { GetDriveTypeW(path.as_ptr()) },
        DRIVE_FIXED | DRIVE_REMOVABLE
    ) {
        return None;
    }
    (unsafe {
        GetVolumeInformationW(
            path.as_ptr(),
            null_mut(),
            0,
            &mut serial,
            null_mut(),
            null_mut(),
            null_mut(),
            0,
        )
    } != 0)
        .then_some(serial)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Temp,
    WindowsTemp,
    Dumps,
    Reports,
    Shaders,
    Bin,
}

impl Kind {
    pub fn minimal(self) -> bool {
        matches!(self, Self::Temp | Self::WindowsTemp)
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Temp => "Temporary files",
            Self::WindowsTemp => "Windows temporary files",
            Self::Dumps => "Application crash dumps",
            Self::Reports => "Archived error reports",
            Self::Shaders => "DirectX shader cache",
            Self::Bin => "Recycle Bin",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::Temp => "Temporary files and logs in your Temp folder older than 7 days.",
            Self::WindowsTemp => "Accessible Windows Temp files and logs older than 14 days.",
            Self::Dumps => "Local application dumps older than 30 days.",
            Self::Reports => "Windows error report archives older than 30 days.",
            Self::Shaders => "Shaders unchanged for 14 days may need to be rebuilt by games.",
            Self::Bin => "Permanently empty your entire Recycle Bin on this drive.",
        }
    }
    fn days(self) -> u64 {
        match self {
            Self::Temp => 7,
            Self::WindowsTemp | Self::Shaders => 14,
            _ => 30,
        }
    }
    fn accepts(self, path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        let one_of = |allowed: &[&str]| allowed.iter().any(|e| ext.eq_ignore_ascii_case(e));
        match self {
            Self::Temp | Self::WindowsTemp => one_of(&["tmp", "temp", "log", "etl"]),
            Self::Dumps => one_of(&["dmp", "mdmp", "hdmp"]),
            Self::Reports => one_of(&["wer", "dmp", "mdmp", "hdmp", "cab", "xml", "txt"]),
            Self::Shaders => true,
            Self::Bin => false,
        }
    }
}

#[derive(Clone)]
pub(super) struct Operation {
    pub kind: Kind,
    pub selected: bool,
    folder: Option<PathBuf>,
}

pub(super) fn operations(letter: u8) -> Vec<Operation> {
    let mut result = vec![];
    let mut add = |kind: Kind, folder: PathBuf| {
        if folder.is_absolute()
            && folder
                .as_os_str()
                .as_encoded_bytes()
                .first()
                .is_some_and(|b| b.to_ascii_uppercase() == letter)
        {
            result.push(Operation {
                kind,
                selected: kind.minimal(),
                folder: Some(folder),
            });
        }
    };
    if let Some(d) = directories::BaseDirs::new() {
        let base = d.data_local_dir();
        add(Kind::Temp, base.join("Temp"));
        add(Kind::Dumps, base.join("CrashDumps"));
        add(
            Kind::Reports,
            base.join(r"Microsoft\Windows\WER\ReportArchive"),
        );
        add(Kind::Shaders, base.join("D3DSCache"));
    }
    let mut path = [0u16; 512];
    let n = unsafe { GetWindowsDirectoryW(path.as_mut_ptr(), path.len() as u32) } as usize;
    if n > 0 && n < path.len() {
        add(
            Kind::WindowsTemp,
            PathBuf::from(OsString::from_wide(&path[..n])).join("Temp"),
        );
    }
    result.sort_by_key(|op| !op.kind.minimal());
    result.push(Operation {
        kind: Kind::Bin,
        selected: false,
        folder: None,
    });
    result
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Count {
    pub items: u64,
    pub bytes: u64,
}
impl Count {
    pub fn add(&mut self, other: Self) {
        self.bytes = self.bytes.saturating_add(other.bytes);
        self.items += other.items;
    }
}

struct Apartment(bool);
impl Apartment {
    fn new() -> Self {
        Self(unsafe { CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32) } >= 0)
    }
    fn bin(&self, letter: u8) -> Option<Count> {
        if !self.0 {
            return None;
        }
        let mut info = SHQUERYRBINFO {
            cbSize: size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        if unsafe { SHQueryRecycleBinW(root(letter).as_ptr(), &mut info) } != 0 {
            return None;
        }
        Some(Count {
            items: info.i64NumItems.try_into().ok()?,
            bytes: info.i64Size.try_into().ok()?,
        })
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

#[derive(PartialEq, Eq)]
struct Identity {
    volume: u32,
    id: u64,
    bytes: u64,
    modified: u64,
    created: u64,
}
struct Candidate {
    path: PathBuf,
    identity: Identity,
}

fn open_checked(path: &Path, remove: bool) -> Option<(File, Identity)> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | if remove { DELETE } else { 0 })
        .share_mode(if remove {
            0
        } else {
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let h = file.as_raw_handle();
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(h, &mut info) } == 0
        || info.nNumberOfLinks != 1
        || info.dwFileAttributes & (SKIP | FILE_ATTRIBUTE_DIRECTORY) != 0
    {
        return None;
    }
    // Opening the last component without following links is insufficient if
    // an ancestor was replaced by a junction. Check the final handle path too.
    let mut buf = [0u16; 1024];
    let n = unsafe {
        GetFinalPathNameByHandleW(
            h,
            buf.as_mut_ptr(),
            buf.len() as u32,
            FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
        )
    } as usize;
    if n <= 4 || n >= buf.len() || buf[..4] != [92, 92, 63, 92] {
        return None;
    }
    let resolved = PathBuf::from(OsString::from_wide(&buf[4..n]));
    if resolved != path {
        return None;
    }
    let pair = |hi: u32, lo: u32| (u64::from(hi) << 32) | u64::from(lo);
    let time =
        |t: windows_sys::Win32::Foundation::FILETIME| pair(t.dwHighDateTime, t.dwLowDateTime);
    Some((
        file,
        Identity {
            volume: info.dwVolumeSerialNumber,
            id: pair(info.nFileIndexHigh, info.nFileIndexLow),
            bytes: pair(info.nFileSizeHigh, info.nFileSizeLow),
            modified: time(info.ftLastWriteTime),
            created: time(info.ftCreationTime),
        },
    ))
}

fn remove_file(item: &Candidate) -> bool {
    let Some((file, current)) = open_checked(&item.path, true) else {
        return false;
    };
    if item.identity != current {
        return false;
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        ) != 0
    }
}

pub(super) struct Plan {
    letter: u8,
    serial: u32,
    files: Vec<Candidate>,
    bin: Option<Count>,
    pub rows: Vec<Option<Count>>,
    pub total: Count,
    pub incomplete: bool,
    entries: usize,
    path_bytes: usize,
}

impl Plan {
    fn full(&self) -> bool {
        self.entries >= MAX_ENTRIES
            || self.files.len() >= MAX_FILES
            || self.path_bytes >= MAX_PATH_BYTES
    }
    fn visit(
        &mut self,
        dir: &Path,
        kind: Kind,
        depth: usize,
        count: &mut Count,
        stop: &AtomicBool,
    ) {
        if depth > MAX_DEPTH || self.full() {
            self.incomplete = true;
            return;
        }
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => {
                self.incomplete |= e.kind() != io::ErrorKind::NotFound;
                return;
            }
        };
        for entry in entries {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            if self.full() {
                self.incomplete = true;
                break;
            }
            self.entries += 1;
            let Ok(entry) = entry else {
                self.incomplete = true;
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                self.incomplete = true;
                continue;
            };
            if meta.file_attributes() & SKIP != 0 {
                continue;
            }
            let path = entry.path();
            if meta.is_dir() {
                self.visit(&path, kind, depth + 1, count, stop);
                continue;
            }
            if !meta.is_file() || !kind.accepts(&path) || !old_enough(&meta, kind) {
                continue;
            }
            let Some((file, identity)) = open_checked(&path, false) else {
                self.incomplete = true;
                continue;
            };
            if identity.volume != self.serial
                || !file.metadata().is_ok_and(|m| old_enough(&m, kind))
            {
                continue;
            }
            self.path_bytes += path.as_os_str().len();
            count.add(Count {
                items: 1,
                bytes: identity.bytes,
            });
            self.files.push(Candidate { path, identity });
        }
    }

    pub fn scan(letter: u8, ops: &[Operation], stop: &AtomicBool) -> Option<Self> {
        let mut plan = Self {
            letter,
            serial: volume(letter)?,
            files: vec![],
            bin: None,
            rows: vec![],
            total: Count::default(),
            incomplete: false,
            entries: 0,
            path_bytes: 0,
        };
        for op in ops {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            if !op.selected {
                plan.rows.push(None);
                continue;
            }
            let mut count = Count::default();
            if let Some(dir) = &op.folder {
                if dir.ancestors().any(|path| {
                    fs::symlink_metadata(path)
                        .is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
                }) {
                    plan.incomplete = true;
                    plan.rows.push(None);
                    continue;
                }
                plan.visit(dir, op.kind, 0, &mut count, stop);
            } else {
                plan.bin = Apartment::new().bin(letter);
                let Some(bin) = plan.bin else {
                    plan.incomplete = true;
                    plan.rows.push(None);
                    continue;
                };
                count = bin;
            }
            plan.rows.push(Some(count));
            plan.total.add(count);
        }
        Some(plan)
    }

    pub fn execute(self, stop: &AtomicBool) -> Count {
        let mut removed = Count::default();
        if volume(self.letter) != Some(self.serial) {
            return removed;
        }
        for candidate in self.files {
            if stop.load(Ordering::Relaxed) {
                return removed;
            }
            if remove_file(&candidate) {
                removed.add(Count {
                    items: 1,
                    bytes: candidate.identity.bytes,
                });
            }
        }
        if let Some(bin) = self.bin.filter(|b| b.items > 0) {
            let shell = Apartment::new();
            // The shell API empties a whole drive. Decline a changed inventory.
            if volume(self.letter) == Some(self.serial)
                && shell.bin(self.letter) == Some(bin)
                && !stop.load(Ordering::Relaxed)
                && unsafe {
                    SHEmptyRecycleBinW(
                        null_mut(),
                        root(self.letter).as_ptr(),
                        SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
                    )
                } == 0
                && shell.bin(self.letter) == Some(Count::default())
            {
                removed.add(bin)
            }
        }
        removed
    }
}

fn old_enough(meta: &fs::Metadata, kind: Kind) -> bool {
    meta.modified()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age >= Duration::from_secs(86400 * kind.days()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleanup_uses_only_the_reviewed_files_on_the_same_volume() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().canonicalize().unwrap();
        let plain = PathBuf::from(folder.to_string_lossy().trim_start_matches(r"\\?\"));
        let drive = plain.to_str().unwrap().as_bytes()[0].to_ascii_uppercase();
        let op = Operation {
            kind: Kind::Temp,
            folder: Some(plain.clone()),
            selected: true,
        };
        let old = SystemTime::now() - Duration::from_secs(86400 * 20);
        for name in ["remove.tmp", "keep.txt", "modified.tmp", "busy.tmp"] {
            let file = File::create(plain.join(name)).unwrap();
            file.set_modified(old).unwrap();
        }
        fs::write(plain.join("recent.tmp"), b"new").unwrap();
        let stop = AtomicBool::new(false);
        let plan = Plan::scan(drive, &[op], &stop).unwrap();
        assert_eq!(plan.total.items, 3);
        fs::write(plain.join("modified.tmp"), b"changed").unwrap();
        fs::write(plain.join("late.tmp"), b"after scan").unwrap();
        let _lock = File::open(plain.join("busy.tmp")).unwrap();
        assert_eq!(plan.execute(&stop).items, 1);
        assert!(!plain.join("remove.tmp").exists());
        assert_eq!(fs::read_dir(&plain).unwrap().count(), 5);
    }

    #[test]
    #[ignore = "requires permission to create Windows hard links"]
    fn hard_links_are_never_candidates() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sample.tmp");
        fs::write(&file, b"keep").unwrap();
        assert!(open_checked(&file, false).is_some());
        fs::hard_link(&file, dir.path().join("alias.tmp")).unwrap();
        assert!(open_checked(&file, false).is_none());
        assert!(open_checked(&file, true).is_none());
    }
}
