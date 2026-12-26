// Opt-in, one normal close request for one already-running desktop app per game.
// Wait for game exit rather than restarting when the user switches windows.
use super::*;
use std::{fs::File, os::windows::fs::MetadataExt};

struct Running {
    process: OwnedHandle,
    window: HWND,
    path: String,
}
fn find(path: &str) -> Option<Running> {
    struct Search<'a> {
        path: &'a str,
        found: Option<Running>,
        remaining: u32,
    }
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
        let s = unsafe { &mut *(data as *mut Search<'_>) };
        s.remaining -= 1;
        let process = pid(window);
        if process != 0
            && process != unsafe { GetCurrentProcessId() }
            && unsafe {
                IsWindowVisible(window) != 0
                    && GetWindow(window, GW_OWNER).is_null()
                    && window != GetShellWindow()
            }
        {
            let h =
                unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, process) };
            if !h.is_null() {
                let handle = unsafe { OwnedHandle::from_raw_handle(h) };
                if let Some(actual) = executable(h)
                    && super::super::same_path(s.path, &actual)
                {
                    s.found = Some(Running {
                        process: handle,
                        window,
                        path: actual,
                    });
                    return 0;
                }
            }
        }
        i32::from(s.remaining != 0)
    }
    let mut search = Search {
        path,
        found: None,
        remaining: 512,
    };
    unsafe {
        EnumWindows(Some(visit), (&raw mut search) as LPARAM);
    }
    search.found
}
fn stamp(path: &str) -> Option<(u64, u64, u64)> {
    let m = File::open(path).ok()?.metadata().ok()?;
    Some((m.len(), m.creation_time(), m.last_write_time()))
}
pub(super) struct Session {
    owner: u32,
    game: OwnedHandle,
    wait: HANDLE,
    previous: Running,
    reopen: Option<(u64, u64, u64)>,
}
impl Session {
    pub(super) fn start(
        agent: HWND,
        owner: u32,
        game_path: &str,
        target: &str,
        reopen: bool,
    ) -> Option<Self> {
        if super::super::same_path(game_path, target)
            || !super::super::game_mode::allowed_target(target)
        {
            return None;
        }
        let running = find(target)?;
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, owner) };
        if h.is_null() {
            return None;
        }
        let game = unsafe { OwnedHandle::from_raw_handle(h) };
        if !super::super::same_path(&executable(h)?, game_path)
            || pid(unsafe { GetForegroundWindow() }) != owner
        {
            return None;
        }
        let mut wait = null_mut();
        if unsafe {
            RegisterWaitForSingleObject(
                &mut wait,
                h,
                Some(on_exit),
                agent.cast(),
                INFINITE,
                WT_EXECUTEONLYONCE,
            )
        } == 0
        {
            return None;
        }
        let mut session = Self {
            owner,
            game,
            wait,
            previous: running,
            reopen: None,
        };
        let r = &session.previous;
        if pid(r.window) != unsafe { GetProcessId(r.process.as_raw_handle()) }
            || unsafe { PostMessageW(r.window, WM_CLOSE, 0, 0) } == 0
        {
            return None;
        }
        if reopen {
            session.reopen = stamp(&r.path)
        }
        Some(session)
    }
    pub(super) fn matches(&self, owner: u32) -> bool {
        self.owner == owner
    }
    pub(super) fn finished(&self) -> bool {
        unsafe { WaitForSingleObject(self.game.as_raw_handle(), 0) == WAIT_OBJECT_0 }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            UnregisterWaitEx(self.wait, INVALID_HANDLE_VALUE);
        }
        let r = &self.previous;
        if let Some(original) = self.reopen
            && unsafe { WaitForSingleObject(r.process.as_raw_handle(), 0) } == WAIT_OBJECT_0
            && stamp(&r.path) == Some(original)
            && find(&r.path).is_none()
        {
            let _ = Command::new(&r.path).spawn();
        }
    }
}
