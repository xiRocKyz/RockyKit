// Windows CCD approach adapted from Huedra (Apache-2.0). See THIRD-PARTY-NOTICES.md.
use std::{
    mem::size_of,
    ptr::null_mut,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Devices::Display::*,
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, ERROR_TIMEOUT, HWND, LUID, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFOEXW, MonitorFromWindow},
    UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongW, GetWindowRect, WS_CAPTION},
};

// Windows 11's HDR-specific packets distinguish HDR from SDR wide colour.
const GET_ADVANCED_COLOR_INFO_2: i32 = 15;
const SET_HDR_STATE: i32 = 16;

#[derive(Clone, Copy)]
struct Target {
    adapter: LUID,
    id: u32,
}

impl Target {
    fn packet<T>(self, request: i32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
        DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: request,
            size: size_of::<T>() as u32,
            adapterId: self.adapter,
            id: self.id,
        }
    }
}

#[repr(C)]
struct ColorInfo {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    flags: u32,
    encoding: i32,
    channel_bits: u32,
    active_mode: i32,
}

#[repr(C)]
struct SetState {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    enabled: u32,
}

pub struct Display {
    pub stable_id: String,
    pub gdi: String,
    pub enabled: bool,
    pub primary: bool,
    pub name: String,
    target: Target,
    modern: bool,
}

impl Display {
    pub fn set(&self, enabled: bool) -> Result<bool, u32> {
        let request = self.request(enabled)?;
        let mut pending: Vec<_> = request.into_iter().collect();
        verify(&mut pending, |change| *change, |_| {});
        if pending.is_empty() {
            Ok(request.is_some())
        } else {
            Err(ERROR_TIMEOUT)
        }
    }

    pub fn request(&self, enabled: bool) -> Result<Option<Change>, u32> {
        if color(self.target).is_some_and(|(current, _)| current == enabled) {
            return Ok(None);
        }
        let kind = if self.modern {
            SET_HDR_STATE
        } else {
            DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE
        };
        let packet = SetState {
            header: self.target.packet::<SetState>(kind),
            enabled: u32::from(enabled),
        };
        // The API reads the full repr(C) packet beginning at its header.
        let result = unsafe { DisplayConfigSetDeviceInfo((&raw const packet).cast()) } as u32;
        if result != ERROR_SUCCESS {
            return Err(result);
        }
        Ok(Some(Change {
            target: self.target,
            enabled,
        }))
    }
}

#[derive(Clone, Copy)]
pub struct Change {
    target: Target,
    enabled: bool,
}

impl Change {
    fn confirmed(self) -> bool {
        color(self.target).is_some_and(|(current, _)| current == self.enabled)
    }
}

// Check only outstanding requests and share a single verification deadline across displays.
pub fn verify<T>(
    pending: &mut Vec<T>,
    change: impl Fn(&T) -> Change,
    mut confirmed: impl FnMut(&T),
) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !pending.is_empty() {
        pending.retain(|item| {
            let result = change(item).confirmed();
            if result {
                confirmed(item);
            }
            !result
        });
        if pending.is_empty() || Instant::now() >= deadline {
            break;
        }
        thread::sleep(Duration::from_millis(80));
    }
}

fn color(target: Target) -> Option<(bool, bool)> {
    let mut packet = ColorInfo {
        header: target.packet::<ColorInfo>(GET_ADVANCED_COLOR_INFO_2),
        flags: 0,
        encoding: 0,
        channel_bits: 0,
        active_mode: 0,
    };
    // CCD only writes the declared packet size. The legacy version omits the last field.
    if unsafe { DisplayConfigGetDeviceInfo((&raw mut packet).cast()) } == 0 {
        return (packet.flags & 0x18 == 0x10).then_some((packet.flags & 0x20 != 0, true));
    }
    packet.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
    packet.header.size = (size_of::<ColorInfo>() - size_of::<i32>()) as u32;
    if unsafe { DisplayConfigGetDeviceInfo((&raw mut packet).cast()) } == 0
        && packet.flags & 0x0D == 0x01
    {
        Some((packet.flags & 0x02 != 0, false))
    } else {
        None
    }
}

fn wide_text(value: &[u16]) -> String {
    let len = value
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(value.len());
    String::from_utf16_lossy(&value[..len])
}

pub fn list() -> Result<Vec<Display>, u32> {
    // The path array can grow between sizing and filling it during a hotplug.
    for _ in 0..4 {
        let (mut path_count, mut mode_count) = (0, 0);
        let result = unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
        };
        if result != ERROR_SUCCESS {
            return Err(result);
        }
        if path_count > 256 || mode_count > 1024 {
            return Err(ERROR_INSUFFICIENT_BUFFER);
        }
        if path_count == 0 {
            return Ok(Vec::new());
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        let result = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                null_mut(),
            )
        };
        if result == ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        if result != ERROR_SUCCESS {
            return Err(result);
        }
        paths.truncate(path_count as usize);
        return Ok(paths
            .into_iter()
            .filter_map(|path| {
                let target = Target {
                    adapter: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                };
                let source = Target {
                    adapter: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                };
                let (enabled, modern) = color(target)?;
                let mut device = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                device.header = target.packet::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(
                    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                );
                let mut gdi = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                gdi.header = source.packet::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(
                    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                );
                if unsafe { DisplayConfigGetDeviceInfo((&raw mut device).cast()) } != 0
                    || unsafe { DisplayConfigGetDeviceInfo((&raw mut gdi).cast()) } != 0
                {
                    return None;
                }
                let stable_id = wide_text(&device.monitorDevicePath).to_lowercase();
                let gdi = wide_text(&gdi.viewGdiDeviceName);
                if stable_id.is_empty() || gdi.is_empty() {
                    return None;
                }
                Some(Display {
                    stable_id,
                    name: wide_text(&device.monitorFriendlyDeviceName),
                    gdi,
                    enabled,
                    primary: modes
                        .get(unsafe { path.sourceInfo.Anonymous.modeInfoIdx } as usize)
                        .filter(|mode| mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE)
                        .is_some_and(|mode| {
                            let position = unsafe { mode.Anonymous.sourceMode.position };
                            position.x == 0 && position.y == 0
                        }),
                    target,
                    modern,
                })
            })
            .collect());
    }
    Err(ERROR_INSUFFICIENT_BUFFER)
}

pub struct WindowDisplay {
    info: MONITORINFOEXW,
}

impl WindowDisplay {
    pub fn name(&self) -> String {
        wide_text(&self.info.szDevice)
    }

    // Adapted from Huedra: maximized windows with a caption are still windowed.
    pub fn fullscreen(&self, hwnd: HWND) -> bool {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0
            || unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & WS_CAPTION == WS_CAPTION
        {
            return false;
        }
        let monitor = self.info.monitorInfo.rcMonitor;
        rect.left <= monitor.left
            && rect.top <= monitor.top
            && rect.right >= monitor.right
            && rect.bottom >= monitor.bottom
    }
}

pub fn for_window(hwnd: HWND) -> Option<WindowDisplay> {
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL) };
    if monitor.is_null() {
        return None;
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) } == 0 {
        return None;
    }
    Some(WindowDisplay { info })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a Windows desktop session"]
    fn can_read_active_display_paths_without_switching() {
        let displays = list().expect("Windows should expose the current display paths");
        println!("{} active HDR-capable displays", displays.len());
        for display in &displays {
            println!(
                "{} {}: HDR {}",
                display.gdi,
                display.name,
                if display.enabled { "on" } else { "off" }
            );
        }
        assert!(displays.iter().all(|display| !display.stable_id.is_empty()));
    }
}
