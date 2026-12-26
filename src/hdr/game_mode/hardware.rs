//! Enumerate only in the Game Mode editor or when a matching game asks to move.
use super::HdrChoice;
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Gdi::*,
        System::Power::{ACCESS_SCHEME, PowerEnumerate, PowerReadFriendlyName},
        UI::WindowsAndMessaging::*,
    },
    core::GUID,
};

const HIGH: u128 = 0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c;

pub(super) fn guid_value(id: GUID) -> u128 {
    ((id.data1 as u128) << 96)
        | ((id.data2 as u128) << 80)
        | ((id.data3 as u128) << 64)
        | u64::from_be_bytes(id.data4) as u128
}

pub(super) fn power(action: &str) -> Option<GUID> {
    if action == "power" {
        return Some(GUID::from_u128(HIGH));
    }
    let id = action.strip_prefix("power:")?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(id, 16)
        .ok()
        .filter(|v| *v != 0)
        .map(GUID::from_u128)
}

fn text(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|v| *v == 0).unwrap_or(buffer.len())])
}

fn plans(choices: &mut Vec<HdrChoice>) {
    for index in 0..64 {
        let mut id = GUID::default();
        let mut size = size_of::<GUID>() as u32;
        if unsafe {
            PowerEnumerate(
                null_mut(),
                null(),
                null(),
                ACCESS_SCHEME,
                index,
                (&raw mut id).cast(),
                &mut size,
            )
        } != 0
        {
            break;
        }
        let number = guid_value(id);
        let mut label = [0u16; 512];
        let mut size = size_of_val(&label) as u32;
        let name = if unsafe {
            PowerReadFriendlyName(
                null_mut(),
                &id,
                null(),
                null(),
                label.as_mut_ptr().cast(),
                &mut size,
            )
        } == 0
        {
            text(&label)
        } else {
            format!("Plan {:08x}", id.data1)
        };
        choices.push(HdrChoice {
            id: if number == HIGH {
                "power".into()
            } else {
                format!("power:{number:032x}").into()
            },
            name: name.into(),
            ..Default::default()
        });
    }
}

struct Monitor {
    id: String,
    name: String,
    info: MONITORINFO,
}
fn monitors() -> Vec<Monitor> {
    let mut screens = Vec::new();
    for index in 0..32 {
        let mut adapter = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as _,
            ..Default::default()
        };
        if unsafe { EnumDisplayDevicesW(null(), index, &mut adapter, 0) } == 0 {
            break;
        }
        if adapter.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue;
        }
        let device = adapter.DeviceName.as_ptr();
        let mut display = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as _,
            ..Default::default()
        };
        unsafe {
            EnumDisplayDevicesW(device, 0, &mut display, 1);
        }
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as _,
            ..Default::default()
        };
        if unsafe { EnumDisplaySettingsW(device, ENUM_CURRENT_SETTINGS, &mut mode) } == 0 {
            continue;
        }
        let loc = unsafe { mode.Anonymous1.Anonymous2.dmPosition };
        let monitor =
            unsafe { MonitorFromPoint(POINT { x: loc.x, y: loc.y }, MONITOR_DEFAULTTONULL) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        if monitor.is_null() || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            continue;
        }
        let gdi = text(&adapter.DeviceName);
        let mut id = text(&display.DeviceID);
        if id.is_empty() {
            id = gdi.clone()
        }
        let name = format!(
            "{} · {} × {} · {}",
            gdi.trim_start_matches(r"\\.\"),
            mode.dmPelsWidth,
            mode.dmPelsHeight,
            text(&display.DeviceString)
        );
        screens.push(Monitor { id, name, info });
    }
    screens
}

pub(super) fn choices() -> Vec<HdrChoice> {
    let mut choices = Vec::new();
    plans(&mut choices);
    choices.extend(monitors().into_iter().map(|s| HdrChoice {
        id: format!("monitor:{}", s.id).into(),
        name: s.name.into(),
        ..Default::default()
    }));
    choices
}

fn destination(r: RECT, source: RECT, target: RECT) -> POINT {
    let axis = |pos: i32, old: i32, start: i32, end: i32, size: i32| {
        start
            .saturating_add(pos.saturating_sub(old))
            .clamp(start, end.saturating_sub(size).max(start))
    };
    POINT {
        x: axis(
            r.left,
            source.left,
            target.left,
            target.right,
            r.right.saturating_sub(r.left),
        ),
        y: axis(
            r.top,
            source.top,
            target.top,
            target.bottom,
            r.bottom.saturating_sub(r.top),
        ),
    }
}

fn move_to(window: HWND, point: POINT) -> bool {
    unsafe {
        SetWindowPos(
            window,
            null_mut(),
            point.x,
            point.y,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        ) != 0
    }
}

pub(super) struct Moved {
    hwnd: HWND,
    tid: u32,
    pid: u32,
    original: POINT,
    applied: POINT,
}
impl Moved {
    // SetWindowPos runs asynchronously on the game's UI thread.
    pub(super) fn offset(&self, window: HWND) -> POINT {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(window, &mut r) } == 0 {
            return POINT::default();
        }
        POINT {
            x: self.applied.x.saturating_sub(r.left),
            y: self.applied.y.saturating_sub(r.top),
        }
    }
    pub(super) fn apply(window: HWND, device: &str) -> Result<Option<Self>, ()> {
        let target = monitors()
            .into_iter()
            .find(|s| s.id == device)
            .ok_or(())?
            .info;
        let mut r = RECT::default();
        let mut old = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let mut pid = 0;
        let tid = unsafe { GetWindowThreadProcessId(window, &mut pid) };
        unsafe {
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
            if tid == 0
                || monitor.is_null()
                || GetMonitorInfoW(monitor, &mut old) == 0
                || GetWindowRect(window, &mut r) == 0
            {
                return Err(());
            }
            if old.rcMonitor.left == target.rcMonitor.left
                && old.rcMonitor.top == target.rcMonitor.top
            {
                return Ok(None);
            }
            if window != GetForegroundWindow() || IsIconic(window) != 0 || IsZoomed(window) != 0 {
                return Err(());
            }
        }
        let framed = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32 & WS_CAPTION != 0;
        let point = if framed {
            destination(r, old.rcWork, target.rcWork)
        } else {
            destination(r, old.rcMonitor, target.rcMonitor)
        };
        if !move_to(window, point) {
            return Err(());
        }
        Ok(Some(Self {
            hwnd: window,
            pid,
            tid,
            original: POINT {
                x: r.left,
                y: r.top,
            },
            applied: point,
        }))
    }
}
impl Drop for Moved {
    fn drop(&mut self) {
        let mut pid = 0;
        let mut r = RECT::default();
        unsafe {
            if GetWindowThreadProcessId(self.hwnd, &mut pid) == self.tid
                && pid == self.pid
                && GetWindowRect(self.hwnd, &mut r) != 0
                && (r.left, r.top) == (self.applied.x, self.applied.y)
                && !MonitorFromPoint(self.original, MONITOR_DEFAULTTONULL).is_null()
            {
                move_to(self.hwnd, self.original);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_custom_plan_ids() {
        assert_eq!(guid_value(power("power").unwrap()), HIGH);
        let id = 0x12345678_1111_2222_aabb_cdef01234567u128;
        assert_eq!(guid_value(power(&format!("power:{id:032x}")).unwrap()), id);
        for bad in [
            "power:0",
            "power:+0000000000000000000000000000000",
            "power:zz",
            "off",
        ] {
            assert!(power(bad).is_none());
        }
    }
    #[test]
    fn bounds_on_smaller_monitor_left_of_primary() {
        let old = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        let target = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let r = RECT {
            left: 1200,
            top: 240,
            right: 2480,
            bottom: 1200,
        };
        let p = destination(r, old, target);
        assert_eq!((p.x, p.y), (-1280, 120));
    }
    #[test]
    #[ignore = "reads active Windows monitors and installed plans"]
    fn current_hardware_is_selectable() {
        let entries = choices();
        assert!(entries.iter().any(|e| power(&e.id).is_some()));
        assert!(entries.iter().any(|e| e.id.starts_with("monitor:")));
    }
}
