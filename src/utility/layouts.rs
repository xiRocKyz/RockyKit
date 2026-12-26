use super::{Report, Row};
use crate::hdr::{Preferences, agent};
use serde::{Deserialize, Serialize};
use std::path::Path;
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*,
};

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Layout(Vec<Placement>);
#[derive(Clone, Serialize, Deserialize)]
struct Placement {
    exe: String,
    class: String,
    bounds: [i32; 4],
    max: bool,
}
fn read(w: HWND) -> Option<Placement> {
    unsafe {
        if IsWindowVisible(w) == 0
            || IsIconic(w) != 0
            || !GetWindow(w, GW_OWNER).is_null()
            || GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
        {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let mut buf = [0; 256];
        let len = GetClassNameW(w, buf.as_mut_ptr(), 256) as usize;
        let class = String::from_utf16_lossy(&buf[..len]);
        if matches!(
            class.as_str(),
            "" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "WorkerW" | "Progman"
        ) {
            return None;
        }
        let mut p = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as _,
            ..Default::default()
        };
        if GetWindowPlacement(w, &mut p) == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let path = agent::executable(h);
        CloseHandle(h);
        let exe = Path::new(&path?).file_name()?.to_str()?.to_lowercase();
        let r = p.rcNormalPosition;
        Some(Placement {
            exe,
            class,
            bounds: [r.left, r.top, r.right, r.bottom],
            max: p.showCmd == SW_SHOWMAXIMIZED as u32,
        })
    }
}
type Windows = Vec<(HWND, Placement)>;
unsafe extern "system" fn collect(w: HWND, l: LPARAM) -> i32 {
    let items = unsafe { &mut *(l as *mut Windows) };
    if let Some(p) = read(w) {
        items.push((w, p))
    }
    (items.len() < 48) as _
}
fn current() -> Windows {
    let mut items = Windows::new();
    unsafe {
        EnumWindows(Some(collect), &raw mut items as isize);
    }
    items
}
impl Placement {
    fn matches(&self, p: &Self) -> bool {
        self.exe == p.exe && self.class == p.class
    }
    fn apply(&self, w: HWND) -> bool {
        let [left, top, right, bottom] = self.bounds;
        if !(64..=32768).contains(&right.saturating_sub(left))
            || !(32..=32768).contains(&bottom.saturating_sub(top))
        {
            return false;
        }
        let rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        unsafe {
            if MonitorFromRect(&rect, MONITOR_DEFAULTTONULL).is_null() {
                return false;
            }
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as _,
                flags: WPF_ASYNCWINDOWPLACEMENT,
                showCmd: if self.max {
                    SW_SHOWMAXIMIZED
                } else {
                    SW_SHOWNOACTIVATE
                } as u32,
                rcNormalPosition: rect,
                ..Default::default()
            };
            SetWindowPlacement(w, &p) != 0
        }
    }
}
pub(crate) struct Restore(HWND, Placement);
impl Drop for Restore {
    fn drop(&mut self) {
        if read(self.0).is_some_and(|p| self.1.matches(&p)) {
            self.1.apply(self.0);
        }
    }
}
impl Layout {
    pub(crate) fn place(&self, w: HWND) -> Option<Restore> {
        let old = read(w)?;
        let placement = self.0.iter().find(|p| p.matches(&old))?;
        placement.apply(w).then(|| Restore(w, old))
    }
}
pub(super) fn edit(a: &str, name: &str) -> Report {
    let Some(path) = Preferences::path() else {
        return Report::message("Settings unavailable.");
    };
    let mut prefs = Preferences::load(&path);
    let layouts = &mut prefs.window_layouts;
    let mut summary = "Only visible, non-minimized application windows are included.".to_owned();
    let name = name.trim();
    match a {
        "util-layout-save" | "util-layout-remove" => {
            if name.is_empty() || name.len() > 48 || name.chars().any(char::is_control) {
                return Report::message("Enter a short layout name.");
            }
            if a == "util-layout-save" {
                if layouts.len() >= 8 || layouts.contains_key(name) {
                    return Report::message("Choose a new name or remove a layout first. Limit 8.");
                }
                let list = current();
                if list.is_empty() {
                    return Report::message("No eligible windows.");
                }
                layouts.insert(name.into(), Layout(list.into_iter().map(|x| x.1).collect()));
            } else {
                if layouts.remove(name).is_none() {
                    return Report::message("Enter an existing layout name.");
                }
                prefs.rules.remove_windows(name);
            }
            if prefs.save(&path).is_err() {
                return Report::message(
                    "Cannot save layout. Check available space in preferences.",
                );
            }
            if prefs.rules.active() {
                let _ = agent::apply(prefs.enabled);
            }
        }
        "restore" => {
            let Some(layout) = layouts.get(name) else {
                return Report::message("Layout no longer available.");
            };
            let mut windows = current();
            let mut n = 0;
            for p in &layout.0 {
                if let Some(i) = windows.iter().position(|(_, q)| p.matches(q)) {
                    let (hwnd, _) = windows.remove(i);
                    if p.apply(hwnd) {
                        n += 1
                    }
                }
            }
            summary = format!("Sent positions to {n} of {} windows.", layout.0.len());
        }
        _ => {}
    }
    Report {
        summary,
        rows: prefs
            .window_layouts
            .into_iter()
            .map(|(name, l)| Row {
                key: name.clone(),
                title: name,
                detail: format!("{} windows", l.0.len()),
                button: "Restore".into(),
                ..Default::default()
            })
            .collect(),
    }
}
