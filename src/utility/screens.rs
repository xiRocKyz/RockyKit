use super::{Report, Row};
use crate::hdr::{Preferences, display};
use serde::{Deserialize, Serialize};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Screen {
    name: String,
    id: String,
    width: u32,
    height: u32,
    hz: u32,
    rotation: u32,
    x: i32,
    y: i32,
    hdr: Option<bool>,
}
pub(crate) type Layout = Vec<Screen>;
fn text(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|&v| v == 0).unwrap_or(w.len())])
}
fn capture() -> Option<Layout> {
    let hdr = display::list().unwrap_or_default();
    let mut layout = Layout::new();
    for index in 0..32 {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as _,
            ..Default::default()
        };
        if unsafe { EnumDisplayDevicesW(null(), index, &mut device, 0) } == 0 {
            break;
        }
        if device.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue;
        }
        let mut monitor = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as _,
            ..Default::default()
        };
        unsafe {
            EnumDisplayDevicesW(device.DeviceName.as_ptr(), 0, &mut monitor, 1);
        }
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as _,
            ..Default::default()
        };
        if unsafe {
            EnumDisplaySettingsW(device.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode)
        } == 0
        {
            return None;
        }
        let a = unsafe { mode.Anonymous1.Anonymous2 };
        let name = text(&device.DeviceName);
        let hdr = hdr.iter().find(|d| d.gdi == name).map(|d| d.enabled);
        layout.push(Screen {
            name,
            id: text(&monitor.DeviceID),
            width: mode.dmPelsWidth,
            height: mode.dmPelsHeight,
            hz: mode.dmDisplayFrequency,
            rotation: a.dmDisplayOrientation,
            x: a.dmPosition.x,
            y: a.dmPosition.y,
            hdr,
        });
    }
    (!layout.is_empty() && layout.len() <= 8).then_some(layout)
}
fn valid(old: &Layout, target: &Layout) -> bool {
    !target.is_empty()
        && old.len() == target.len()
        && old.iter().zip(target).all(|(a, b)| {
            a.id == b.id
                && a.name == b.name
                && b.rotation < 4
                && (1..=32768).contains(&b.width)
                && (1..=32768).contains(&b.height)
                && b.x.unsigned_abs() < 65536
                && b.y.unsigned_abs() < 65536
                && b.hz <= 2000
        })
}
fn change(s: &Screen, flag: u32) -> bool {
    let name = s.name.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut m = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as _,
        dmFields: DM_POSITION
            | DM_PELSWIDTH
            | DM_PELSHEIGHT
            | DM_DISPLAYFREQUENCY
            | DM_DISPLAYORIENTATION,
        dmPelsWidth: s.width,
        dmPelsHeight: s.height,
        dmDisplayFrequency: s.hz,
        ..Default::default()
    };
    m.Anonymous1.Anonymous2.dmDisplayOrientation = s.rotation;
    m.Anonymous1.Anonymous2.dmPosition.x = s.x;
    m.Anonymous1.Anonymous2.dmPosition.y = s.y;
    unsafe {
        ChangeDisplaySettingsExW(name.as_ptr(), &m, null_mut(), flag, null())
            == DISP_CHANGE_SUCCESSFUL
    }
}
fn apply(layout: &Layout, colors: bool) -> bool {
    let Some(old) = capture() else { return false };
    if !valid(&old, layout) || !layout.iter().all(|s| change(s, CDS_TEST)) {
        return false;
    }
    for (a, b) in old.iter().zip(layout) {
        let mut src = a.clone();
        src.hdr = b.hdr;
        if src != *b && !change(b, CDS_FULLSCREEN) {
            return false;
        }
    }
    if colors && old.iter().zip(layout).any(|(a, b)| a.hdr != b.hdr) {
        let Ok(displays) = display::list() else {
            return false;
        };
        for s in layout {
            if let Some(on) = s.hdr
                && let Some(d) = displays.iter().find(|d| d.gdi == s.name)
                && on != d.enabled
                && d.set(on).is_err()
            {
                return false;
            }
        }
    }
    true
}
pub(crate) struct Restore {
    old: Layout,
    colors: bool,
}
impl Restore {
    pub(crate) fn switch(layout: &Layout, colors: bool) -> Option<Self> {
        let old = capture()?;
        if !valid(&old, layout) {
            return None;
        }
        let guard = Self { old, colors };
        if !apply(layout, colors) {
            return None;
        }
        Some(guard)
    }
    pub(super) fn keep(mut self) {
        self.old.clear()
    }
}
impl Drop for Restore {
    fn drop(&mut self) {
        if !self.old.is_empty() {
            apply(&self.old, self.colors);
        }
    }
}
pub(super) fn list() -> Report {
    let Some(path) = Preferences::path() else {
        return Report::message("Settings unavailable.");
    };
    let prefs = Preferences::load(&path);
    let mut rows = Vec::new();
    for (name, layout) in prefs.layouts {
        let detail = layout
            .iter()
            .map(|s| {
                format!(
                    "{} × {} · {} Hz{}",
                    s.width,
                    s.height,
                    s.hz,
                    if s.hdr == Some(true) { " HDR" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("   /   ");
        rows.push(Row {
            title: name.clone(),
            key: name,
            detail,
            button: "Try".into(),
            ..Default::default()
        })
    }
    Report {
        summary: "Test a profile for 15 seconds. Choose Keep to use it for this Windows session."
            .into(),
        rows,
    }
}
pub(super) fn edit(name: &str, remove: bool) -> Report {
    let name = name.trim();
    if name.is_empty() || name.len() > 48 || name.chars().any(char::is_control) {
        return Report::message("Use a short profile name.");
    }
    let Some(path) = Preferences::path() else {
        return Report::message("Settings unavailable.");
    };
    let mut prefs = Preferences::load(&path);
    if remove {
        if prefs.layouts.remove(name).is_none() {
            return Report::message("Enter an existing name to remove a profile.");
        }
        prefs.game_mode.remove_layout(name);
        prefs.rules.remove_layout(name);
    } else {
        if prefs.layouts.len() >= 8 || prefs.layouts.contains_key(name) {
            return Report::message(
                "Choose a new name or remove an existing profile. Up to eight are supported.",
            );
        }
        let Some(layout) = capture() else {
            return Report::message("Cannot capture this layout.");
        };
        prefs.layouts.insert(name.into(), layout);
    }
    if prefs.save(&path).is_err() {
        return Report::message("Could not save layouts.");
    }
    let _ = crate::hdr::agent::apply(prefs.enabled);
    list()
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires a Windows desktop, read only"]
    fn capture_validates_attached_outputs() {
        let l = super::capture().unwrap();
        assert!(super::valid(&l, &l));
        let mut other = l.clone();
        other[0].id.push('X');
        assert!(!super::valid(&l, &other));
    }
}
