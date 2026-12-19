//! Optional Windows libmpv backend selected explicitly via NUVIO_LIBMPV_PATH.
//! Nuvio owns the player, window and event loop. Its bundled libmpv handles all
//! playback. Only the decoded transfer and playback state are reported to RockyKit.
#![cfg(windows)]

use libloading::os::windows::Library;
use std::{
    ffi::{CStr, OsString, c_char, c_void},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::null_mut,
    sync::OnceLock,
};
use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::{LibraryLoader::*, Threading::GetCurrentProcessId},
        UI::{Accessibility::NotifyWinEvent, WindowsAndMessaging::*},
    },
    core::w,
};

type Player = *mut c_void;
type Name = *const c_char;
const PROPERTY: *const u16 = w!("RockyKit.HdrSource.v1");
const OBSERVER: u64 = 0x524b_4844;
const FORMAT_NONE: i32 = 0;
const FORMAT_STRING: i32 = 1;
const FORMAT_FLAG: i32 = 3;
const FORMAT_INT64: i32 = 4;

#[repr(C)]
struct Event {
    id: i32,
    error: i32,
    userdata: u64,
    data: *mut c_void,
}

// Only use the runtime next to Nuvio's own native bridge. Never search the
// working directory, PATH, or a user-supplied filename for the decoder.
fn runtime() -> Option<Library> {
    let bridge = unsafe { GetModuleHandleW(w!("player_bridge.dll")) };
    if bridge.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 32768];
    let len = unsafe { GetModuleFileNameW(bridge, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    let path = PathBuf::from(OsString::from_wide(&buf[..len])).with_file_name("libmpv-2.dll");
    if !path.is_absolute() {
        return None;
    }
    unsafe {
        Library::load_with_flags(
            path,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
        .ok()
    }
}

// Typed subset of mpv/client.h used by the Windows bridge in Nuvio 1.1.44.
// The library is retained for the process lifetime, just like Nuvio's MpvApi.
macro_rules! playback_api {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $out:ty = $fallback:expr;)+) => {
        struct Api {
            _library: Library,
            observe: unsafe extern "C" fn(Player, u64, Name, i32) -> i32,
            initialize: unsafe extern "C" fn(Player) -> i32,
            wait: unsafe extern "C" fn(Player, f64) -> *mut Event,
            destroy: unsafe extern "C" fn(Player),
            $($name: unsafe extern "C" fn($($ty),*) -> $out,)+
        }
        fn api() -> Option<&'static Api> {
            static API: OnceLock<Option<Api>> = OnceLock::new();
            API.get_or_init(|| {
                let lib = runtime()?;
                // SAFETY: all bindings use libmpv's C ABI. api() publishes a
                // complete table or fails before a player can be created.
                unsafe {
                    Some(Api {
                        observe: *lib.get(b"mpv_observe_property").ok()?,
                        initialize: *lib.get(b"mpv_initialize").ok()?,
                        wait: *lib.get(b"mpv_wait_event").ok()?,
                        destroy: *lib.get(b"mpv_terminate_destroy").ok()?,
                        $($name: *lib.get(stringify!($name).as_bytes()).ok()?,)+
                        _library: lib,
                    })
                }
            }).as_ref()
        }

        $(
            #[unsafe(no_mangle)]
            unsafe extern "C" fn $name($($arg: $ty),*) -> $out {
                match api() {
                    Some(api) => unsafe { (api.$name)($($arg),*) },
                    None => $fallback,
                }
            }
        )+
    }
}

playback_api! {
    mpv_create() -> Player = null_mut();
    mpv_set_option(p: Player, name: Name, format: i32, data: *mut c_void) -> i32 = -3;
    mpv_set_option_string(p: Player, name: Name, value: Name) -> i32 = -3;
    mpv_set_property(p: Player, name: Name, format: i32, data: *mut c_void) -> i32 = -3;
    mpv_set_property_string(p: Player, name: Name, value: Name) -> i32 = -3;
    mpv_get_property(p: Player, name: Name, format: i32, data: *mut c_void) -> i32 = -3;
    mpv_command(p: Player, args: *const Name) -> i32 = -3;
    mpv_error_string(error: i32) -> Name = c"The bundled libmpv decoder is unavailable".as_ptr();
    mpv_free(value: *mut c_void) -> () = ();
    mpv_wakeup(p: Player) -> () = ();
    mpv_request_log_messages(p: Player, level: Name) -> i32 = -3;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn mpv_initialize(player: Player) -> i32 {
    let Some(api) = api() else { return -3 };
    let code = unsafe { (api.initialize)(player) };
    if code >= 0 {
        for name in [
            c"video-dec-params/gamma",
            c"video-params/gamma",
            c"eof-reached",
        ] {
            unsafe { (api.observe)(player, OBSERVER, name.as_ptr(), FORMAT_NONE) };
        }
    }
    code
}

fn classify(transfer: &[u8]) -> usize {
    if matches!(transfer, b"pq" | b"hlg") {
        1
    } else {
        2
    }
}

impl Api {
    fn container(&self, player: Player) -> Option<HWND> {
        let mut wid = 0i64;
        let mut pid = 0;
        let mut class = [0u16; 64];
        unsafe {
            if (self.mpv_get_property)(
                player,
                c"options/wid".as_ptr(),
                FORMAT_INT64,
                (&raw mut wid).cast(),
            ) < 0
                || wid <= 0
            {
                return None;
            }
            let hwnd = wid as HWND;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            (pid == GetCurrentProcessId()
                && class[..len as usize]
                    .iter()
                    .copied()
                    .eq("NuvioPlayerBridgeContainerWindow".encode_utf16()))
            .then_some(hwnd)
        }
    }

    fn range(&self, player: Player) -> usize {
        let mut ended = 0i32;
        unsafe {
            if (self.mpv_get_property)(
                player,
                c"eof-reached".as_ptr(),
                FORMAT_FLAG,
                (&raw mut ended).cast(),
            ) >= 0
                && ended != 0
            {
                return 2;
            }
            for name in [c"video-dec-params/gamma", c"video-params/gamma"] {
                let mut value = null_mut::<c_char>();
                if (self.mpv_get_property)(
                    player,
                    name.as_ptr(),
                    FORMAT_STRING,
                    (&raw mut value).cast(),
                ) >= 0
                    && !value.is_null()
                {
                    let signal = classify(CStr::from_ptr(value).to_bytes());
                    (self.mpv_free)(value.cast());
                    return signal;
                }
            }
        }
        2
    }

    fn report(&self, player: Player, active: bool) {
        let Some(window) = self.container(player) else {
            return;
        };
        let signal = if active { self.range(player) } else { 2 };
        unsafe {
            if GetPropW(window, PROPERTY) as usize != signal
                && SetPropW(window, PROPERTY, signal as *mut c_void) != 0
            {
                NotifyWinEvent(
                    EVENT_OBJECT_NAMECHANGE,
                    window,
                    OBJID_WINDOW,
                    CHILDID_SELF as i32,
                );
            }
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn mpv_wait_event(player: Player, timeout: f64) -> *mut Event {
    let Some(api) = api() else { return null_mut() };
    let event = unsafe { (api.wait)(player, timeout) };
    // The event belongs to mpv until this client's next wait. Nuvio still
    // receives the original event and retains control of the playback loop.
    if let Some(data) = unsafe { event.as_ref() } {
        match data.id {
            1 | 6 | 7 => api.report(player, false), // shutdown, start-file, end-file
            8 | 17 | 21 => api.report(player, true), // file-loaded, reconfig, restart
            22 if data.userdata == OBSERVER => api.report(player, true),
            _ => {}
        }
    }
    event
}

#[unsafe(no_mangle)]
unsafe extern "C" fn mpv_terminate_destroy(player: Player) {
    if let Some(api) = api() {
        if !player.is_null()
            && let Some(hwnd) = api.container(player)
        {
            unsafe { RemovePropW(hwnd, PROPERTY) };
        }
        unsafe { (api.destroy)(player) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_positive_transfer_evidence() {
        assert_eq!(classify(b"pq"), 1);
        assert_eq!(classify(b"hlg"), 1);
        for transfer in [b"bt.1886".as_slice(), b"srgb", b"unknown", b""] {
            assert_eq!(classify(transfer), 2);
        }
    }
}
