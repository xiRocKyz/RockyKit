use ::windows::{
    UI::Shell::{FocusSession, FocusSessionManager},
    Win32::System::WinRT::{RO_INIT_SINGLETHREADED, RoInitialize, RoUninitialize},
};
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LocalFree, POINT, RECT},
        Graphics::Gdi::ClientToScreen,
        System::Power::{
            ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, PowerGetActiveScheme,
            PowerSetActiveScheme, SetThreadExecutionState,
        },
        UI::WindowsAndMessaging::*,
    },
    core::GUID,
};

pub(super) const OPTIONS: &[(&str, &str)] = &[
    ("clip", "Confine cursor"),
    ("mouse", "Disable acceleration"),
    ("speed", "Pointer speed 10/20"),
    ("power", "High performance power plan"),
    ("focus", "Start a Windows Focus session for notifications"),
    ("pad-hdr", "Controller · Back + Y toggles primary HDR"),
    (
        "pad-pause",
        "Controller · Back + X pauses or resumes Auto HDR",
    ),
];
const HIGH: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);

#[derive(Default)]
pub(super) struct Effects {
    focus: Option<FocusSession>,
    runtime: bool,
    awake: bool,
    pinned: Option<HWND>,
    audio: crate::utility::audio::Restore,
    placement: Option<crate::utility::layouts::Restore>,
    display: Option<crate::utility::screens::Restore>,
    clip: Option<RECT>,
    mouse: Option<[i32; 3]>,
    speed: Option<u32>,
    pub(super) power: Option<GUID>,
}

fn plan() -> Option<GUID> {
    let mut ptr = null_mut();
    unsafe {
        if PowerGetActiveScheme(null_mut(), &mut ptr) != 0 || ptr.is_null() {
            return None;
        }
        let id = *ptr;
        LocalFree(ptr.cast());
        Some(id)
    }
}
fn high(id: GUID) -> bool {
    id.data1 == HIGH.data1
        && id.data2 == HIGH.data2
        && id.data3 == HIGH.data3
        && id.data4 == HIGH.data4
}
fn speed() -> Option<u32> {
    let mut n = 0;
    (unsafe { SystemParametersInfoW(SPI_GETMOUSESPEED, 0, (&raw mut n).cast(), 0) } != 0)
        .then_some(n)
}
fn set_speed(n: u32) -> bool {
    unsafe { SystemParametersInfoW(SPI_SETMOUSESPEED, 0, n as usize as _, 0) != 0 }
}
fn mouse() -> Option<[i32; 3]> {
    let mut data = [0; 3];
    (unsafe { SystemParametersInfoW(SPI_GETMOUSE, 0, data.as_mut_ptr().cast(), 0) } != 0)
        .then_some(data)
}
fn set_mouse(mut data: [i32; 3]) -> bool {
    unsafe { SystemParametersInfoW(SPI_SETMOUSE, 0, data.as_mut_ptr().cast(), 0) != 0 }
}
fn clip(window: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let mut point = POINT::default();
    unsafe {
        if GetClientRect(window, &mut r) == 0
            || r.right < 160
            || r.bottom < 120
            || ClientToScreen(window, &mut point) == 0
        {
            return None;
        }
        r.left = point.x;
        r.top = point.y;
        r.right += point.x;
        r.bottom += point.y;
        if window != GetForegroundWindow() || ClipCursor(&r) == 0 {
            return None;
        }
    }
    Some(r)
}
impl Effects {
    pub(super) fn start(
        &mut self,
        window: HWND,
        actions: &[String],
        prefs: &super::Preferences,
    ) -> bool {
        let mut ok = true;
        for action in actions {
            let done = match action.as_str() {
                "pad-hdr" | "pad-pause" | "reopen" => true,
                a if a.starts_with("close:") => true,
                "focus" => {
                    self.runtime = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.is_ok();
                    if FocusSessionManager::IsSupported().unwrap_or(false)
                        && let Ok(manager) = FocusSessionManager::GetDefault()
                    {
                        if manager.IsFocusActive().unwrap_or(true) {
                            true
                        } else {
                            self.focus = manager.TryStartFocusSession().ok();
                            self.focus.is_some()
                        }
                    } else {
                        false
                    }
                }
                "awake" => {
                    self.awake = unsafe {
                        SetThreadExecutionState(
                            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED,
                        )
                    } != 0;
                    self.awake
                }
                "pin" => unsafe {
                    if GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 {
                        true
                    } else if SetWindowPos(
                        window,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                    ) != 0
                    {
                        self.pinned = Some(window);
                        true
                    } else {
                        false
                    }
                },
                "mouse" => mouse().is_some_and(|v| {
                    if v[2] == 0 {
                        return true;
                    }
                    if !set_mouse([v[0], v[1], 0]) {
                        return false;
                    }
                    self.mouse = Some(v);
                    true
                }),
                "speed" => speed().is_some_and(|v| {
                    if v == 10 {
                        return true;
                    }
                    if !set_speed(10) {
                        return false;
                    }
                    self.speed = Some(v);
                    true
                }),
                "clip" => {
                    self.clip = clip(window);
                    self.clip.is_some()
                }
                "power" => plan().is_some_and(|v| {
                    if high(v) {
                        return true;
                    }
                    if unsafe { PowerSetActiveScheme(null_mut(), &HIGH) } != 0 {
                        return false;
                    }
                    self.power = Some(v);
                    true
                }),
                a if a.starts_with("mic:") || a.starts_with("out:") => {
                    self.audio.switch(a.starts_with("out:"), &a[4..])
                }
                a if a.starts_with("windows:") => {
                    self.placement = prefs
                        .window_layouts
                        .get(&a[8..])
                        .and_then(|l| l.place(window));
                    self.placement.is_some()
                }
                a if a.starts_with("screen:") => {
                    self.display = prefs
                        .layouts
                        .get(&a[7..])
                        .and_then(|layout| crate::utility::screens::Restore::switch(layout, false));
                    self.display.is_some()
                }
                _ => false,
            };
            ok &= done
        }
        ok
    }
}
impl Drop for Effects {
    fn drop(&mut self) {
        if let Some(focus) = self.focus.take() {
            let _ = focus.End();
        }
        if self.runtime {
            unsafe { RoUninitialize() }
        }
        if self.awake {
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
        }
        if let Some(window) = self.pinned {
            unsafe {
                SetWindowPos(
                    window,
                    HWND_NOTOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }
        if let Some(r) = self.clip {
            let mut c = RECT::default();
            unsafe {
                if GetClipCursor(&mut c) != 0
                    && (r.left, r.top, r.right, r.bottom) == (c.left, c.top, c.right, c.bottom)
                {
                    ClipCursor(null());
                }
            }
        }
        if let Some(v) = self.mouse
            && mouse() == Some([v[0], v[1], 0])
        {
            set_mouse(v);
        }
        if let Some(v) = self.speed
            && speed() == Some(10)
        {
            set_speed(v);
        }
        if let Some(v) = self.power
            && plan().is_some_and(high)
        {
            unsafe {
                PowerSetActiveScheme(null_mut(), &v);
            }
        }
    }
}
