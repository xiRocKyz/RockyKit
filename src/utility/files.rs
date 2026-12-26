use super::{Report, Row};
use std::{
    collections::HashSet,
    fs,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, MoveFileW},
    System::RestartManager::*,
};
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

struct Registration(u32);
impl Drop for Registration {
    fn drop(&mut self) {
        unsafe {
            RmEndSession(self.0);
        }
    }
}
pub(super) fn locks(file: &Path) -> Report {
    let mut handle = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    let name = wide(file);
    unsafe {
        if RmStartSession(&mut handle, 0, key.as_mut_ptr()) != 0 {
            return Report::message("Windows Restart Manager unavailable.");
        }
        let _session = Registration(handle);
        if RmRegisterResources(handle, 1, &name.as_ptr(), 0, null(), 0, null()) != 0 {
            return Report::message("Could not inspect this file.");
        }
        let mut count = 0;
        let mut needed = 0;
        let mut reason = 0;
        RmGetList(handle, &mut needed, &mut count, null_mut(), &mut reason);
        count = needed.clamp(1, 256);
        let mut data = vec![RM_PROCESS_INFO::default(); count as usize];
        if RmGetList(
            handle,
            &mut needed,
            &mut count,
            data.as_mut_ptr(),
            &mut reason,
        ) != 0
        {
            return Report::message("Could not read the process list. Try again.");
        }
        let rows = data
            .into_iter()
            .take(count as usize)
            .map(|p| {
                let name = String::from_utf16_lossy(
                    &p.strAppName[..p.strAppName.iter().position(|&v| v == 0).unwrap_or(256)],
                );
                Row {
                    title: name,
                    detail: "Reported by Windows Restart Manager".into(),
                    value: format!("PID {}", p.Process.dwProcessId),
                    ..Default::default()
                }
            })
            .collect();
        Report {
            summary: format!("{count} reported processes. Windows may omit protected processes."),
            rows,
        }
    }
}

#[derive(PartialEq, Debug)]
struct Rename {
    from: PathBuf,
    to: PathBuf,
    created: u64,
    written: u64,
    size: u64,
}
fn allowed(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !stem.is_empty()
        && !name.ends_with([' ', '.'])
        && name.encode_utf16().count() <= 255
        && !name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !matches!(
            stem.as_str(),
            "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
        )
        && !((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.chars().count() == 4
            && stem.ends_with(|c: char| c.is_numeric()))
}
fn plan(
    files: &[PathBuf],
    pattern: &str,
    find: &str,
    replacement: &str,
) -> Result<Vec<Rename>, &'static str> {
    if files.is_empty() || files.len() > 500 {
        return Err("Choose 1 to 500 files.");
    }
    if pattern.is_empty() || [pattern, find, replacement].iter().any(|s| s.len() > 200) {
        return Err("Enter a pattern and use at most 200 bytes per field.");
    }
    let mut destinations = HashSet::new();
    let mut changes = vec![];
    for (i, p) in files.iter().enumerate() {
        let meta = fs::symlink_metadata(p).map_err(|_| "File unavailable.")?;
        if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("Choose ordinary files only.");
        }
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("Unsupported file name.")?;
        let mut base = if find.is_empty() {
            stem.to_owned()
        } else {
            stem.replace(find, replacement)
        };
        if base.len() > 1024 {
            return Err("Replacement too long.");
        }
        base = pattern
            .replace("{n}", &format!("{:03}", i + 1))
            .replace("{name}", &base);
        if !allowed(&base) {
            return Err("Invalid file name. Check length, punctuation and reserved names.");
        }
        if let Some(ext) = p.extension() {
            base.push('.');
            base.push_str(ext.to_str().ok_or("Unsupported extension.")?)
        }
        if !allowed(&base) {
            return Err("The file name is too long or invalid.");
        }
        let dest = p.with_file_name(base);
        if dest == *p {
            continue;
        }
        if dest.try_exists().unwrap_or(true)
            || !destinations.insert(dest.to_string_lossy().to_lowercase())
        {
            return Err("Name conflict. No files changed. Try adding {n} to the pattern.");
        }
        changes.push(Rename {
            from: p.clone(),
            to: dest,
            created: meta.creation_time(),
            written: meta.last_write_time(),
            size: meta.len(),
        });
    }
    Ok(changes)
}
fn apply(entries: &[Rename]) -> usize {
    let mut done = 0;
    for e in entries {
        let Ok(m) = fs::symlink_metadata(&e.from) else {
            break;
        };
        if !m.is_file()
            || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || (m.creation_time(), m.last_write_time(), m.len()) != (e.created, e.written, e.size)
        {
            break;
        }
        // MoveFileW never replaces an existing destination.
        if unsafe { MoveFileW(wide(&e.from).as_ptr(), wide(&e.to).as_ptr()) } == 0 {
            break;
        }
        done += 1;
    }
    done
}
#[derive(Default)]
pub(super) struct Batch {
    paths: Vec<PathBuf>,
    preview: Vec<Rename>,
    debounce: slint::Timer,
}
impl Batch {
    pub(super) fn take_paths(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.paths)
    }
    pub(super) fn select(&mut self, ui: &crate::Workbench, mut paths: Vec<PathBuf>) {
        if paths.len() > 500 {
            ui.set_util_status("Choose at most 500 files.".into());
            return;
        }
        paths.sort();
        self.paths = paths;
        self.action(ui, "util-rename-preview");
    }
    pub(super) fn edit(&mut self, ui: &crate::Workbench) {
        use slint::ComponentHandle;
        if self.paths.is_empty() {
            return;
        }
        self.preview.clear();
        ui.set_util_rows(Default::default());
        ui.set_util_status("Updating preview…".into());
        let weak = ui.as_weak();
        self.debounce.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(300),
            move || {
                if let Some(ui) = weak.upgrade() {
                    ui.invoke_action("util-rename-preview".into(), "".into());
                }
            },
        );
    }
    pub(super) fn action(&mut self, ui: &crate::Workbench, action: &str) {
        self.debounce.stop();
        if action == "util-pick-batch" {
            let Some(paths) = rfd::FileDialog::new().pick_files() else {
                return;
            };
            return self.select(ui, paths);
        }
        match plan(
            &self.paths,
            &ui.get_util_text(),
            &ui.get_util_find(),
            &ui.get_util_replace(),
        ) {
            Err(e) => {
                self.preview.clear();
                Report::message(e).show(ui)
            }
            Ok(items) if action == "util-rename" && !items.is_empty() && self.preview == items => {
                if super::confirm(
                    "Confirm batch rename",
                    &format!(
                        "Rename {} reviewed files? Existing files will be left alone.",
                        items.len()
                    ),
                ) {
                    let n = apply(&items);
                    Report::message(&format!(
                        "Renamed {n} of {} files. {} unchanged.",
                        items.len(),
                        items.len() - n
                    ))
                    .show(ui);
                    *self = Self::default();
                }
            }
            Ok(items) => {
                let rows = items
                    .iter()
                    .map(|item| Row {
                        title: item
                            .to
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        detail: item.from.to_string_lossy().into_owned(),
                        ..Default::default()
                    })
                    .collect();
                Report {
                    summary: format!(
                        "{} selected · {} changes to review",
                        self.paths.len(),
                        items.len()
                    ),
                    rows,
                }
                .show(ui);
                self.preview = items;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rename_never_overwrites_and_preserves_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        fs::write(&p, b"abc").unwrap();
        let files = [p.clone()];
        for name in ["../abc", "LPT1", "bad:", "NUL.txt", "..", "?", ""] {
            assert!(plan(&files, name, "", "").is_err())
        }
        let changes = plan(&files, "{n}-{name}", "a", "b").unwrap();
        let target = dir.path().join("001-b.txt");
        assert_eq!(changes[0].to, target);
        fs::write(&target, b"keep").unwrap();
        assert_eq!(apply(&changes), 0);
        assert_eq!(fs::read(target).unwrap(), b"keep");
        assert_eq!(apply(&plan(&files, "X-{n}", "", "").unwrap()), 1);
        assert_eq!(fs::read(dir.path().join("X-001.txt")).unwrap(), b"abc");
    }
}
