mod leftovers;
use super::{Report, Row, confirm};
pub(super) use leftovers::Review;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Storage::FileSystem::GetDriveTypeW,
    System::{Registry::*, WindowsProgramming::DRIVE_FIXED},
    UI::Shell::{CommandLineToArgvW, ShellExecuteW},
};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const OFF: &str = r"Software\RockyKit\StartupDisabled";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn text(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
impl Key {
    fn open(root: HKEY, path: &str) -> Option<Self> {
        let mut key = null_mut();
        (unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut key) } == 0)
            .then(|| Self(key))
    }
    fn name(&self, i: u32, subkey: bool) -> Option<String> {
        let mut buf = [0; 1024];
        let mut n = buf.len() as u32;
        let result = unsafe {
            if subkey {
                RegEnumKeyExW(
                    self.0,
                    i,
                    buf.as_mut_ptr(),
                    &mut n,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            } else {
                RegEnumValueW(
                    self.0,
                    i,
                    buf.as_mut_ptr(),
                    &mut n,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            }
        };
        (result == 0).then(|| text(&buf[..n as usize]))
    }
    fn string(&self, name: &str) -> Option<(String, u32)> {
        let mut buf = [0u16; 8192];
        let mut len = size_of_val(&buf) as u32;
        let mut ty = 0;
        if unsafe {
            RegGetValueW(
                self.0,
                null(),
                wide(name).as_ptr(),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
                &mut ty,
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        } != 0
        {
            return None;
        }
        Some((text(&buf[..len as usize / 2]), ty))
    }
    fn read(&self, name: &str) -> String {
        self.string(name).map(|x| x.0).unwrap_or_default()
    }
}
// Only probe unambiguous local executable paths. Launchers, bare file
// names and commands containing variables may resolve differently at logon.
fn startup_executable(command: &str) -> Option<&Path> {
    let command = command.trim_start();
    let exe = if let Some(quoted) = command.strip_prefix('"') {
        quoted.split_once('"')?.0
    } else {
        command.split_whitespace().next()?
    };
    let path = Path::new(exe);
    (path.is_absolute()
        && !exe.starts_with(['\\', '/'])
        && !exe.contains(['%', '"'])
        && path.extension()?.eq_ignore_ascii_case("exe"))
    .then_some(path)
}
fn on_fixed_drive(path: &Path) -> bool {
    let Some(std::path::Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let std::path::Prefix::Disk(drive) = prefix.kind() else {
        return false;
    };
    let root = [drive as u16, b':' as u16, b'\\' as u16, 0];
    path.is_absolute() && unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
}
fn sort_results(mut rows: Vec<Row>, startup: bool, query: &str) -> Report {
    if startup {
        rows.retain(|r| r.title.to_lowercase().contains(query));
    }
    let flagged = |row: &Row| row.detail.starts_with("Review · ");
    rows.sort_by_cached_key(|r| (!flagged(r), r.title.to_lowercase()));
    let summary = if startup {
        format!(
            "{} entries · {} to review · first 1,000 registrations",
            rows.len(),
            rows.iter().filter(|r| flagged(r)).count()
        )
    } else {
        format!("{} entries · up to 1,000 matches shown", rows.len())
    };
    Report { summary, rows }
}
fn mark_sign_in(rows: &mut [Row], seen: &mut HashMap<u64, usize>, command: &str, missing: bool) {
    let index = rows.len() - 1;
    if missing {
        rows[index].detail = "Review · executable missing".into();
        return;
    }
    let command = command.trim();
    if command.is_empty() {
        return;
    }
    let mut digest = DefaultHasher::new();
    command.hash(&mut digest);
    if let Some(other) = seen.insert(digest.finish(), index) {
        for i in [other, index] {
            rows[i].detail = "Review · duplicate sign-in command".into();
        }
    }
}
pub(super) fn list(startup: bool, filter: &str, stop: &AtomicBool) -> Report {
    let mut rows = Vec::new();
    let mut seen = HashMap::new();
    let query = filter.trim().to_lowercase();
    for (scope, hive, path) in if startup {
        [
            ("User", HKEY_CURRENT_USER, RUN),
            ("Paused", HKEY_CURRENT_USER, OFF),
            ("Machine", HKEY_LOCAL_MACHINE, RUN),
        ]
    } else {
        PACKAGES
    } {
        let Some(parent) = Key::open(hive, path) else {
            continue;
        };
        for i in 0..4096 {
            if stop.load(Ordering::Relaxed) || rows.len() >= 1000 {
                break;
            }
            let Some(name) = parent.name(i, !startup) else {
                break;
            };
            if startup {
                if name.is_empty() {
                    continue;
                }
                let Some((command, _)) = parent.string(&name) else {
                    continue;
                };
                let button = match scope {
                    "User" if name != "RockyKit HDR" => "Disable",
                    "Paused" => "Restore",
                    _ => "Windows",
                };
                rows.push(Row {
                    title: name.clone(),
                    key: name,
                    detail: if scope == "Paused" {
                        "Disabled by RockyKit"
                    } else {
                        "Registered at sign-in"
                    }
                    .into(),
                    value: scope.into(),
                    button: button.into(),
                    ..Default::default()
                });
                if scope != "Paused" {
                    let missing = startup_executable(&command).is_some_and(|p| {
                        on_fixed_drive(p)
                            && std::fs::symlink_metadata(p)
                                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                    });
                    mark_sign_in(&mut rows, &mut seen, &command, missing)
                }
            } else if let Some(k) = Key::open(parent.0, &name) {
                let title = k.read("DisplayName");
                if title.is_empty() || !title.to_lowercase().contains(&query) {
                    continue;
                }
                let detail = format!("{}  {}", k.read("Publisher"), k.read("DisplayVersion"));
                rows.push(Row {
                    title,
                    detail,
                    key: format!("{scope}|{name}"),
                    value: scope.into(),
                    button: "Review".into(),
                    ..Default::default()
                });
            }
        }
    }
    sort_results(rows, startup, &query)
}
pub(super) fn windows(startup: bool) {
    let url = wide(if startup {
        "ms-settings:startupapps"
    } else {
        "ms-settings:appsfeatures"
    });
    unsafe {
        ShellExecuteW(null_mut(), null(), url.as_ptr(), null(), null(), 1);
    }
}
fn move_value(name: &str, restore: bool) -> bool {
    let (from, to) = if restore { (OFF, RUN) } else { (RUN, OFF) };
    let Some(src) = Key::open(HKEY_CURRENT_USER, from) else {
        return false;
    };
    let Some((data, ty)) = src.string(name) else {
        return false;
    };
    if name.is_empty() || name == "RockyKit HDR" || data.is_empty() {
        return false;
    }
    let data = wide(&data);
    let name = wide(name);
    let mut dest = null_mut();
    unsafe {
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(to).as_ptr(),
            0,
            null(),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            null(),
            &mut dest,
            null_mut(),
        ) != 0
        {
            return false;
        }
        let dest = Key(dest);
        if RegQueryValueExW(
            dest.0,
            name.as_ptr(),
            null(),
            null_mut(),
            null_mut(),
            null_mut(),
        ) != 2
        {
            return false;
        }
        if RegSetValueExW(
            dest.0,
            name.as_ptr(),
            0,
            ty,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        ) != 0
        {
            return false;
        }
        if RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(from).as_ptr(), name.as_ptr()) != 0 {
            RegDeleteValueW(dest.0, name.as_ptr());
            return false;
        }
    }
    true
}
pub(super) fn switch(name: &str, action: &str) -> bool {
    if action == "Windows" {
        windows(true);
        return false;
    }
    confirm(
        "Startup Manager",
        &format!("{action} the sign-in entry “{name}”?"),
    ) && move_value(name, action == "Restore")
}
const PACKAGES: [(&str, HKEY, &str); 3] = [
    ("User", HKEY_CURRENT_USER, UNINSTALL),
    ("Machine", HKEY_LOCAL_MACHINE, UNINSTALL),
    (
        "32-bit",
        HKEY_LOCAL_MACHINE,
        r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
];
fn registration(key: &str) -> Option<(HKEY, String)> {
    let (scope, name) = key.split_once('|')?;
    if name.is_empty() || name.contains(['\\', '\0']) {
        return None;
    }
    let (_, hive, base) = PACKAGES.iter().find(|p| p.0 == scope)?;
    Some((*hive, format!(r"{base}\{name}")))
}
fn package(key: &str) -> Option<Key> {
    let (hive, path) = registration(key)?;
    Key::open(hive, &path)
}
fn parse_uninstall(raw: &str) -> Option<(PathBuf, Vec<String>)> {
    if raw.trim().is_empty() || raw.len() > 8192 {
        return None;
    }
    let mut count = 0;
    let parts = unsafe {
        let argv = CommandLineToArgvW(wide(raw.trim()).as_ptr(), &mut count);
        if argv.is_null() {
            return None;
        }
        let mut args = Vec::new();
        for i in 0..count.min(128) {
            let p = *argv.add(i as usize);
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1
            }
            args.push(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
        }
        LocalFree(argv.cast());
        args
    };
    if count > 128 {
        return None;
    }
    let (exe, args) = parts.split_first()?;
    let path = Path::new(exe);
    let name = path.file_name()?.to_str()?.to_lowercase();
    if matches!(name.as_str(), "msiexec" | "msiexec.exe") {
        let start = raw.find('{')?;
        let code = raw.get(start..start + 38)?;
        let valid = code.bytes().enumerate().all(|(i, b)| match i {
            0 => b == b'{',
            37 => b == b'}',
            9 | 14 | 19 | 24 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        });
        if !valid {
            return None;
        }
        return Some((
            PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\msiexec.exe"),
            vec!["/x".into(), code.into()],
        ));
    }
    if !path.is_absolute()
        || exe.starts_with(['\\', '/'])
        || !name.ends_with(".exe")
        || matches!(
            name.as_str(),
            "powershell.exe"
                | "pwsh.exe"
                | "cmd.exe"
                | "rundll32.exe"
                | "wscript.exe"
                | "cscript.exe"
                | "mshta.exe"
                | "regsvr32.exe"
        )
    {
        return None;
    }
    Some((path.to_owned(), args.to_vec()))
}
pub(super) fn uninstall(key: &str) -> Result<std::process::Child, &'static str> {
    let Some(k) = package(key) else {
        return Err("This registration has disappeared.");
    };
    let raw = k.read("UninstallString");
    let Some((path, args)) = parse_uninstall(&raw).filter(|(p, _)| p.is_file()) else {
        return Err(
            "Use Windows Apps for this entry. There is no supported direct uninstall command.",
        );
    };
    if !confirm(
        "Uninstall application",
        &format!(
            "Launch the registered uninstaller for {}?\n\n{}\n{}",
            k.read("DisplayName"),
            path.display(),
            args.join(" ")
        ),
    ) {
        return Err("Cancelled.");
    }
    Command::new(path).args(args).spawn().map_err(|_|"Could not start this uninstaller. Use Windows Apps if administrator rights are needed.")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sign_in_review_sorts_evidence_first_without_arguments() {
        assert_eq!(
            startup_executable(r#""D:\My App\helper.exe" --private"#),
            Some(Path::new(r"D:\My App\helper.exe"))
        );
        for exe in [
            r"helper.exe --tray",
            r"\\server\share\helper.exe",
            r"%APPDATA%\helper.exe",
            r"C:\My App\helper.exe",
        ] {
            assert!(startup_executable(exe).is_none())
        }
        let mut rows = vec![];
        let mut seen = HashMap::new();
        for (name, cmd, missing) in [
            ("Alpha", "ok", false),
            ("One", "helper --private", false),
            ("Two", "helper --private", false),
            ("Zulu", "missing", true),
        ] {
            rows.push(Row {
                title: name.into(),
                ..Default::default()
            });
            mark_sign_in(&mut rows, &mut seen, cmd, missing);
        }
        let report = sort_results(rows, true, "");
        assert_eq!(report.rows.last().unwrap().title, "Alpha");
        assert!(report.rows[0].detail.contains("duplicate"));
        assert!(report.rows[2].detail.contains("missing"));
        assert!(report.rows.iter().all(|r| !r.detail.contains("private")));
    }
    #[test]
    fn validates_without_running_commands() {
        assert!(parse_uninstall(r#"cmd /c start"#).is_none());
        assert!(parse_uninstall(r#"msiexec /i{bad}"#).is_none());
        assert_eq!(
            parse_uninstall(r#"MsiExec.exe /I{12345678-1234-1234-1234-123456789abc}"#)
                .unwrap()
                .1[0],
            "/x"
        );
        assert_eq!(
            parse_uninstall(r#""C:\My App\remove.exe" "a b""#)
                .unwrap()
                .1,
            ["a b"]
        );
    }
}
