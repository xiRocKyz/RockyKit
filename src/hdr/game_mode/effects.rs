use super::{choices, hardware};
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
    ("focus", "Start a Windows Focus session for notifications"),
];

#[derive(Default)]
pub(super) struct Effects {
    focus: Option<FocusSession>,
    runtime: bool,
    awake: bool,
    pinned: Option<HWND>,
    audio: crate::utility::audio::Restore,
    placement: Option<crate::utility::layouts::Restore>,
    moved: Option<hardware::Moved>,
    display: Option<crate::utility::screens::Restore>,
    clip: Option<RECT>,
    mouse: Option<([i32; 3], [i32; 3])>,
    speed: Option<(u32, u32)>,
    pub(super) power: Option<(GUID, GUID)>,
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
fn clip(window: HWND, movement: Option<&hardware::Moved>) -> Option<RECT> {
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
        if let Some(moved) = movement {
            let delta = moved.offset(window);
            point.x = point.x.checked_add(delta.x)?;
            point.y = point.y.checked_add(delta.y)?;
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
        // Switch display geometry before positioning the window, then constrain the cursor.
        if let Some(id) = actions.iter().find_map(|a| a.strip_prefix("screen:")) {
            self.display = prefs
                .layouts
                .get(id)
                .and_then(|layout| crate::utility::screens::Restore::switch(layout, false));
            ok &= self.display.is_some();
        }
        let monitor = actions
            .iter()
            .find(|a| a.starts_with("monitor:") && !choices::muted(a));
        if let Some(id) = monitor {
            match hardware::Moved::apply(window, &id[8..]) {
                Ok(moved) => self.moved = moved,
                Err(()) => ok = false,
            }
        }
        for action in actions {
            let done = match action.as_str() {
                "reopen" => true,
                a if choices::muted(a)
                    || choices::chord(a).is_some()
                    || a.starts_with("screen:")
                    || a.starts_with("monitor:") =>
                {
                    true
                }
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
                a @ ("mouse" | "mouse:on") => mouse().is_some_and(|v| {
                    let new = [v[0], v[1], i32::from(a == "mouse:on")];
                    if v == new {
                        return true;
                    }
                    if !set_mouse(new) {
                        return false;
                    }
                    self.mouse = Some((v, new));
                    true
                }),
                a if choices::speed(a).is_some() => speed().is_some_and(|old| {
                    let Some(new) = choices::speed(a) else {
                        return false;
                    };
                    if old == new {
                        return true;
                    }
                    if !set_speed(new) {
                        return false;
                    }
                    self.speed = Some((old, new));
                    true
                }),
                "clip" => {
                    self.clip = clip(window, self.moved.as_ref());
                    self.clip.is_some()
                }
                a if hardware::power(a).is_some() => plan().is_some_and(|old| {
                    let Some(new) = hardware::power(a) else {
                        return false;
                    };
                    if hardware::guid_value(old) == hardware::guid_value(new) {
                        return true;
                    }
                    if unsafe { PowerSetActiveScheme(null_mut(), &new) } != 0 {
                        return false;
                    }
                    self.power = Some((old, new));
                    true
                }),
                a if a.starts_with("mic:") || a.starts_with("out:") => {
                    self.audio.switch(a.starts_with("out:"), &a[4..])
                }
                a if monitor.is_some() && a.starts_with("windows:") => true,
                a if a.starts_with("windows:") => {
                    self.placement = prefs
                        .window_layouts
                        .get(&a[8..])
                        .and_then(|l| l.place(window));
                    self.placement.is_some()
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
        if let Some((v, new)) = self.mouse
            && mouse() == Some(new)
        {
            set_mouse(v);
        }
        if let Some((v, new)) = self.speed
            && speed() == Some(new)
        {
            set_speed(v);
        }
        if let Some((v, new)) = self.power
            && plan().is_some_and(|id| hardware::guid_value(id) == hardware::guid_value(new))
        {
            unsafe {
                PowerSetActiveScheme(null_mut(), &v);
            }
        }
    }
}
