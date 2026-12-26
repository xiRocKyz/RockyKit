use super::{Report, Row, confirm};
use std::{
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    System::Registry::*,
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
pub(super) fn list(startup: bool, filter: &str, stop: &AtomicBool) -> Report {
    let mut rows = Vec::new();
    let query = filter.trim().to_lowercase();
    for (scope, hive, path) in if startup {
        [
            ("User", HKEY_CURRENT_USER, RUN),
            ("Paused", HKEY_CURRENT_USER, OFF),
            ("Machine", HKEY_LOCAL_MACHINE, RUN),
        ]
    } else {
        [
            ("User", HKEY_CURRENT_USER, UNINSTALL),
            ("Machine", HKEY_LOCAL_MACHINE, UNINSTALL),
            (
                "32-bit",
                HKEY_LOCAL_MACHINE,
                r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            ),
        ]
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
                if name.is_empty()
                    || !name.to_lowercase().contains(&query)
                    || parent.string(&name).is_none()
                {
                    continue;
                }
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
                })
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
    rows.sort_by_cached_key(|r| r.title.to_lowercase());
    Report {
        summary: format!("{} entries · up to 1,000 matches shown", rows.len()),
        rows,
    }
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
fn package(key: &str) -> Option<Key> {
    let (scope, name) = key.split_once('|')?;
    if name.contains('\\') || name.is_empty() {
        return None;
    }
    let base = if scope == "32-bit" {
        r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"
    } else {
        UNINSTALL
    };
    Key::open(
        if scope == "User" {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        },
        &format!(r"{base}\{name}"),
    )
}
pub(super) fn review(key: &str) -> Report {
    let Some(k) = package(key) else {
        return Report::message("This entry is no longer installed. Refresh the list.");
    };
    let title = k.read("DisplayName");
    let mut rows = vec![Row {
        title: title.clone(),
        key: key.into(),
        detail: "Review the registered uninstaller before launching it.".into(),
        button: "Uninstall…".into(),
        ..Default::default()
    }];
    let mut folders = vec![PathBuf::from(k.read("InstallLocation"))];
    if !title.is_empty()
        && !title.contains(['\\', '/', ':'])
        && !matches!(title.as_str(), "." | "..")
    {
        for var in ["LOCALAPPDATA", "APPDATA", "ProgramData"] {
            if let Some(path) = std::env::var_os(var) {
                folders.push(PathBuf::from(path).join(&title))
            }
        }
    }
    for p in folders {
        if p.is_absolute() && !p.starts_with(r"\\") && p.is_dir() {
            rows.push(Row::file("Possible app folder".into(), &p, 0));
        }
    }
    Report{summary:"Check these possible locations again after uninstalling. Other programs may share them. No folders are deleted.".into(),rows}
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
pub(super) fn uninstall(key: &str) -> &'static str {
    let Some(k) = package(key) else {
        return "This registration has disappeared.";
    };
    let raw = k.read("UninstallString");
    let Some((path, args)) = parse_uninstall(&raw).filter(|(p, _)| p.is_file()) else {
        return "Use Windows Apps for this entry. There is no supported direct uninstall command.";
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
        return "Cancelled.";
    }
    if Command::new(path).args(args).spawn().is_ok() {
        "Uninstaller started. Review the suggested folders after it finishes."
    } else {
        "Could not start this uninstaller. Use Windows Apps if administrator rights are needed."
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
