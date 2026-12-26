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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    monitor: Option<[i32; 2]>,
}
fn monitor_info(h: HMONITOR) -> Option<MONITORINFO> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    (!h.is_null() && unsafe { GetMonitorInfoW(h, &mut info) } != 0).then_some(info)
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
        let max = p.showCmd == SW_SHOWMAXIMIZED as u32;
        // The restore rectangle of a maximized window can be on another monitor.
        let monitor = if max {
            monitor_info(MonitorFromWindow(w, MONITOR_DEFAULTTONULL))
                .map(|m| [m.rcMonitor.left, m.rcMonitor.top])
        } else {
            None
        };
        Some(Placement {
            exe,
            class,
            bounds: [r.left, r.top, r.right, r.bottom],
            max,
            monitor,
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
fn reachable(rect: RECT, info: &MONITORINFO) -> Option<RECT> {
    let width = rect.right.checked_sub(rect.left)?;
    let height = rect.bottom.checked_sub(rect.top)?;
    if !(64..=32768).contains(&width) || !(32..=32768).contains(&height) {
        return None;
    }
    // WINDOWPLACEMENT uses workspace coordinates, so the taskbar offset
    // belongs in the available extent rather than the saved position.
    let ox = info.rcMonitor.left;
    let oy = info.rcMonitor.top;
    let available = info.rcWork.right.checked_sub(info.rcWork.left)?;
    let high = info.rcWork.bottom.checked_sub(info.rcWork.top)?;
    if available < 64 || high < 32 {
        return None;
    }
    let right = ox.checked_add(available)?;
    let bottom = oy.checked_add(high)?;
    let left = if rect.right <= ox || rect.left >= right {
        ox
    } else {
        rect.left.clamp(ox.saturating_sub(width - 64), right - 64)
    };
    let top = if rect.bottom <= oy || rect.top >= bottom {
        oy
    } else {
        rect.top.clamp(oy.saturating_sub(8), bottom - 32)
    };
    Some(RECT {
        left,
        top,
        right: left.checked_add(width)?,
        bottom: top.checked_add(height)?,
    })
}
impl Placement {
    fn matches(&self, p: &Self) -> bool {
        self.exe == p.exe && self.class == p.class
    }
    fn target(&self) -> Option<RECT> {
        let [left, top, right, bottom] = self.bounds;
        if right <= left || bottom <= top {
            return None;
        }
        let rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        unsafe {
            let monitor = match self.monitor {
                Some([x, y]) if self.max => MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL),
                _ => MonitorFromRect(&rect, MONITOR_DEFAULTTONULL),
            };
            reachable(rect, &monitor_info(monitor)?)
        }
    }
    fn apply(&self, w: HWND) -> bool {
        let Some(rect) = self.target() else {
            return false;
        };
        unsafe {
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as _,
                flags: WPF_ASYNCWINDOWPLACEMENT,
                showCmd: if self.max {
                    SW_SHOWMAXIMIZED
                } else {
                    SW_SHOWNOACTIVATE
                } as u32,
                rcNormalPosition: rect,
                ptMaxPosition: POINT { x: -1, y: -1 },
                ptMinPosition: POINT { x: -1, y: -1 },
                ..Default::default()
            };
            SetWindowPlacement(w, &p) != 0
        }
    }
}
pub(crate) struct Restore {
    hwnd: HWND,
    pid: u32,
    old: Option<Placement>,
}
impl Drop for Restore {
    fn drop(&mut self) {
        let Some(old) = self.old.as_ref() else { return };
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(self.hwnd, &mut pid);
        }
        if self.pid == pid && read(self.hwnd).is_some_and(|p| old.matches(&p)) {
            old.apply(self.hwnd);
        }
    }
}
impl Layout {
    pub(crate) fn place(&self, w: HWND) -> Option<Restore> {
        let old = read(w)?;
        let placement = self.0.iter().find(|p| p.matches(&old))?;
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(w, &mut pid);
        }
        if pid == 0 || unsafe { GetForegroundWindow() } != w {
            return None;
        }
        // Restoring a pre-existing maximized state would activate a background
        // window and trigger the same foreground rule again on every Alt+Tab.
        // Leave it alone until the user restores it. Explicit restores are full.
        if old.max || (!placement.max && placement.bounds == old.bounds) {
            return Some(Restore {
                hwnd: w,
                pid,
                old: None,
            });
        }
        placement.apply(w).then(|| Restore {
            hwnd: w,
            pid,
            old: Some(old),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placement_accepts_older_snapshots_without_monitor_origins() {
        let p: Placement = serde_json::from_str(
            r#"{"exe":"app.exe","class":"Window","bounds":[0,0,900,700],"max":true}"#,
        )
        .unwrap();
        assert!(p.monitor.is_none());
    }
    #[test]
    fn maximize_uses_the_correct_monitor_even_with_negative_coordinates() {
        let info = MONITORINFO {
            rcMonitor: RECT {
                left: -1920,
                top: -128,
                right: 0,
                bottom: 952,
            },
            rcWork: RECT {
                left: -1920,
                top: -128,
                right: 0,
                bottom: 912,
            },
            ..Default::default()
        };
        let rect = RECT {
            left: 600,
            top: 100,
            right: 1500,
            bottom: 800,
        };
        let r = reachable(rect, &info).unwrap();
        assert_eq!([r.left, r.right], [-1920, -1020]);
        assert_eq!(r.top, 100);
        assert!(
            reachable(
                RECT {
                    left: i32::MIN,
                    ..rect
                },
                &info
            )
            .is_none()
        );
        assert!(reachable(RECT { right: 630, ..rect }, &info).is_none());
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
