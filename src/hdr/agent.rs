// The foreground hook and CCD workflow are based on Huedra. See THIRD-PARTY-NOTICES.md.
use super::{Action, Ownership, Player, Preferences, display, same_path, signal::Listener};
use std::{
    cell::Cell,
    collections::BTreeSet,
    ffi::c_void,
    io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_ALREADY_EXISTS, ERROR_TIMEOUT, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE,
            LPARAM, LRESULT, POINT, WAIT_OBJECT_0, WPARAM,
        },
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

#[cfg(not(test))]
const CLASS: *const u16 = w!("RockyKit.HdrAgent.v1");
#[cfg(test)]
const CLASS: *const u16 = w!("RockyKit.HdrAgent.Test.v1");
#[cfg(not(test))]
const MUTEX: *const u16 = w!("Local\\RockyKit.HdrAgent.v1");
#[cfg(test)]
const MUTEX: *const u16 = w!("Local\\RockyKit.HdrAgent.Test.v1");
const SIGNAL: *const u16 = w!("RockyKit.HdrSource.v1");
const REFRESH: u32 = WM_APP + 1;
const RELOAD: u32 = WM_APP + 2;
const STOP: u32 = WM_APP + 3;
const STATUS: u32 = WM_APP + 4;
const TRAY: u32 = WM_APP + 5;
const TRAY_RECREATE: u32 = WM_APP + 6;
const PLAYBACK_SIGNAL: u32 = WM_APP + 7;
const DEBOUNCE: usize = 1;
const SYNCHRONIZE: u32 = 0x0010_0000;
const MAX_WATCHES: usize = 32;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum Status {
    #[default]
    Watching,
    Active,
    Paused,
    Unsupported,
    Error,
}

thread_local! {
    static AGENT_WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static CURRENT_STATUS: Cell<Status> = const { Cell::new(Status::Watching) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

pub fn window() -> HWND {
    unsafe { FindWindowW(CLASS, null()) }
}

pub fn status() -> Option<Status> {
    let hwnd = window();
    if hwnd.is_null() {
        return None;
    }
    let mut result = 0;
    let sent = unsafe {
        SendMessageTimeoutW(
            hwnd,
            STATUS,
            0,
            0,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            120,
            &mut result,
        )
    };
    Some(if sent == 0 {
        Status::Error
    } else {
        match result {
            0 => Status::Watching,
            1 => Status::Active,
            2 => Status::Paused,
            3 => Status::Unsupported,
            _ => Status::Error,
        }
    })
}

pub fn apply(enabled: bool) -> io::Result<()> {
    let hwnd = window();
    if !hwnd.is_null() {
        if unsafe { PostMessageW(hwnd, RELOAD, 0, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
    } else if enabled {
        let executable = std::env::current_exe()?;
        Command::new(executable).arg("--hdr-agent").spawn()?;
    }
    Ok(())
}

pub fn request_refresh() {
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, REFRESH, 1, 0) };
    }
}

struct Hook(HWINEVENTHOOK);

impl Hook {
    fn install(event: u32, pid: u32) -> Option<Self> {
        let hook = unsafe {
            SetWinEventHook(
                event,
                event,
                null_mut(),
                Some(on_event),
                pid,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        (!hook.is_null()).then_some(Self(hook))
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        unsafe { UnhookWinEvent(self.0) };
    }
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if hwnd.is_null() || object != 0 || child != 0 {
        return;
    }
    // Avoid location notifications for moving controls inside a watched player.
    if event != EVENT_OBJECT_DESTROY
        && event != EVENT_SYSTEM_FOREGROUND
        && unsafe { GetAncestor(hwnd, GA_ROOT) } != hwnd
        && !(event == EVENT_OBJECT_NAMECHANGE && direct_signal(hwnd).is_some())
    {
        return;
    }
    AGENT_WINDOW.with(|agent| {
        unsafe { PostMessageW(agent.get(), REFRESH, 0, 0) };
    });
}

unsafe extern "system" fn on_exit(context: *mut c_void, _: bool) {
    unsafe { PostMessageW(context, REFRESH, 0, 0) };
}

fn pid(hwnd: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    process
}

fn executable(process: HANDLE) -> Option<String> {
    let mut path = [0u16; 32_768];
    let mut size = path.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size) } == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&path[..size as usize]))
}

fn title(hwnd: HWND) -> String {
    let mut buffer = [0u16; 2048];
    let len = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

fn direct_signal(hwnd: HWND) -> Option<bool> {
    // An opt-in player bridge publishes a one-word flag on its own top-level window.
    match unsafe { GetPropW(hwnd, SIGNAL) } as usize {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

fn format_signal(hwnd: HWND, player: Player) -> Option<bool> {
    let direct = direct_signal(hwnd);
    if direct.is_some() || player != Player::Nuvio {
        return direct;
    }
    struct Children {
        remaining: usize,
        pid: u32,
        signal: Option<bool>,
    }
    unsafe extern "system" fn child(hwnd: HWND, param: LPARAM) -> i32 {
        let state = unsafe { &mut *(param as *mut Children) };
        state.remaining -= 1;
        if pid(hwnd) == state.pid {
            if let Some(signal) = direct_signal(hwnd) {
                state.signal = Some(signal || state.signal == Some(true));
            }
        }
        i32::from(state.remaining != 0 && state.signal != Some(true))
    }
    let mut state = Children {
        remaining: 256,
        pid: pid(hwnd),
        signal: None,
    };
    unsafe { EnumChildWindows(hwnd, Some(child), (&raw mut state) as LPARAM) };
    state.signal
}

struct ProcessWatch {
    handle: OwnedHandle,
    wait: HANDLE,
    _hooks: Vec<Hook>,
    pid: u32,
    path: String,
    player: Option<Player>,
    playback_signal: Option<bool>,
    window: HWND,
    monitor: Option<String>,
}

impl ProcessWatch {
    fn finished(&self) -> bool {
        unsafe { WaitForSingleObject(self.handle.as_raw_handle(), 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for ProcessWatch {
    fn drop(&mut self) {
        // Wait for any callback that is posting to our window before tearing it down.
        unsafe { UnregisterWaitEx(self.wait, INVALID_HANDLE_VALUE) };
    }
}

struct Agent {
    hwnd: HWND,
    prefs_path: PathBuf,
    prefs: Preferences,
    foreground_hook: Option<Hook>,
    video_listener: Option<Listener>,
    watches: Vec<ProcessWatch>,
    ownership: Ownership,
    foreground: HWND,
    demand: BTreeSet<String>,
    paused: bool,
    stopping: bool,
    timer: bool,
    force: bool,
    status: Status,
    tray_active: bool,
}

impl Agent {
    fn remember_foreground(&mut self) {
        if self.prefs.video_disabled && self.prefs.games.is_empty() {
            return;
        }
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() || self.foreground == hwnd {
            return;
        }
        let pid = pid(hwnd);
        if pid == 0 {
            return;
        }
        self.foreground = hwnd;
        if let Some(watch) = self.watches.iter_mut().find(|watch| watch.pid == pid) {
            watch.window = hwnd;
            return;
        }
        if self.watches.len() >= MAX_WATCHES {
            return;
        }
        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            return;
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        let Some(path) = executable(handle.as_raw_handle()) else {
            return;
        };
        let player = if self.prefs.video_disabled {
            None
        } else {
            Path::new(&path)
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(Player::from_exe)
        };
        if player.is_none() && !self.prefs.games.iter().any(|entry| same_path(entry, &path)) {
            return;
        }
        let mut wait = null_mut();
        if unsafe {
            RegisterWaitForSingleObject(
                &mut wait,
                handle.as_raw_handle(),
                Some(on_exit),
                self.hwnd.cast(),
                INFINITE,
                WT_EXECUTEONLYONCE,
            )
        } == 0
        {
            return;
        }
        let hooks = [
            EVENT_OBJECT_NAMECHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_DESTROY,
            EVENT_SYSTEM_MINIMIZEEND,
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_HIDE,
        ]
        .into_iter()
        .filter_map(|event| Hook::install(event, pid))
        .collect();
        self.watches.push(ProcessWatch {
            handle,
            wait,
            _hooks: hooks,
            pid,
            path,
            player,
            playback_signal: None,
            window: hwnd,
            monitor: None,
        });
    }

    fn refresh(&mut self, force: bool) {
        let before = self.watches.len();
        self.watches.retain(|watch| !watch.finished());
        if self.watches.len() != before {
            self.foreground = null_mut();
        }
        if self.paused || self.stopping {
            // No watched-app events are needed while paused. Resume starts from the foreground.
            self.watches.clear();
            self.foreground = null_mut();
        } else {
            self.remember_foreground();
        }
        let mut wanted = BTreeSet::new();
        for watch in &mut self.watches {
            let game = self
                .prefs
                .games
                .iter()
                .any(|entry| same_path(entry, &watch.path));
            let alive = pid(watch.window) == watch.pid;
            let visible = alive
                && unsafe { IsWindowVisible(watch.window) != 0 && IsIconic(watch.window) == 0 };
            // Prefer authoritative metadata and skip title reads until an opted-in application is relevant.
            let hdr_video = !self.prefs.video_disabled
                && visible
                && watch.player.is_some_and(|player| {
                    let signal = format_signal(watch.window, player).or(watch.playback_signal);
                    let title = if signal.is_none()
                        && (self.prefs.title_hints
                            || matches!(player, Player::Mpv | Player::Browser))
                    {
                        title(watch.window)
                    } else {
                        String::new()
                    };
                    player.requests_hdr(signal, &title, self.prefs.title_hints)
                });
            if (game && alive) || hdr_video {
                if visible {
                    watch.monitor = display::for_window(watch.window);
                }
                if let Some(gdi) = &watch.monitor {
                    wanted.insert(gdi.clone());
                }
            }
        }
        if !force && self.demand == wanted {
            return;
        }
        self.demand = wanted;
        if self.demand.is_empty() && self.ownership.is_empty() {
            self.ownership.retain_requests(&BTreeSet::new());
            self.set_status(if self.paused {
                Status::Paused
            } else {
                Status::Watching
            });
            return;
        }
        let Ok(displays) = display::list() else {
            self.set_status(Status::Error);
            return;
        };
        let requested = displays
            .iter()
            .filter(|display| self.demand.contains(&display.gdi))
            .map(|display| display.stable_id.clone())
            .collect::<BTreeSet<_>>();
        self.ownership.retain_requests(&requested);
        let mut failed = false;
        let mut active = false;
        let now = Instant::now();
        for display in displays {
            let wanted = requested.contains(&display.stable_id);
            let operation = self
                .ownership
                .action(&display.stable_id, display.enabled, wanted, now);
            if let Some(operation) = operation {
                let enable = operation == Action::Enable;
                let result = display.set(enable);
                // A concurrent manual switch can make an enable unnecessary.
                // An accepted request can also take effect after verification times out.
                match (operation, result) {
                    (Action::Enable, Ok(false)) => {}
                    (Action::Enable, Err(ERROR_TIMEOUT)) => {
                        self.ownership
                            .finished(&display.stable_id, operation, true, now);
                    }
                    _ => {
                        self.ownership
                            .finished(&display.stable_id, operation, result.is_ok(), now)
                    }
                }
                failed |= result.is_err();
                active |= result.is_ok() && enable;
            } else {
                active |= wanted && display.enabled;
            }
        }
        self.set_status(
            if failed || self.demand.is_empty() && !self.ownership.is_empty() {
                Status::Error
            } else if self.paused {
                Status::Paused
            } else if active {
                Status::Active
            } else if !self.demand.is_empty() && requested.is_empty() {
                Status::Unsupported
            } else {
                Status::Watching
            },
        );
    }

    fn set_status(&mut self, status: Status) {
        if self.status != status {
            self.status = status;
            CURRENT_STATUS.set(status);
            if self.tray_active {
                self.tray_active = tray_icon(self.hwnd, status, NIM_MODIFY);
            }
        }
    }

    fn schedule(&mut self, force: bool) {
        self.force |= force;
        if !self.timer {
            self.timer = unsafe { SetTimer(self.hwnd, DEBOUNCE, 150, None) } != 0;
            if !self.timer {
                let force = std::mem::take(&mut self.force);
                self.refresh(force);
            }
        }
    }

    fn command(&mut self, command: u32) {
        match command {
            1 => {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = Command::new(exe).arg("--system").spawn();
                }
            }
            2 => {
                self.paused = !self.paused;
                self.foreground_hook = if self.paused {
                    None
                } else {
                    Hook::install(EVENT_SYSTEM_FOREGROUND, 0)
                };
                self.ownership.clear_overrides();
                self.refresh(true);
                if !self.paused && self.foreground_hook.is_none() {
                    self.set_status(Status::Error);
                }
            }
            3 => {
                self.stopping = true;
                self.refresh(true);
            }
            _ => {}
        }
    }

    fn playback_signal(&mut self, pid: u32, hdr: bool) {
        if self.prefs.video_disabled || self.paused || self.stopping {
            return;
        }
        self.remember_foreground();
        if let Some(watch) = self.watches.iter_mut().find(|watch| {
            watch.pid == pid
                && matches!(watch.player, Some(Player::Stremio | Player::Nuvio))
                && !watch.finished()
        }) && watch.playback_signal != Some(hdr)
        {
            watch.playback_signal = Some(hdr);
            self.schedule(false);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == STATUS {
        return CURRENT_STATUS.get() as LRESULT;
    }
    if msg == WM_DISPLAYCHANGE || msg == WM_POWERBROADCAST || msg == WM_SETTINGCHANGE {
        unsafe { PostMessageW(hwnd, REFRESH, 1, 0) };
    } else if msg == WM_CLOSE || msg == WM_ENDSESSION && w != 0 {
        unsafe { PostMessageW(hwnd, STOP, 0, 0) };
        return 0;
    } else if TASKBAR_CREATED.get() != 0 && msg == TASKBAR_CREATED.get() {
        unsafe { PostMessageW(hwnd, TRAY_RECREATE, 0, 0) };
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

fn tray_icon(hwnd: HWND, status: Status, operation: u32) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: unsafe { LoadIconW(GetModuleHandleW(null()), 1usize as *const u16) },
        ..Default::default()
    };
    if data.hIcon.is_null() {
        data.hIcon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
    }
    let label = match status {
        Status::Watching => "RockyKit · Watching for HDR",
        Status::Active => "RockyKit · HDR requested",
        Status::Paused => "RockyKit · HDR paused",
        Status::Unsupported => "RockyKit · Display does not support HDR",
        Status::Error => "RockyKit · HDR operation needs attention",
    };
    for (dest, ch) in data.szTip.iter_mut().zip(label.encode_utf16()) {
        *dest = ch;
    }
    unsafe { Shell_NotifyIconW(operation, &data) != 0 }
}

fn tray_menu(hwnd: HWND, paused: bool) -> u32 {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        AppendMenuW(menu, MF_STRING, 1, w!("Open RockyKit System"));
        AppendMenuW(
            menu,
            MF_STRING,
            2,
            if paused {
                w!("Resume HDR switching")
            } else {
                w!("Pause HDR switching")
            },
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, 3, w!("Restore HDR and quit"));
        let mut at = POINT::default();
        GetCursorPos(&mut at);
        SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            at.x,
            at.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        command as u32
    }
}

pub fn run(path: &Path) -> io::Result<()> {
    let prefs = Preferences::load(path);
    if !prefs.enabled {
        return Ok(());
    }
    let mutex = unsafe { CreateMutexW(null(), 0, MUTEX) };
    if mutex.is_null() {
        return Err(io::Error::last_os_error());
    }
    let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let _mutex = unsafe { OwnedHandle::from_raw_handle(mutex) };
    if already_running {
        let existing = window();
        if !existing.is_null() {
            unsafe { PostMessageW(existing, RELOAD, 0, 0) };
        }
        return Ok(());
    }
    let instance = unsafe { GetModuleHandleW(null()) };
    let registered = unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        })
    };
    if registered == 0 {
        return Err(io::Error::last_os_error());
    }
    TASKBAR_CREATED.set(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            CLASS,
            w!("RockyKit HDR agent"),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err(io::Error::last_os_error());
    }
    AGENT_WINDOW.set(hwnd);
    CURRENT_STATUS.set(Status::Watching);
    let refresh_hook = Hook::install(EVENT_SYSTEM_FOREGROUND, 0);
    if refresh_hook.is_none() {
        AGENT_WINDOW.set(null_mut());
        unsafe { DestroyWindow(hwnd) };
        return Err(io::Error::other(
            "Windows could not start the HDR foreground watcher.",
        ));
    }
    // TaskbarCreated lets us register the icon when Explorer is ready or restarts.
    let tray_active = tray_icon(hwnd, Status::Watching, NIM_ADD);
    let video_listener = if prefs.video_disabled {
        None
    } else {
        Listener::start(path, hwnd, PLAYBACK_SIGNAL).ok()
    };
    let mut agent = Agent {
        hwnd,
        prefs_path: path.to_owned(),
        prefs,
        foreground_hook: refresh_hook,
        video_listener,
        watches: Vec::new(),
        ownership: Ownership::default(),
        foreground: null_mut(),
        demand: BTreeSet::new(),
        paused: false,
        stopping: false,
        timer: false,
        force: false,
        status: Status::Watching,
        tray_active,
    };
    agent.refresh(true);
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        match message.message {
            REFRESH => {
                let force = message.wParam != 0;
                if force && !agent.tray_active {
                    agent.tray_active = tray_icon(hwnd, agent.status, NIM_ADD);
                }
                agent.schedule(force);
            }
            WM_TIMER if message.wParam == DEBOUNCE => {
                unsafe { KillTimer(hwnd, DEBOUNCE) };
                agent.timer = false;
                let force = std::mem::take(&mut agent.force);
                agent.refresh(force);
            }
            RELOAD => {
                let prefs = Preferences::load(&agent.prefs_path);
                if agent.prefs.video_disabled && !prefs.video_disabled {
                    agent.watches.retain(|watch| watch.player.is_some());
                }
                agent.prefs = prefs;
                agent.stopping = !agent.prefs.enabled;
                if agent.prefs.video_disabled || agent.stopping {
                    agent.video_listener = None;
                    for watch in &mut agent.watches {
                        watch.playback_signal = None;
                    }
                } else if agent.video_listener.is_none() {
                    agent.video_listener =
                        Listener::start(&agent.prefs_path, hwnd, PLAYBACK_SIGNAL).ok();
                }
                agent.foreground = null_mut();
                agent.refresh(true);
            }
            STOP => agent.command(3),
            PLAYBACK_SIGNAL if matches!(message.lParam, 1 | 2) => {
                agent.playback_signal(message.wParam as u32, message.lParam == 1);
            }
            TRAY_RECREATE => {
                agent.tray_active = tray_icon(hwnd, agent.status, NIM_ADD);
            }
            TRAY => {
                if message.lParam as u32 == WM_LBUTTONUP || message.lParam as u32 == WM_RBUTTONUP {
                    let command = tray_menu(hwnd, agent.paused);
                    agent.command(command);
                }
            }
            _ => unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            },
        }
        if agent.stopping && agent.ownership.is_empty() {
            break;
        }
    }
    agent.stopping = true;
    agent.refresh(true);
    drop(agent);
    tray_icon(hwnd, Status::Watching, NIM_DELETE);
    AGENT_WINDOW.set(null_mut());
    unsafe { DestroyWindow(hwnd) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread, time::Duration};
    use windows_sys::Win32::Foundation::FILETIME;

    fn cpu_time(thread: HANDLE) -> u64 {
        let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
        assert_ne!(
            unsafe { GetThreadTimes(thread, &mut created, &mut exited, &mut kernel, &mut user) },
            0
        );
        let ticks =
            |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        ticks(kernel) + ticks(user)
    }

    #[test]
    #[ignore = "requires the Windows notification area"]
    fn tray_agent_accepts_status_refresh_and_stop_in_a_desktop_session() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("hdr-v1.json");
        Preferences {
            enabled: true,
            video_disabled: true,
            ..Default::default()
        }
        .save(&path)
        .unwrap();
        let host = thread::spawn(move || run(&path));
        let deadline = Instant::now() + Duration::from_secs(4);
        while status() != Some(Status::Watching) && !host.is_finished() && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(20));
        }
        let hwnd = window();
        if hwnd.is_null() {
            if host.is_finished() {
                host.join().unwrap().unwrap();
            }
            panic!("The test notification-area window did not start.");
        }
        let first_status = status();
        let thread_id = unsafe { GetWindowThreadProcessId(hwnd, null_mut()) };
        let handle = unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, thread_id) };
        assert!(!handle.is_null());
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        let before = cpu_time(handle.as_raw_handle());
        let start = Instant::now();
        thread::sleep(Duration::from_secs(2));
        let idle_ticks = cpu_time(handle.as_raw_handle()) - before;
        println!(
            "HDR watcher thread: {:.3} ms CPU over {:.2} s idle",
            idle_ticks as f64 / 10_000.0,
            start.elapsed().as_secs_f64()
        );
        let advertised = unsafe { SetPropW(hwnd, SIGNAL, 1usize as HANDLE) } != 0;
        let detected = direct_signal(hwnd);
        unsafe { RemovePropW(hwnd, SIGNAL) };
        request_refresh();
        unsafe { PostMessageW(hwnd, STOP, 0, 0) };
        host.join().unwrap().unwrap();
        assert!(first_status == Some(Status::Watching));
        assert!(advertised);
        assert_eq!(detected, Some(true));
        assert!(window().is_null());
    }
}
