// Power requests are owned independently from the foreground guard and the Workbench timer.
use super::*;
use windows::{
    Foundation::TypedEventHandler,
    Media::{
        Control::{
            GlobalSystemMediaTransportControlsSession as Session,
            GlobalSystemMediaTransportControlsSessionManager as Manager,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as State,
        },
        MediaPlaybackType,
    },
    Win32::System::WinRT::{RO_INIT_SINGLETHREADED, RoInitialize, RoUninitialize},
};
use windows_sys::Win32::System::Power::*;
pub(super) const MEDIA_CHANGED: u32 = WM_APP + 20;
pub(super) const APP_EXIT: u32 = WM_APP + 21;
struct Request(OwnedHandle);
impl Request {
    fn start() -> Option<Self> {
        let mut text = "RockyKit playback or application rule\0"
            .encode_utf16()
            .collect::<Vec<_>>();
        let reason = REASON_CONTEXT {
            Version: 0,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: text.as_mut_ptr(),
            },
        };
        unsafe {
            let h = PowerCreateRequest(&reason);
            if h.is_null() || h == INVALID_HANDLE_VALUE {
                return None;
            }
            let handle = OwnedHandle::from_raw_handle(h);
            if PowerSetRequest(h, PowerRequestSystemRequired) == 0 {
                return None;
            }
            if PowerSetRequest(h, PowerRequestDisplayRequired) == 0 {
                PowerClearRequest(h, PowerRequestSystemRequired);
                return None;
            }
            Some(Self(handle))
        }
    }
}
impl Drop for Request {
    fn drop(&mut self) {
        unsafe {
            PowerClearRequest(self.0.as_raw_handle(), PowerRequestDisplayRequired);
            PowerClearRequest(self.0.as_raw_handle(), PowerRequestSystemRequired);
        }
    }
}
struct Runtime;
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
struct Media {
    hwnd: usize,
    pending: Receiver<Manager>,
    manager: Option<(Manager, i64)>,
    session: Option<(Session, i64)>,
    _runtime: Runtime,
}
impl Media {
    fn start(hwnd: HWND) -> Option<Self> {
        unsafe { RoInitialize(RO_INIT_SINGLETHREADED).ok()? }
        let runtime = Runtime;
        let (send, pending) = mpsc::sync_channel(1);
        let hwnd = hwnd as usize;
        Manager::RequestAsync()
            .ok()?
            .when(move |result| {
                if let Ok(manager) = result
                    && send.send(manager).is_ok()
                {
                    unsafe {
                        PostMessageW(hwnd as HWND, MEDIA_CHANGED, 1, 0);
                    }
                }
            })
            .ok()?;
        Some(Self {
            hwnd,
            pending,
            manager: None,
            session: None,
            _runtime: runtime,
        })
    }
    fn disconnect(&mut self) {
        if let Some((session, token)) = self.session.take() {
            let _ = session.RemovePlaybackInfoChanged(token);
        }
    }
    fn update(&mut self, rebind: bool) -> Option<bool> {
        let hwnd = self.hwnd;
        if let Ok(manager) = self.pending.try_recv() {
            let token = manager
                .CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                    unsafe {
                        PostMessageW(hwnd as HWND, MEDIA_CHANGED, 1, 0);
                    }
                    Ok(())
                }))
                .ok()?;
            self.manager = Some((manager, token));
        }
        if rebind {
            self.disconnect();
            let session = self.manager.as_ref()?.0.GetCurrentSession().ok()?;
            let token = session
                .PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                    unsafe {
                        PostMessageW(hwnd as HWND, MEDIA_CHANGED, 0, 0);
                    }
                    Ok(())
                }))
                .ok()?;
            self.session = Some((session, token));
        }
        let info = self.session.as_ref()?.0.GetPlaybackInfo().ok()?;
        Some(
            info.PlaybackStatus().ok()? == State::Playing
                && info.PlaybackType().ok()?.Value().ok()? == MediaPlaybackType::Video,
        )
    }
}
impl Drop for Media {
    fn drop(&mut self) {
        self.disconnect();
        if let Some((manager, token)) = self.manager.take() {
            let _ = manager.RemoveCurrentSessionChanged(token);
        }
    }
}
unsafe extern "system" fn exit(hwnd: *mut c_void, _: bool) {
    unsafe {
        PostMessageW(hwnd, APP_EXIT, 0, 0);
    }
}
struct App {
    pid: u32,
    handle: OwnedHandle,
    wait: HANDLE,
}
impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            UnregisterWaitEx(self.wait, INVALID_HANDLE_VALUE);
        }
    }
}
#[derive(Default)]
pub(super) struct Awake {
    movies: bool,
    detected: bool,
    session_playing: bool,
    media: Option<Media>,
    pub(super) applications: bool,
    apps: Vec<App>,
    request: Option<Request>,
}
impl Awake {
    pub(super) fn configure(&mut self, hwnd: HWND, prefs: &Preferences, closing: bool) {
        let rules = &prefs.rules;
        self.movies = !closing && rules.enabled && rules.movies;
        if self.movies {
            if self.media.is_none() {
                self.media = Media::start(hwnd)
            }
        } else {
            self.session_playing = false;
            self.media = None;
            self.detected = false;
        }
        self.applications = !closing && rules.has_running();
        // Preserve a running app's lease across unrelated changes, even when minimized.
        self.apps.retain(|app| {
            self.applications
                && executable(app.handle.as_raw_handle())
                    .is_some_and(|path| rules.keeps_running(&path))
        });
        self.sync();
    }
    pub(super) fn playback(&mut self, active: bool) {
        if self.movies && active != self.detected {
            self.detected = active;
            self.sync()
        }
    }
    pub(super) fn changed(&mut self, rebind: bool) {
        self.session_playing = self
            .media
            .as_mut()
            .and_then(|v| v.update(rebind))
            .unwrap_or(false);
        self.sync()
    }
    pub(super) fn reap(&mut self) {
        self.apps.retain(|app| {
            let state = unsafe { WaitForSingleObject(app.handle.as_raw_handle(), 0) };
            state == windows_sys::Win32::Foundation::WAIT_TIMEOUT
        });
        self.sync()
    }
    pub(super) fn attach(&mut self, hwnd: HWND, pid: u32, prefs: &Preferences) {
        if !self.applications
            || self.apps.len() >= MAX_WATCHES
            || self.apps.iter().any(|a| a.pid == pid)
        {
            return;
        }
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) };
        if h.is_null() {
            return;
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(h) };
        if !executable(h).is_some_and(|path| prefs.rules.keeps_running(&path)) {
            return;
        }
        let mut wait = null_mut();
        if unsafe {
            RegisterWaitForSingleObject(
                &mut wait,
                h,
                Some(exit),
                hwnd,
                INFINITE,
                WT_EXECUTEONLYONCE,
            )
        } != 0
        {
            self.apps.push(App { pid, handle, wait });
            self.sync()
        }
    }
    fn needed(&self) -> bool {
        !self.apps.is_empty() || self.movies && (self.detected || self.session_playing)
    }
    fn sync(&mut self) {
        if !self.needed() {
            self.request = None
        } else if self.request.is_none() {
            self.request = Request::start()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playback_requires_opt_in_and_releases_after_both_signals_stop() {
        let mut awake = Awake {
            detected: true,
            ..Default::default()
        };
        assert!(!awake.needed());
        awake.movies = true;
        assert!(awake.needed());
        awake.session_playing = true;
        awake.detected = false;
        assert!(awake.needed());
        awake.session_playing = false;
        assert!(!awake.needed());
    }
}
