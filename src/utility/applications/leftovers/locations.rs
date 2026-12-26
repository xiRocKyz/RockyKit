//! Location discovery is scoped to a reviewed product. A reference is a hint,
//! never permission to remove its parent or every file in a shared location.
use super::*;
use std::env;

pub(super) struct Location {
    pub path: PathBuf,
    pub why: &'static str,
}
impl Location {
    pub(super) fn overlaps(&self, other: &Path) -> bool {
        below(&self.path, other) || below(other, &self.path)
    }
}
pub(super) fn below(path: &Path, base: &Path) -> bool {
    let (Some(path), Some(base)) = (path.to_str(), base.to_str()) else {
        return false;
    };
    path.get(..base.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(base))
        && (path.len() == base.len() || path[base.len()..].starts_with('\\'))
}
fn external_allowed(path: &Path) -> bool {
    if !local(path) || path.components().count() < 3 {
        return false;
    }
    for var in [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "PUBLIC",
        "TEMP",
    ] {
        if let Some(root) = env::var_os(var).map(PathBuf::from) {
            if below(&root, path) || (var == "SystemRoot" && below(path, &root)) {
                return false;
            }
            if matches!(var, "ProgramFiles" | "ProgramFiles(x86)")
                && below(path, &root.join("Common Files"))
            {
                return false;
            }
        }
    }
    !path.iter().filter_map(|p| p.to_str()).any(|p| {
        matches!(
            p.to_ascii_lowercase().as_str(),
            "windows"
                | "windowsapps"
                | "system volume information"
                | "winsxs"
                | "system32"
                | "syswow64"
                | "$recycle.bin"
                | "driverstore"
        )
    })
}
fn add(list: &mut Vec<Location>, path: PathBuf, why: &'static str) {
    if list.len() >= 128 || list.iter().any(|item| below(&path, &item.path)) {
        return;
    }
    list.retain(|item| !below(&item.path, &path));
    list.push(Location { path, why });
}
fn hint(raw: &str) -> Option<PathBuf> {
    let raw = raw.trim();
    let raw = if let Some(quoted) = raw.strip_prefix('"') {
        quoted.split_once('"')?.0
    } else {
        raw.rsplit_once(',')
            .filter(|(_, idx)| idx.trim().parse::<i32>().is_ok())
            .map_or(raw, |(path, _)| path)
    };
    if raw.len() > MAX_PATH || raw.starts_with(['\\', '/']) || raw.contains(['%', '\0']) {
        return None;
    }
    let p = PathBuf::from(raw.replace('/', "\\"));
    p.is_absolute().then_some(p)
}
fn same_label(name: &str, title: &str) -> bool {
    name.eq_ignore_ascii_case(title)
        || (name.len() >= 4
            && name
                .bytes()
                .filter(|c| *c != b' ')
                .map(|c| c.to_ascii_lowercase())
                .eq(title
                    .bytes()
                    .filter(|c| *c != b' ')
                    .map(|c| c.to_ascii_lowercase())))
}

impl App {
    pub(super) fn capture(&mut self, k: &Key) {
        if !product(&self.title) {
            return;
        }
        // The uninstaller can remove these before our worker starts. Capture only
        // explicitly named locations, never recent-document lists or arbitrary values.
        self.hints.extend(hint(&k.read("DisplayIcon")));
        if let Some((path, _)) = super::super::parse_uninstall(&k.read("UninstallString")) {
            self.hints.push(path);
        }
        for name in self.relative_names() {
            let Some(name) = name.to_str() else {
                continue;
            };
            for root in registry::Root::ALL {
                if let Some(key) =
                    registry::open(root, &format!(r"{}\{name}", root.base()), KEY_READ)
                {
                    for field in [
                        "InstallPath",
                        "InstallDir",
                        "Path",
                        "Executable",
                        "DataDirectory",
                        "DataPath",
                        "CacheDir",
                        "ConfigPath",
                        "LogPath",
                        "UpdatePath",
                    ] {
                        self.hints.extend(hint(&key.read(field)));
                    }
                }
            }
        }
        for name in [&self.title, self.title.replace(' ', "").as_str()] {
            for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
                if let Some(key) = Key::open(
                    hive,
                    &format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{name}.exe"),
                ) {
                    self.hints.extend(hint(&key.read("")));
                }
            }
        }
        self.hints.sort();
        self.hints.dedup();
        self.hints.truncate(48);
    }
    fn named(&self, path: &Path) -> bool {
        path.file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|name| product(name) && same_label(name, &self.title))
    }
    fn exact_file(&self, path: &Path) -> bool {
        path.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|name| same_label(name, &self.title))
            && path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
                matches!(
                    s.to_ascii_lowercase().as_str(),
                    "ini"
                        | "cfg"
                        | "json"
                        | "log"
                        | "lnk"
                        | "exe"
                        | "dll"
                        | "config"
                        | "dat"
                        | "xml"
                )
            })
    }
    pub(super) fn locations(&self, stop: &AtomicBool, limited: &mut bool) -> Vec<Location> {
        let mut result = Vec::new();
        if !product(&self.title) || stop.load(Ordering::Relaxed) {
            return result;
        }
        let mut version_budget = 96;
        // Product-specific references can point to any fixed local drive.
        for path in std::iter::once(&self.install).chain(&self.hints) {
            if stop.load(Ordering::Relaxed) {
                return result;
            }
            if let Some(parent) = path
                .parent()
                .filter(|p| self.named(p) && external_allowed(p) && p.is_dir())
            {
                add(&mut result, parent.to_owned(), "Referenced app folder");
                continue;
            }
            if !external_allowed(path) {
                continue;
            }
            if self.named(path) && path.is_dir() {
                add(&mut result, path.clone(), "Registered app folder");
            } else if path.is_file()
                && (self.exact_file(path) || self.binary_match(path, &mut version_budget))
            {
                add(&mut result, path.clone(), "App reference");
            }
        }
        let mut bases = Vec::new();
        for var in ["APPDATA", "LOCALAPPDATA", "ProgramData"] {
            let Some(base) = env::var_os(var).map(PathBuf::from) else {
                continue;
            };
            if !on_fixed_drive(&base) {
                continue;
            }
            if var == "LOCALAPPDATA" {
                bases.push((base.join("Programs"), "User installation"));
                if let Some(parent) = base.parent() {
                    bases.push((parent.join("LocalLow"), "LocalLow data"));
                }
            } else {
                bases.push((
                    base.join(r"Microsoft\Windows\Start Menu\Programs"),
                    "Start menu",
                ));
            }
            bases.push((base, "Application data"));
        }
        for name in self.relative_names() {
            for (base, why) in &bases {
                if stop.load(Ordering::Relaxed) {
                    return result;
                }
                let path = base.join(&name);
                if local(&path) && path.is_dir() {
                    add(&mut result, path.clone(), why);
                }
                let extensions: &[&str] = if *why == "Start menu" {
                    &[".lnk"]
                } else {
                    &[".ini", ".cfg", ".json", ".log"]
                };
                for ext in extensions {
                    let mut file = path.clone().into_os_string();
                    file.push(ext);
                    let file = PathBuf::from(file);
                    if local(&file) && file.is_file() {
                        add(&mut result, file, why);
                    }
                }
            }
        }
        for var in ["USERPROFILE", "PUBLIC"] {
            if let Some(base) = env::var_os(var) {
                let link = PathBuf::from(base)
                    .join("Desktop")
                    .join(format!("{}.lnk", self.title));
                if local(&link) && link.is_file() {
                    add(&mut result, link, "Desktop shortcut");
                }
            }
        }
        if let Some(dir) = &self.extra {
            if !external_allowed(dir) || !dir.is_dir() {
                *limited = true;
                return result;
            }
            let mut remaining = 2048;
            self.search(
                dir,
                0,
                &mut result,
                &mut remaining,
                &mut version_budget,
                stop,
            );
            *limited |= remaining == 0;
        }
        *limited |= result.len() >= 128 || version_budget == 0;
        result
    }
    // Additional folders are explicitly chosen. Traverse without following links.
    // Only offer individual matching files, never the folder selected by the user.
    fn search(
        &self,
        dir: &Path,
        depth: u8,
        results: &mut Vec<Location>,
        remaining: &mut usize,
        versions: &mut usize,
        stop: &AtomicBool,
    ) {
        if depth > DEPTH || results.iter().any(|r| below(dir, &r.path)) {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            if *remaining == 0 || results.len() >= 128 || stop.load(Ordering::Relaxed) {
                break;
            }
            *remaining -= 1;
            let Ok(entry) = entry else { continue };
            let Ok(m) = entry.metadata() else { continue };
            if m.file_attributes() & (storage::SKIP | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_HIDDEN)
                != 0
            {
                continue;
            }
            let path = entry.path();
            if m.is_dir() {
                if external_allowed(&path) {
                    self.search(&path, depth + 1, results, remaining, versions, stop);
                }
            } else if m.is_file() && (self.exact_file(&path) || self.binary_match(&path, versions))
            {
                add(results, path, "Matching name or product");
            }
        }
    }
    pub(super) fn binary_match(&self, path: &Path, remaining: &mut usize) -> bool {
        if *remaining == 0
            || !path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("dll")
            })
            || !external_allowed(path)
        {
            return false;
        }
        *remaining -= 1;
        let Some(file) = path.to_str() else {
            return false;
        };
        let file = wide(file);
        let len = unsafe { GetFileVersionInfoSizeW(file.as_ptr(), null_mut()) };
        if !(1..=262144).contains(&len) {
            return false;
        }
        let mut buf = vec![0u32; (len as usize).div_ceil(4)];
        if unsafe { GetFileVersionInfoW(file.as_ptr(), 0, len, buf.as_mut_ptr().cast()) } == 0 {
            return false;
        }
        let query = |key: &str, scale: usize| -> Option<&[u16]> {
            let mut ptr = null_mut();
            let mut count = 0;
            if unsafe {
                VerQueryValueW(
                    buf.as_ptr().cast(),
                    wide(key).as_ptr(),
                    &mut ptr,
                    &mut count,
                )
            } == 0
            {
                return None;
            }
            let units = (count as usize) / scale;
            let offset = (ptr as usize).checked_sub(buf.as_ptr() as usize)?;
            if !offset.is_multiple_of(2) || offset.checked_add(units * 2)? > len as usize {
                return None;
            }
            // Both the translation pairs and text are UTF-16-aligned within buf.
            Some(unsafe { std::slice::from_raw_parts(ptr.cast::<u16>(), units) })
        };
        let Some(translations) = query(r"\VarFileInfo\Translation", 2) else {
            return false;
        };
        for pair in translations.chunks_exact(2).take(4) {
            let read = |field: &str| {
                query(
                    &format!(r"\StringFileInfo\{:04x}{:04x}\{field}", pair[0], pair[1]),
                    1,
                )
                .filter(|s| s.len() <= 256)
                .map(super::super::text)
            };
            if read("ProductName").is_some_and(|name| same_label(name.trim(), &self.title))
                && (self.publisher.is_empty()
                    || read("CompanyName")
                        .is_some_and(|name| name.trim().eq_ignore_ascii_case(&self.publisher)))
            {
                return true;
            }
        }
        false
    }
}
