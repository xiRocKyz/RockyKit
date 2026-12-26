// The foreground hook and CCD workflow are based on Huedra. See THIRD-PARTY-NOTICES.md.
use super::{
    Action, Mode, Ownership, Player, Preferences, StreamingSite, display, library,
    signal::Listener, startup,
};
use crate::utility::events;
use hdr_core::shortcut::{Modifiers, Shortcut};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    ffi::c_void,
    io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER, GetLastError, HANDLE, HWND,
            INVALID_HANDLE_VALUE, LPARAM, LRESULT, POINT, WAIT_OBJECT_0, WPARAM,
        },
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC},
            Input::KeyboardAndMouse::{
                MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
                UnregisterHotKey,
            },
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIM_SETFOCUS, NIM_SETVERSION, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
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
#[cfg(not(test))]
const WORKBENCH: *const u16 = w!("Local\\RockyKit.Workbench.v1");
#[cfg(test)]
const WORKBENCH: *const u16 = w!("Local\\RockyKit.Workbench.Test.v1");
const SIGNAL: *const u16 = w!("RockyKit.HdrSource.v1");
const REFRESH: u32 = WM_APP + 1;
const RELOAD: u32 = WM_APP + 2;
const STOP: u32 = WM_APP + 3;
const STATUS: u32 = WM_APP + 4;
const TRAY: u32 = WM_APP + 5;
const TRAY_RECREATE: u32 = WM_APP + 6;
const PLAYBACK_SIGNAL: u32 = WM_APP + 7;
const PRELAUNCH: u32 = WM_APP + 8;
const SHORTCUT_STATUS: u32 = WM_APP + 9;
const VISIBLE_WINDOW: u32 = WM_APP + 10;
const TRAY_OPEN: u32 = WM_APP + 11;
const TRAY_COMMAND: u32 = WM_APP + 12;
const GAME_LIBRARY_READY: u32 = WM_APP + 13;
const GAME_FOCUS: u32 = WM_APP + 14;
const MODE_LIBRARY_READY: u32 = WM_APP + 15;
const GUARD_STATUS: u32 = WM_APP + 16;
const SOURCE_STATUS: u32 = WM_APP + 17;
const AUDIO_STATUS: u32 = WM_APP + 22;
const TRAY_ICON: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1; // shellapi.h combines NIN_SELECT with NINF_KEY.
const DEBOUNCE: usize = 1;
const GAME_TIMING: usize = 2;
const PAUSE_TIMER: usize = 3;
const NUVIO_PLAYBACK_TIMER: usize = 4;
const PAD_TIMER: usize = 5;
const NUVIO_PLAYBACK_INTERVAL_MS: u32 = 1_500;
const SYNCHRONIZE: u32 = 0x0010_0000;
const MAX_WATCHES: usize = 32;
const OPEN_SYSTEM: u32 = 1;
const PAUSE: u32 = 2;
const QUIT: u32 = 3;
const HOTKEY_HDR: u32 = 4;
const HOTKEY_MODE: u32 = 5;
const FORGET_GAME: u32 = 6;
const SWITCH_HDR: u32 = 16;
const SWITCH_STARTUP: u32 = 17;
const SWITCH_SHORTCUTS: u32 = 18;
const SWITCH_VIDEO: u32 = 19;
const SWITCH_LABELS: u32 = 20;
const SWITCH_FULLSCREEN: u32 = 21;
const SWITCH_RTX_VIDEO: u32 = 22;
const SWITCH_STEAM: u32 = 23;
const SWITCH_NUVIO: u32 = 24;
const SWITCH_GAME: u32 = 25;
const SWITCH_RULES: u32 = 26;
const AUDIO_MENU: u32 = 27;
const SWITCH_AUDIO_KEYS: u32 = 28;
const CYCLE_OUTPUT: u32 = 29;
const CYCLE_MIC: u32 = 30;
const OPEN_UTILITIES: u32 = 31;
const FIRST_SITE: u32 = 32;
const FIRST_MODE: u32 = 48;
const FIRST_PAUSE: u32 = 56;
const FIRST_DISPLAY: u32 = 128;
const PAUSE_MINUTES: [u32; 4] = [15, 30, 60, 120];

pub(super) fn prelaunch() -> bool {
    let hwnd = window();
    !hwnd.is_null() && unsafe { PostMessageW(hwnd, PRELAUNCH, std::process::id() as usize, 0) != 0 }
}

const SHORTCUTS: [u32; 3] = [HOTKEY_HDR, HOTKEY_MODE, PAUSE];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum Status {
    #[default]
    Watching,
    Active,
    Paused,
    Unsupported,
    Error,
    Off,
    NuvioFormatUnavailable,
}

thread_local! {
    static AGENT_WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static CURRENT_STATUS: Cell<Status> = const { Cell::new(Status::Watching) };
    static SOURCES:Cell<usize>=const{Cell::new(0)};
    static DISPLAY_RESULT:Cell<usize>=const{Cell::new(0)};
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static EVENT_PENDING: Cell<bool> = const { Cell::new(false) };
    static SHORTCUT_MASK: Cell<u8> = const { Cell::new(0) };
    static AUDIO_READY: Cell<bool> = const { Cell::new(false) };
    static GUARD_FAILED: Cell<bool> = const { Cell::new(false) };
    static GUARD_ENABLED: Cell<bool> = const { Cell::new(false) };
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
            5 => Status::Off,
            6 => Status::NuvioFormatUnavailable,
            _ => Status::Error,
        }
    })
}

// Report decisions only. No titles, media locations or process names cross this boundary.
const GAME: usize = 1;
const STEAM: usize = 2;
const TRANSFER: usize = 4;
const FILE_HDR: usize = 8;
const LABEL: usize = 16;
const VIDEO_OVERRIDE: usize = 32;
const REQUIRE_FULLSCREEN: usize = 64;
const SDR: usize = 128;
const UNKNOWN: usize = 256;
const LAUNCH: usize = 512;
const DELAY: usize = 1024;
const MANUAL: usize = 1 << 11;
const REFUSED: usize = 1 << 12;
const TIMEOUT: usize = 1 << 13;
const INVENTORY: usize = 1 << 14;
const EXISTING: usize = 1 << 15;
const RESTORE: usize = 1 << 16;
const GAME_BACKGROUND: usize = 1 << 17;
const ALWAYS: usize = 1 << 18;
fn describe(flags: usize) -> String {
    [
        (GAME, "Game profile"),
        (STEAM, "HDR-ready Steam game"),
        (LAUNCH, "Pre-launch HDR"),
        (DELAY, "Game delay"),
        (TRANSFER, "Player HDR signal"),
        (FILE_HDR, "Local HDR metadata"),
        (LABEL, "HDR media label"),
        (VIDEO_OVERRIDE, "Playback override"),
        (REQUIRE_FULLSCREEN, "Waiting for fullscreen"),
        (SDR, "SDR detected"),
        (UNKNOWN, "Video format unknown"),
        (ALWAYS, "Always HDR mode"),
        (GAME_BACKGROUND, "Game still running in the background"),
        (EXISTING, "HDR already enabled outside RockyKit"),
        (MANUAL, "Keeping your manual display change"),
        (REFUSED, "Windows refused the display change"),
        (TIMEOUT, "Display did not confirm the change in time"),
        (INVENTORY, "Windows could not list displays"),
        (RESTORE, "Previous display state not restored"),
    ]
    .into_iter()
    .filter_map(|(mask, name)| (flags & mask != 0).then_some(name))
    .collect::<Vec<_>>()
    .join(" · ")
}
pub(super) fn sources() -> String {
    let hwnd = window();
    let mut flags = 0;
    if hwnd.is_null()
        || unsafe {
            SendMessageTimeoutW(
                hwnd,
                SOURCE_STATUS,
                0,
                0,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                120,
                &mut flags,
            )
        } == 0
    {
        return String::new();
    }
    describe(flags)
}
pub(crate) fn audio_ready() -> bool {
    let hwnd = window();
    let mut result = 0;
    !hwnd.is_null()
        && unsafe {
            SendMessageTimeoutW(
                hwnd,
                AUDIO_STATUS,
                0,
                0,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                120,
                &mut result,
            )
        } != 0
        && result != 0
}
pub(super) fn shortcuts_ready() -> bool {
    let hwnd = window();
    let mut mask = 0;
    !hwnd.is_null()
        && unsafe {
            SendMessageTimeoutW(
                hwnd,
                SHORTCUT_STATUS,
                0,
                0,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                120,
                &mut mask,
            )
        } != 0
        && mask == 0
}

pub(super) fn game_error() -> bool {
    let hwnd = window();
    let mut result = 0;
    !hwnd.is_null()
        && unsafe {
            SendMessageTimeoutW(
                hwnd,
                GUARD_STATUS,
                0,
                0,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                120,
                &mut result,
            )
        } != 0
        && result != 0
}

pub struct WorkbenchPresence(Option<OwnedHandle>);

impl WorkbenchPresence {
    pub fn start() -> Self {
        let mutex = unsafe { CreateMutexW(null(), 0, WORKBENCH) };
        let presence =
            Self((!mutex.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(mutex) }));
        let _ = apply(true);
        presence
    }
}

impl Drop for WorkbenchPresence {
    fn drop(&mut self) {
        drop(self.0.take());
        reload();
    }
}

fn workbench_open() -> bool {
    let mutex = unsafe { OpenMutexW(SYNCHRONIZE, 0, WORKBENCH) };
    if mutex.is_null() {
        return false;
    }
    drop(unsafe { OwnedHandle::from_raw_handle(mutex) });
    true
}

fn starts_with_windows(path: &Path) -> bool {
    Preferences::path().as_deref() == Some(path) && startup::enabled()
}

fn needs_tray(prefs: &Preferences, startup: bool, workbench: bool) -> bool {
    prefs.enabled
        || prefs.game_mode.enabled
        || prefs.rules.enabled
        || prefs.audio_keys
        || prefs.shortcuts
        || startup
        || workbench
}

fn reload() {
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, RELOAD, 0, 0) };
    }
}

pub fn apply(enabled: bool) -> io::Result<()> {
    let hwnd = window();
    if !hwnd.is_null() {
        if unsafe { PostMessageW(hwnd, RELOAD, 0, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
    } else if enabled
        || workbench_open()
        || Preferences::path().as_deref().is_some_and(|path| {
            needs_tray(&Preferences::load(path), starts_with_windows(path), false)
        })
    {
        let executable = std::env::current_exe()?;
        Command::new(executable).arg("--hdr-agent").spawn()?;
    } else if let Some(path) = Preferences::path() {
        super::player_setup::sync(&path, false, false);
    }
    Ok(())
}

pub fn request_refresh() {
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, REFRESH, 2, 0) };
    }
}

struct Hook(HWINEVENTHOOK);

impl Hook {
    fn install(event: u32, pid: u32) -> Option<Self> {
        Self::with_callback(event, pid, Some(on_event))
    }

    fn with_callback(event: u32, pid: u32, callback: WINEVENTPROC) -> Option<Self> {
        Self::range(event, event, pid, callback)
    }

    fn range(first: u32, last: u32, pid: u32, callback: WINEVENTPROC) -> Option<Self> {
        let hook = unsafe {
            SetWinEventHook(
                first,
                last,
                null_mut(),
                callback,
                pid,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        (!hook.is_null()).then_some(Self(hook))
    }
}

unsafe extern "system" fn on_window_show(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != 0 || child != 0 || hwnd.is_null() {
        return;
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    let relevant = if root == hwnd {
        unsafe {
            IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 && GetWindow(hwnd, GW_OWNER).is_null()
        }
    } else {
        class_is(hwnd, NUVIO_PLAYER_CLASS) || class_is(hwnd, b"mpv")
    };
    if !root.is_null() && relevant {
        unsafe { PostMessageW(AGENT_WINDOW.get(), VISIBLE_WINDOW, root as usize, 0) };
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
    if event == EVENT_SYSTEM_FOREGROUND && GUARD_ENABLED.get() {
        if unsafe { PostMessageW(AGENT_WINDOW.get(), GAME_FOCUS, 0, 0) } != 0 {
            return;
        }
    }
    if EVENT_PENDING.get()
        || hwnd.is_null()
        || child != CHILDID_SELF as i32
        || object != OBJID_WINDOW
            && !(object == OBJID_CLIENT
                && event == EVENT_OBJECT_NAMECHANGE
                && class_is(hwnd, b"mpv"))
    {
        return;
    }
    // Avoid location notifications for moving controls inside a watched player.
    if event != EVENT_OBJECT_DESTROY
        && event != EVENT_SYSTEM_FOREGROUND
        && unsafe { GetAncestor(hwnd, GA_ROOT) } != hwnd
        && !(event == EVENT_OBJECT_NAMECHANGE && direct_signal(hwnd).is_some())
        && !(matches!(
            event,
            EVENT_OBJECT_NAMECHANGE | EVENT_OBJECT_SHOW | EVENT_OBJECT_HIDE
        ) && class_is(hwnd, b"mpv"))
    {
        return;
    }
    if unsafe { PostMessageW(AGENT_WINDOW.get(), REFRESH, 0, 0) } != 0 {
        EVENT_PENDING.set(true);
    }
}

unsafe extern "system" fn on_exit(context: *mut c_void, _: bool) {
    unsafe { PostMessageW(context, REFRESH, 0, 0) };
}

fn pid(hwnd: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    process
}

fn visible_window(hwnd: HWND, process: u32) -> bool {
    !hwnd.is_null()
        && pid(hwnd) == process
        && unsafe { IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 }
}

pub(crate) fn executable(process: HANDLE) -> Option<String> {
    fn read(process: HANDLE, buffer: &mut [u16]) -> Option<String> {
        let mut len = buffer.len() as u32;
        (unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut len) } != 0)
            .then(|| String::from_utf16_lossy(&buffer[..len as usize]))
    }
    read(process, &mut [0; 260]).or_else(|| {
        (unsafe { GetLastError() } == ERROR_INSUFFICIENT_BUFFER)
            .then(|| read(process, &mut vec![0; 32_768]))
            .flatten()
    })
}

fn read_title(hwnd: HWND, buffer: &mut [u16]) -> &[u16] {
    let len = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    &buffer[..len.max(0) as usize]
}

fn title(hwnd: HWND) -> String {
    String::from_utf16_lossy(read_title(hwnd, &mut [0; 2048]))
}

// Check the fixed marker in place. Only unmarked titles need full UTF-16 conversion.
fn player_title(hwnd: HWND, labels: bool) -> (Option<bool>, Option<String>) {
    let mut buffer = [0u16; 2048];
    let units = read_title(hwnd, &mut buffer);
    let marker = marker_from_units(units);
    (
        marker,
        (labels && marker.is_none()).then(|| String::from_utf16_lossy(units)),
    )
}

fn marker_from_units(units: &[u16]) -> Option<bool> {
    let mut prefix = [0u8; "[RockyKit HDR] ".len()];
    let head = units.get(..prefix.len())?;
    for (byte, &unit) in prefix.iter_mut().zip(head) {
        *byte = unit.try_into().ok()?;
    }
    super::mpv_marker(std::str::from_utf8(&prefix).ok()?)
}

fn direct_signal(hwnd: HWND) -> Option<bool> {
    // An opt-in player bridge publishes a one-word flag on its own top-level window.
    match unsafe { GetPropW(hwnd, SIGNAL) } as usize {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

fn class_is(hwnd: HWND, expected: &[u8]) -> bool {
    let mut name = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    len as usize == expected.len() && name.iter().zip(expected).all(|(&a, &b)| a == u16::from(b))
}

const NUVIO_PLAYER_CLASS: &[u8] = b"NuvioPlayerBridgeContainerWindow";

fn nuvio_mpv(hwnd: HWND) -> bool {
    let mut parent = unsafe { GetParent(hwnd) };
    for _ in 0..4 {
        if parent.is_null() {
            break;
        }
        if class_is(parent, NUVIO_PLAYER_CLASS) {
            return true;
        }
        parent = unsafe { GetParent(parent) };
    }
    false
}

#[derive(Default)]
struct Playback {
    transfer: Option<bool>,
    label: Option<bool>,
    nuvio_video: bool,
    source: Option<PathBuf>,
}

impl Playback {
    fn has_nuvio_playback(&self) -> bool {
        self.nuvio_video || self.transfer.is_some()
    }

    fn evidence(self, pipe: Option<bool>) -> Option<bool> {
        self.transfer.or(pipe).or(self.label)
    }
}

fn format_signal(hwnd: HWND, player: Player, labels: bool) -> Playback {
    let mut playback = Playback {
        transfer: direct_signal(hwnd),
        ..Default::default()
    };
    if playback.transfer.is_none() && matches!(player, Player::Mpv | Player::Stremio) {
        let (marker, title) = player_title(hwnd, labels);
        playback.transfer = marker;
        if let Some(title) = title {
            playback.label = super::media_label_range(&title);
            playback.source = super::media::source(&title);
        }
    }
    let direct = playback.transfer;
    if direct.is_some()
        || !matches!(
            player,
            Player::Mpv | Player::Nuvio | Player::Stremio | Player::Embedded
        )
    {
        return playback;
    }
    struct Children {
        remaining: usize,
        pid: u32,
        signal: Option<bool>,
        label: Option<bool>,
        player: Player,
        labels: bool,
        nuvio_video: bool,
        source: Option<PathBuf>,
        visible_players: usize,
    }
    unsafe extern "system" fn child(hwnd: HWND, param: LPARAM) -> i32 {
        let state = unsafe { &mut *(param as *mut Children) };
        state.remaining -= 1;
        if pid(hwnd) == state.pid {
            let visible = unsafe { IsWindowVisible(hwnd) != 0 };
            if let Some(signal) = direct_signal(hwnd)
                && (state.player != Player::Nuvio || visible)
            {
                state.signal = Some(signal || state.signal == Some(true));
            } else if visible && class_is(hwnd, b"mpv") {
                let nuvio_video = state.player == Player::Nuvio && nuvio_mpv(hwnd);
                state.nuvio_video |= nuvio_video;
                if state.player == Player::Nuvio && !nuvio_video {
                    return i32::from(state.remaining != 0);
                }
                let (marker, label) = player_title(hwnd, state.signal.is_none() && state.labels);
                if let Some(signal) = marker {
                    state.signal = Some(signal || state.signal == Some(true));
                } else if let Some(label) = label {
                    state.visible_players += 1;
                    state.source = super::media::source(&label);
                    let range = super::media_label_range(&label);
                    if state.label != Some(false) {
                        state.label = range.or(state.label);
                    }
                }
            }
        }
        i32::from(state.remaining != 0 && state.signal != Some(true))
    }
    let mut state = Children {
        remaining: 256,
        pid: pid(hwnd),
        signal: None,
        label: None,
        player,
        labels,
        nuvio_video: false,
        visible_players: 0,
        source: None,
    };
    unsafe { EnumChildWindows(hwnd, Some(child), (&raw mut state) as LPARAM) };
    Playback {
        transfer: state.signal,
        label: if state.visible_players > 1 {
            None
        } else {
            state.label.or(playback.label)
        },
        source: match state.visible_players {
            0 => playback.source,
            1 => state.source,
            _ => None,
        },
        nuvio_video: state.nuvio_video,
    }
}

// One short-lived file reader per player at most. A completed result only
// belongs to the same source and cannot leak into the next episode.
#[derive(Default)]
struct LocalProbe {
    pending: Option<Receiver<(u64, Option<bool>)>>,
    cached: Option<(u64, Option<bool>)>,
}

impl LocalProbe {
    fn resolve(
        &mut self,
        source: Option<PathBuf>,
        fallback: Option<bool>,
        hwnd: HWND,
    ) -> Option<bool> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(answer) => self.cached = Some(answer),
                Err(mpsc::TryRecvError::Empty) => {
                    return if source.is_none() { fallback } else { None };
                }
                Err(mpsc::TryRecvError::Disconnected) => self.cached = None,
            }
            self.pending = None;
        }
        let Some(path) = source else {
            self.cached = None;
            return fallback;
        };
        let mut hash = DefaultHasher::new();
        path.hash(&mut hash);
        let key = hash.finish();
        if let Some((old, value)) = self.cached
            && old == key
        {
            return value.or(fallback);
        }
        self.cached = None;
        let (send, recv) = mpsc::channel();
        let hwnd = hwnd as usize;
        if std::thread::Builder::new()
            .name("hdr-file".into())
            .spawn(move || {
                let value = super::media::inspect(&path);
                if send.send((key, value)).is_ok() {
                    unsafe { PostMessageW(hwnd as HWND, REFRESH, 0, 0) };
                }
            })
            .is_err()
        {
            return fallback;
        }
        self.pending = Some(recv);
        None
    }
}

struct ProcessWatch {
    handle: OwnedHandle,
    wait: HANDLE,
    hooks: [Option<Hook>; 3],
    pid: u32,
    path: String,
    player: Option<Player>,
    playback_signal: Option<bool>,
    local_probe: LocalProbe,
    window: HWND,
    monitor: Option<String>,
    first_seen: Instant,
    prelaunch: bool,
    game_triggered: bool,
    automatic_game: bool,
}

impl ProcessWatch {
    fn configure_hooks(&mut self) {
        // The player event IDs are contiguous within each of these three ranges.
        let player = self.player.is_some();
        self.hooks = [
            (
                EVENT_OBJECT_LOCATIONCHANGE,
                if player {
                    EVENT_OBJECT_NAMECHANGE
                } else {
                    EVENT_OBJECT_LOCATIONCHANGE
                },
            ),
            (
                EVENT_OBJECT_DESTROY,
                if player {
                    EVENT_OBJECT_HIDE
                } else {
                    EVENT_OBJECT_DESTROY
                },
            ),
            (
                if player {
                    EVENT_SYSTEM_MINIMIZESTART
                } else {
                    EVENT_SYSTEM_MINIMIZEEND
                },
                EVENT_SYSTEM_MINIMIZEEND,
            ),
        ]
        .map(|(start, end)| Hook::range(start, end, self.pid, Some(on_event)));
    }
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

mod awake;
mod background;
struct Agent {
    awake: awake::Awake,
    background: Vec<background::Session>,
    hwnd: HWND,
    guard: super::game_mode::Guard,
    events: events::Events,
    deferred_power: bool,
    guard_window: HWND,
    mode_games: Option<Vec<super::InstalledGame>>,
    mode_scan: Option<Receiver<Vec<super::InstalledGame>>>,
    prefs_path: PathBuf,
    prefs: Preferences,
    foreground_hook: Option<Hook>,
    show_hook: Option<Hook>,
    video_listener: Option<Listener>,
    watches: Vec<ProcessWatch>,
    automatic_games: Vec<library::SteamGame>,
    game_library_scan: Option<Receiver<Vec<library::SteamGame>>>,
    game_library_checked: Option<Instant>,
    ownership: Ownership,
    foreground: HWND,
    demand: BTreeSet<String>,
    paused: bool,
    pause_until: Option<Instant>,
    stopping: bool,
    timer: bool,
    nuvio_playback_timer: bool,
    force: bool,
    status: Status,
    tray_active: bool,
    hotkeys: u8,
    bound_keys: [Option<Shortcut>; 3],
    rtx_video: bool,
    after_exit: BTreeMap<String, Instant>,
    prelaunching: bool,
}

impl Agent {
    fn game_focus(&mut self) {
        let hwnd = unsafe { GetForegroundWindow() };
        if !hwnd.is_null() && self.guard_window == hwnd && GUARD_ENABLED.get() {
            return;
        }
        self.guard_window = null_mut();
        if self.guard.controller != 0 {
            unsafe {
                KillTimer(self.hwnd, PAD_TIMER);
            }
        }
        self.guard.clear();
        if self.deferred_power {
            self.deferred_power = false;
            self.events
                .power(!self.stopping && self.prefs.rules.enabled && self.prefs.rules.battery);
        }
        if !GUARD_ENABLED.get() {
            return;
        }
        if hwnd.is_null() {
            return;
        }
        let owner = pid(hwnd);
        if owner == 0 || owner == unsafe { GetCurrentProcessId() } {
            return;
        }
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, owner) };
        if handle.is_null() {
            return;
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        if let Some(path) = executable(handle.as_raw_handle())
            && hwnd == unsafe { GetForegroundWindow() }
        {
            self.guard_window = hwnd;
            let installed = self.guard.focus(
                hwnd,
                &path,
                &self.prefs,
                self.mode_games.as_deref().unwrap_or_default(),
            );
            if let Some((target, reopen)) = self.guard.close.take()
                && self.background.len() < 8
                && !self.background.iter().any(|s| s.matches(owner))
                && let Some(session) =
                    background::Session::start(self.hwnd, owner, &path, &target, reopen)
            {
                self.background.push(session);
            }
            if self.guard.controller != 0 {
                self.guard.controller_press();
                unsafe {
                    SetTimer(self.hwnd, PAD_TIMER, 125, None);
                }
            }
            let library_failed = self.prefs.game_mode.discover()
                && self.mode_scan.is_none()
                && self.mode_games.is_none();
            GUARD_FAILED.set(!installed || self.foreground_hook.is_none() || library_failed);
        }
    }

    fn configure_game_mode(&mut self) {
        self.guard_window = null_mut();
        let active = !self.stopping && (self.prefs.game_mode.active() || self.prefs.rules.active());
        GUARD_ENABLED.set(active);
        GUARD_FAILED.set(active && self.foreground_hook.is_none());
        if !active || !self.prefs.game_mode.discover() {
            self.mode_games = None;
            self.mode_scan = None;
        } else if self.mode_games.is_none() && self.mode_scan.is_none() {
            let (tx, rx) = mpsc::channel();
            let hwnd = self.hwnd as usize;
            if std::thread::Builder::new()
                .name("game-library".into())
                .spawn(move || {
                    if tx.send(library::input_games()).is_ok() {
                        unsafe { PostMessageW(hwnd as HWND, MODE_LIBRARY_READY, 0, 0) };
                    }
                })
                .is_ok()
            {
                self.mode_scan = Some(rx)
            } else {
                GUARD_FAILED.set(true)
            }
        }
        self.game_focus();
    }

    fn tracking(&self) -> bool {
        self.prefs.enabled && !self.paused && !self.stopping && self.prefs.mode == Mode::Automatic
    }

    fn configure_game_library(&mut self) {
        if !self.prefs.enabled
            || self.stopping
            || self.prefs.steam_hdr_disabled
            || self.prefs.mode != Mode::Automatic
        {
            self.automatic_games.clear();
            self.game_library_scan = None;
            self.game_library_checked = None;
        } else if !self.paused
            && self
                .game_library_checked
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(30))
            && self.game_library_scan.is_none()
        {
            let (send, receive) = mpsc::channel();
            let hwnd = self.hwnd as usize;
            if std::thread::Builder::new()
                .name("hdr-steam-library".into())
                .spawn(move || {
                    if send.send(library::automatic_hdr_games()).is_ok() {
                        unsafe { PostMessageW(hwnd as HWND, GAME_LIBRARY_READY, 0, 0) };
                    }
                })
                .is_ok()
            {
                self.game_library_scan = Some(receive);
                self.game_library_checked = Some(Instant::now());
            }
        }
    }

    fn game_library_ready(&mut self) {
        let Some(games) = self
            .game_library_scan
            .as_ref()
            .and_then(|scan| scan.try_recv().ok())
        else {
            return;
        };
        self.game_library_scan = None;
        // Settings changes already re-evaluate every watch in configure().
        if self.automatic_games == games {
            return;
        }
        self.automatic_games = games;
        for watch in &mut self.watches {
            watch.automatic_game =
                matches_automatic_game(&self.automatic_games, &self.prefs, &watch.path);
        }
        if self.tracking() {
            self.foreground = null_mut();
            self.remember_foreground();
            self.remember_visible_windows();
            self.refresh(false);
        }
    }

    fn configure(&mut self) {
        self.configure_game_library();
        if AUDIO_READY.replace(false) {
            unsafe {
                UnregisterHotKey(self.hwnd, CYCLE_OUTPUT as i32);
                UnregisterHotKey(self.hwnd, CYCLE_MIC as i32);
            }
        }
        let desired = if self.prefs.shortcuts && !self.stopping {
            self.prefs.shortcut_keys.resolved()
        } else {
            [None; 3]
        };
        for (index, command) in SHORTCUTS.into_iter().enumerate() {
            let bit = 1 << index;
            if self.bound_keys[index] != desired[index] && self.hotkeys & bit != 0 {
                unsafe { UnregisterHotKey(self.hwnd, command as i32) };
                self.hotkeys &= !bit;
            }
        }
        let mut failed = 0;
        for (index, (command, key)) in SHORTCUTS.into_iter().zip(desired).enumerate() {
            let bit = 1 << index;
            if let Some(key) = key
                && self.hotkeys & bit == 0
            {
                let mods = [
                    (Modifiers::WIN, MOD_WIN),
                    (Modifiers::CTRL, MOD_CONTROL),
                    (Modifiers::ALT, MOD_ALT),
                    (Modifiers::SHIFT, MOD_SHIFT),
                ]
                .into_iter()
                .filter(|(modifier, _)| key.modifiers().contains(*modifier))
                .fold(MOD_NOREPEAT, |flags, (_, modifier)| flags | modifier);
                if unsafe {
                    RegisterHotKey(self.hwnd, command as i32, mods, key.key().virtual_key())
                } != 0
                {
                    self.hotkeys |= bit;
                } else {
                    failed |= bit;
                }
            }
        }
        if self.prefs.audio_keys && !self.stopping {
            unsafe {
                let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
                if RegisterHotKey(self.hwnd, CYCLE_OUTPUT as i32, mods, 0x78) != 0 {
                    if RegisterHotKey(self.hwnd, CYCLE_MIC as i32, mods, 0x79) != 0 {
                        AUDIO_READY.set(true)
                    } else {
                        UnregisterHotKey(self.hwnd, CYCLE_OUTPUT as i32);
                    }
                }
            }
        }
        self.bound_keys = desired;
        SHORTCUT_MASK.set(failed);
        self.rtx_video = self.prefs.rtx_video && hdr_win::registry::rtx_video_hdr() == Some(true);
        if self.tracking()
            || (!self.stopping && (self.prefs.game_mode.active() || self.prefs.rules.active()))
        {
            if self.foreground_hook.is_none() {
                self.foreground_hook = Hook::install(EVENT_SYSTEM_FOREGROUND, 0);
            }
        } else {
            self.foreground_hook = None;
        }
        if self.guard.controller != 0 {
            unsafe { KillTimer(self.hwnd, PAD_TIMER) };
        }
        self.guard.clear();
        self.events
            .configure(self.hwnd, &self.prefs.rules, self.stopping, TRAY_ICON);
        self.awake.configure(self.hwnd, &self.prefs, self.stopping);
        self.configure_game_mode();
        if self.tracking() || self.awake.applications {
            if self.show_hook.is_none() {
                self.show_hook = Hook::with_callback(EVENT_OBJECT_SHOW, 0, Some(on_window_show));
            }
        } else {
            self.show_hook = None;
        }
        if self.tracking() && !self.prefs.video_disabled {
            if self.video_listener.is_none() {
                self.video_listener =
                    Listener::start(&self.prefs_path, self.hwnd, PLAYBACK_SIGNAL).ok();
            }
        } else {
            self.video_listener = None;
        }
        self.watches.retain_mut(|watch| {
            if watch.prelaunch {
                return true;
            }
            let player = active_player(&watch.path, &self.prefs).or_else(|| {
                (watch.player == Some(Player::Embedded) && !self.prefs.video_disabled)
                    .then_some(Player::Embedded)
            });
            watch.automatic_game =
                matches_automatic_game(&self.automatic_games, &self.prefs, &watch.path);
            if player.is_none() && !self.prefs.watches_game(&watch.path) && !watch.automatic_game {
                return false;
            }
            if player != watch.player {
                watch.player = player;
                watch.playback_signal = None;
                watch.configure_hooks();
            }
            true
        });
        self.foreground = null_mut();
        if self.tracking() {
            self.remember_foreground()
        }
        if self.tracking() || self.awake.applications {
            self.remember_visible_windows()
        }
    }

    fn remember_visible_windows(&mut self) {
        struct Visible {
            windows: Vec<(HWND, u32)>,
            remaining: usize,
        }
        unsafe extern "system" fn collect(hwnd: HWND, context: LPARAM) -> i32 {
            let scan = unsafe { &mut *(context as *mut Visible) };
            scan.remaining -= 1;
            if unsafe {
                IsWindowVisible(hwnd) != 0
                    && IsIconic(hwnd) == 0
                    && GetWindow(hwnd, GW_OWNER).is_null()
            } {
                let owner = pid(hwnd);
                if owner != 0 {
                    scan.windows.push((hwnd, owner));
                }
            }
            i32::from(scan.remaining > 0 && scan.windows.len() < 128)
        }
        let mut scan = Visible {
            windows: Vec::new(),
            remaining: 512,
        };
        unsafe { EnumWindows(Some(collect), (&raw mut scan) as LPARAM) };
        let mut seen = BTreeSet::new();
        for (window, owner) in scan.windows {
            self.awake.attach(self.hwnd, owner, &self.prefs);
            if !self.tracking() {
                continue;
            }
            let existing = self.watches.iter().find(|watch| watch.pid == owner);
            if existing.is_some_and(|watch| watch.player == Some(Player::Nuvio))
                || existing.is_none() && seen.insert(owner)
            {
                self.remember_window(window, owner);
            }
        }
    }

    fn remember_foreground(&mut self) {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() || self.foreground == hwnd {
            return;
        }
        let pid = pid(hwnd);
        if pid == 0 {
            return;
        }
        self.foreground = hwnd;
        self.remember_window(hwnd, pid);
    }

    fn remember_window(&mut self, hwnd: HWND, pid: u32) {
        if let Some(watch) = self.watches.iter_mut().find(|watch| watch.pid == pid) {
            if watch.player == Some(Player::Nuvio)
                && hwnd != watch.window
                && visible_window(watch.window, pid)
                && format_signal(watch.window, Player::Nuvio, false).has_nuvio_playback()
                && !format_signal(hwnd, Player::Nuvio, false).has_nuvio_playback()
            {
                return;
            }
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
        let prelaunch = hwnd.is_null();
        let player = if prelaunch {
            None
        } else {
            active_player(&path, &self.prefs).or_else(|| {
                if self.prefs.video_disabled {
                    return None;
                }
                if class_is(hwnd, b"mpv") {
                    return Some(Player::Mpv);
                }
                let child = unsafe { FindWindowExW(hwnd, null_mut(), w!("mpv"), null()) };
                (!child.is_null() && visible_window(child, pid)).then_some(Player::Embedded)
            })
        };
        let automatic_game =
            !prelaunch && matches_automatic_game(&self.automatic_games, &self.prefs, &path);
        let valid = if prelaunch {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.into_os_string().into_string().ok())
                .is_some_and(|exe| super::same_path(&exe, &path))
        } else {
            player.is_some() || self.prefs.watches_game(&path) || automatic_game
        };
        if !valid {
            if !prelaunch
                && path
                    .split(['\\', '/'])
                    .any(|part| part.eq_ignore_ascii_case("steamapps"))
            {
                self.configure_game_library();
            }
            return;
        }
        // A player installed after the watcher started is picked up on its
        // first window. The running player keeps its current decoder.
        if player == Some(Player::Nuvio)
            && self.prefs.use_nuvio()
            && Preferences::path().as_deref() == Some(&self.prefs_path)
            && let Some(dirs) = directories::BaseDirs::new()
        {
            super::player_setup::nuvio::sync(&dirs, true);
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
        let mut watch = ProcessWatch {
            handle,
            wait,
            hooks: [None, None, None],
            pid,
            path,
            player,
            playback_signal: None,
            local_probe: LocalProbe::default(),
            window: hwnd,
            monitor: None,
            first_seen: Instant::now(),
            prelaunch,
            game_triggered: false,
            automatic_game,
        };
        watch.configure_hooks();
        self.watches.push(watch);
    }

    fn reap(&mut self, now: Instant) {
        let before = self.watches.len();
        self.watches.retain(|watch| {
            if !watch.finished() {
                return true;
            }
            if watch.game_triggered
                && let Some(monitor) = &watch.monitor
                && let Some(timing) = self
                    .prefs
                    .game_id(&watch.path)
                    .and_then(|id| self.prefs.game_timing.get(id))
                && timing.stop_seconds != 0
            {
                let deadline = now + Duration::from_secs(timing.stop_seconds.into());
                self.after_exit
                    .entry(monitor.clone())
                    .and_modify(|until| *until = (*until).max(deadline))
                    .or_insert(deadline);
            }
            false
        });
        if self.watches.len() != before {
            self.foreground = null_mut();
        }
    }

    fn refresh(&mut self, force: bool) {
        self.background
            .retain(|s| self.prefs.game_mode.enabled && !self.stopping && !s.finished());
        let now = Instant::now();
        self.reap(now);
        if !self.tracking() {
            self.watches.retain(|watch| {
                watch.prelaunch && self.prefs.enabled && !self.stopping && !self.paused
            });
            self.after_exit.clear();
            self.foreground = null_mut();
        } else {
            self.remember_foreground();
        }
        self.after_exit.retain(|_, until| *until > now);
        let mut next = self.after_exit.values().min().copied();
        let mut wanted: BTreeSet<_> = self.after_exit.keys().cloned().collect();
        let mut nuvio_format_unavailable = false;
        let mut watch_nuvio_labels = false;
        let mut movie = false;
        let mut sources = if self.after_exit.is_empty() { 0 } else { DELAY };
        for watch in &mut self.watches {
            if watch.prelaunch {
                sources |= LAUNCH;
                continue;
            }
            let game_id = self.prefs.game_id(&watch.path);
            // The executable cannot change during this watch. Preferences and
            // Steam library changes update the match outside the event loop.
            let automatic_game = game_id.is_none() && watch.automatic_game;
            let game = game_id.is_some_and(|id| {
                let delay = self.prefs.game_timing.get(id).copied().unwrap_or_default();
                let start = watch.first_seen + Duration::from_secs(delay.start_seconds.into());
                if start <= now {
                    return true;
                }
                next = Some(next.map_or(start, |other| other.min(start)));
                sources |= DELAY;
                false
            }) || automatic_game;
            let visible = visible_window(watch.window, watch.pid);
            // Prefer authoritative metadata and skip title reads until an opted-in application is relevant.
            let mut monitor = None;
            let hdr_video = visible
                && watch.player.is_some_and(|player| {
                    let mut playback =
                        format_signal(watch.window, player, !self.prefs.video_labels_disabled);
                    let observed_nuvio = playback.nuvio_video;
                    movie |= observed_nuvio || playback.transfer == Some(true);
                    let pipe = watch
                        .playback_signal
                        .filter(|_| player != Player::Nuvio || observed_nuvio);
                    let uses_nuvio_label = observed_nuvio && playback.transfer.or(pipe).is_none();
                    let decoded = playback.transfer.or(pipe);
                    // A confirmed SDR signal supersedes labels and local probes.
                    // Keep the explicit browser and RTX overrides available.
                    if decoded == Some(false)
                        && player != Player::Browser
                        && (!self.rtx_video || player == Player::Nuvio)
                    {
                        watch.local_probe.resolve(None, decoded, self.hwnd);
                        sources |= SDR;
                        return false;
                    }
                    let title = if decoded.is_none()
                        && matches!(player, Player::Browser | Player::Legacy | Player::Custom)
                        && (!self.prefs.video_labels_disabled || player == Player::Browser)
                    {
                        let title = title(watch.window);
                        if player != Player::Browser {
                            playback.source = super::media::source(&title);
                            playback.label = super::media_label_range(&title);
                        }
                        title
                    } else {
                        String::new()
                    };
                    let fullscreen = if self.prefs.fullscreen_video
                        || self.rtx_video
                        || player == Player::Browser && !self.prefs.streaming_sites.is_empty()
                    {
                        monitor = display::for_window(watch.window);
                        monitor
                            .as_ref()
                            .is_some_and(|display| display.fullscreen(watch.window))
                    } else {
                        false
                    };
                    if self.rtx_video && fullscreen && player != Player::Nuvio {
                        let check = now + Duration::from_secs(2);
                        next = Some(next.map_or(check, |other| other.min(check)));
                    }
                    let source = playback.source.take().filter(|_| {
                        decoded.is_none() && (!self.prefs.fullscreen_video || fullscreen)
                    });
                    let local = source.is_some();
                    let signal =
                        watch
                            .local_probe
                            .resolve(source, playback.evidence(pipe), self.hwnd);
                    let check_nuvio_label = uses_nuvio_label
                        && !self.prefs.video_labels_disabled
                        && (!self.prefs.fullscreen_video || fullscreen);
                    watch_nuvio_labels |= check_nuvio_label;
                    nuvio_format_unavailable |= check_nuvio_label && signal.is_none();
                    let wants = player.video_wants_hdr(
                        signal,
                        if local { "" } else { &title },
                        fullscreen,
                        &self.prefs,
                    ) || self.rtx_video
                        && fullscreen
                        && player != Player::Nuvio
                        && hdr_win::audio::playing(|pid| pid == watch.pid);
                    sources |= if wants {
                        if decoded == Some(true) {
                            TRANSFER
                        } else if signal != Some(true) {
                            VIDEO_OVERRIDE
                        } else if local {
                            FILE_HDR
                        } else {
                            LABEL
                        }
                    } else if self.prefs.fullscreen_video && !fullscreen {
                        REQUIRE_FULLSCREEN
                    } else if signal == Some(false) {
                        SDR
                    } else {
                        UNKNOWN
                    };
                    wants
                });
            movie |= hdr_video;
            if (game_id.is_some() || automatic_game || hdr_video) && visible {
                watch.monitor = monitor
                    .or_else(|| display::for_window(watch.window))
                    .map(|display| display.name());
            }
            if game || hdr_video {
                if let Some(gdi) = &watch.monitor {
                    if game {
                        sources |= if automatic_game { STEAM } else { GAME }
                    }
                    if game && watch.window != self.foreground {
                        sources |= GAME_BACKGROUND
                    }
                    watch.game_triggered |= game;
                    wanted.insert(gdi.clone());
                }
            }
        }
        self.awake.playback(movie);
        SOURCES.set(sources);
        if watch_nuvio_labels != self.nuvio_playback_timer {
            self.nuvio_playback_timer = watch_nuvio_labels
                && unsafe {
                    SetTimer(
                        self.hwnd,
                        NUVIO_PLAYBACK_TIMER,
                        NUVIO_PLAYBACK_INTERVAL_MS,
                        None,
                    ) != 0
                };
            if !watch_nuvio_labels {
                unsafe { KillTimer(self.hwnd, NUVIO_PLAYBACK_TIMER) };
            }
        }
        unsafe {
            KillTimer(self.hwnd, GAME_TIMING);
            if let Some(deadline) = next {
                SetTimer(
                    self.hwnd,
                    GAME_TIMING,
                    deadline
                        .saturating_duration_since(Instant::now())
                        .as_millis()
                        .clamp(1, 120_000) as u32,
                    None,
                );
            }
        }
        let prelaunch = self.watches.iter().any(|watch| watch.prelaunch);
        let idle = if !self.prefs.enabled {
            Status::Off
        } else if self.paused {
            Status::Paused
        } else if nuvio_format_unavailable {
            Status::NuvioFormatUnavailable
        } else {
            Status::Watching
        };
        if !force && prelaunch == self.prelaunching && self.demand == wanted {
            if self.prefs.mode == Mode::Automatic
                && wanted.is_empty()
                && !prelaunch
                && self.ownership.is_empty()
                && matches!(
                    self.status,
                    Status::Watching | Status::NuvioFormatUnavailable
                )
            {
                self.set_status(idle);
            }
            return;
        }
        DISPLAY_RESULT.set(0);
        self.prelaunching = prelaunch;
        self.demand = wanted;
        let mode = if !self.prefs.enabled || self.paused || self.stopping {
            Mode::Automatic
        } else {
            self.prefs.mode
        };
        let always = mode != Mode::Automatic;
        if always {
            DISPLAY_RESULT.set(ALWAYS);
        }
        if !always && !prelaunch && self.demand.is_empty() && self.ownership.is_empty() {
            self.ownership.retain_requests(&BTreeSet::new());
            self.set_status(idle);
            return;
        }
        let Ok(displays) = display::list() else {
            DISPLAY_RESULT.set(DISPLAY_RESULT.get() | INVENTORY);
            self.set_status(Status::Error);
            return;
        };
        let requested = displays
            .iter()
            .filter(|display| match mode {
                Mode::Automatic => {
                    self.demand.contains(&display.gdi) || prelaunch && display.primary
                }
                Mode::Primary => display.primary,
                Mode::All => true,
            })
            .map(|display| display.stable_id.clone())
            .collect::<BTreeSet<_>>();
        self.ownership.retain_requests(&requested);
        let mut failed = false;
        let mut active = false;
        let now = Instant::now();
        let mut pending = Vec::new();
        for display in displays {
            let wanted = requested.contains(&display.stable_id);
            let operation = self
                .ownership
                .action(&display.stable_id, display.enabled, wanted, now);
            if let Some(operation) = operation {
                let enable = operation == Action::Enable;
                match display.request(enable) {
                    Ok(Some(change)) => {
                        // An accepted enable can take effect after verification times out.
                        if enable {
                            self.ownership.finished(
                                &display.stable_id,
                                operation,
                                true,
                                Instant::now(),
                            );
                        }
                        pending.push((display.stable_id, operation, change));
                    }
                    Ok(None) if enable => active = true,
                    Ok(None) => self
                        .ownership
                        .finished(&display.stable_id, operation, true, now),
                    Err(code) => {
                        #[cfg(test)]
                        eprintln!("Windows refused the HDR request (error {code}).");
                        #[cfg(not(test))]
                        let _ = code;
                        DISPLAY_RESULT
                            .set(DISPLAY_RESULT.get() | REFUSED | if enable { 0 } else { RESTORE });
                        failed = true;
                        self.ownership
                            .finished(&display.stable_id, operation, false, now);
                    }
                }
            } else {
                if wanted {
                    let id = &display.stable_id;
                    let note = if self.ownership.manual_override.contains(id) {
                        MANUAL
                    } else if display.enabled && !self.ownership.leases.contains_key(id) {
                        EXISTING
                    } else if self.ownership.refused.contains(id) {
                        REFUSED
                    } else {
                        0
                    };
                    DISPLAY_RESULT.set(DISPLAY_RESULT.get() | note);
                }
                active |= wanted && display.enabled;
            }
        }
        display::verify(
            &mut pending,
            |entry| entry.2,
            |(id, action, _)| {
                self.ownership.finished(id, *action, true, Instant::now());
                active |= *action == Action::Enable;
            },
        );
        if !pending.is_empty() {
            DISPLAY_RESULT.set(DISPLAY_RESULT.get() | TIMEOUT);
        }
        if !always && !prelaunch && self.demand.is_empty() && !self.ownership.is_empty() {
            DISPLAY_RESULT.set(DISPLAY_RESULT.get() | RESTORE);
        }
        failed |= !pending.is_empty();
        self.set_status(
            if failed
                || !always && !prelaunch && self.demand.is_empty() && !self.ownership.is_empty()
            {
                Status::Error
            } else if !self.prefs.enabled {
                Status::Off
            } else if self.paused {
                Status::Paused
            } else if active {
                Status::Active
            } else if (always || prelaunch || !self.demand.is_empty()) && requested.is_empty() {
                Status::Unsupported
            } else {
                idle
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

    fn reload_settings(&mut self) {
        let prefs = Preferences::load(&self.prefs_path);
        let setup = prefs.enabled && !prefs.video_disabled;
        if setup != (self.prefs.enabled && !self.prefs.video_disabled)
            || prefs.use_nuvio() != self.prefs.use_nuvio()
        {
            super::player_setup::sync(&self.prefs_path, setup, prefs.use_nuvio());
        }
        if self.prefs.mode != prefs.mode || self.prefs.enabled != prefs.enabled {
            self.ownership.clear_overrides();
            self.after_exit.clear();
        }
        if !prefs.enabled {
            self.paused = false;
            self.pause_until = None;
            unsafe { KillTimer(self.hwnd, PAUSE_TIMER) };
        }
        self.stopping = !needs_tray(
            &prefs,
            starts_with_windows(&self.prefs_path),
            workbench_open(),
        );
        self.prefs = prefs;
        self.configure();
        self.refresh(true);
    }

    fn change_settings(&mut self, update: impl FnOnce(&mut Preferences)) {
        let mut prefs = Preferences::load(&self.prefs_path);
        update(&mut prefs);
        match prefs.save(&self.prefs_path) {
            Ok(()) => self.reload_settings(),
            Err(_) => self.set_status(Status::Error),
        }
    }

    fn set_pause(&mut self, paused: bool, minutes: Option<u32>) {
        unsafe { KillTimer(self.hwnd, PAUSE_TIMER) };
        if let Some(minutes) = minutes {
            if unsafe { SetTimer(self.hwnd, PAUSE_TIMER, minutes * 60_000, None) } == 0 {
                self.set_status(Status::Error);
                return;
            }
        }
        self.pause_until =
            minutes.map(|minutes| Instant::now() + Duration::from_secs(u64::from(minutes) * 60));
        self.paused = paused;
        self.configure();
        self.ownership.clear_overrides();
        self.refresh(true);
        if self.tracking() && self.foreground_hook.is_none() {
            self.set_status(Status::Error);
        }
    }

    fn command(&mut self, command: u32) {
        match command {
            AUDIO_MENU => crate::utility::audio::popup(self.hwnd),
            OPEN_SYSTEM | OPEN_UTILITIES => {
                if let Ok(exe) = std::env::current_exe() {
                    let page = if command == OPEN_UTILITIES {
                        "--utilities"
                    } else {
                        "--system"
                    };
                    let _ = Command::new(exe).arg(page).spawn();
                }
            }
            PAUSE if self.prefs.enabled => self.set_pause(!self.paused, None),
            HOTKEY_HDR => {
                if let Ok(displays) = display::list()
                    && let Some(primary) = displays.iter().find(|display| display.primary)
                {
                    self.toggle_display(primary);
                }
            }
            HOTKEY_MODE => {
                self.change_settings(|prefs| prefs.mode = prefs.mode.next());
            }
            FORGET_GAME => {
                let Some(id) = self.active_game().map(str::to_owned) else {
                    return;
                };
                self.change_settings(|prefs| {
                    prefs.games.retain(|game| game != &id);
                    prefs.installed_games.retain(|game| game.directory != id);
                    prefs.game_timing.remove(&id);
                });
            }
            SWITCH_STEAM => {
                self.change_settings(|prefs| prefs.steam_hdr_disabled = !prefs.steam_hdr_disabled)
            }
            SWITCH_HDR => self.change_settings(Preferences::toggle_hdr),
            SWITCH_GAME => self.change_settings(|p| p.game_mode.enabled = !p.game_mode.enabled),
            SWITCH_AUDIO_KEYS => self.change_settings(|p| p.audio_keys = !p.audio_keys),
            SWITCH_RULES => self.change_settings(|p| p.rules.enabled = !p.rules.enabled),
            SWITCH_STARTUP if Preferences::path().as_deref() == Some(&self.prefs_path) => {
                match startup::set(!startup::enabled()) {
                    Ok(()) => self.reload_settings(),
                    Err(_) => self.set_status(Status::Error),
                }
            }
            SWITCH_SHORTCUTS => self.change_settings(|prefs| prefs.shortcuts = !prefs.shortcuts),
            SWITCH_VIDEO => self.change_settings(Preferences::toggle_video),
            SWITCH_NUVIO => self.change_settings(Preferences::toggle_nuvio),
            SWITCH_LABELS => self.change_settings(|prefs| {
                prefs.video_labels_disabled = !prefs.video_labels_disabled
            }),
            SWITCH_FULLSCREEN => {
                self.change_settings(|prefs| prefs.fullscreen_video = !prefs.fullscreen_video)
            }
            SWITCH_RTX_VIDEO => self.change_settings(|prefs| prefs.rtx_video = !prefs.rtx_video),
            QUIT => {
                self.stopping = true;
                self.configure();
                self.refresh(true);
            }
            _ => {
                if let Some(site) = command
                    .checked_sub(FIRST_SITE)
                    .and_then(|index| StreamingSite::ALL.get(index as usize))
                {
                    self.change_settings(|prefs| site.toggle_in(prefs));
                } else if let Some(mode) = command
                    .checked_sub(FIRST_MODE)
                    .and_then(|index| Mode::ALL.get(index as usize))
                {
                    self.change_settings(|prefs| prefs.mode = *mode);
                } else if self.prefs.enabled
                    && let Some(minutes) = command
                        .checked_sub(FIRST_PAUSE)
                        .and_then(|index| PAUSE_MINUTES.get(index as usize))
                {
                    self.set_pause(true, Some(*minutes));
                }
            }
        }
    }

    fn active_game(&self) -> Option<&str> {
        self.watches
            .iter()
            .find(|watch| watch.game_triggered && watch.window == self.foreground)
            .and_then(|watch| self.prefs.game_id(&watch.path))
    }

    fn toggle_display(&mut self, requested: &display::Display) {
        let Ok(displays) = display::list() else {
            self.set_status(Status::Error);
            return;
        };
        let Some(current) = displays
            .iter()
            .find(|display| display.stable_id == requested.stable_id)
        else {
            return;
        };
        match current.set(!current.enabled) {
            Ok(_) => {
                self.ownership.manual_change(&current.stable_id);
                self.refresh(true);
            }
            Err(_) => self.set_status(Status::Error),
        }
    }

    fn playback_signal(&mut self, pid: u32, hdr: bool) {
        if self.video_listener.is_none() {
            return;
        }
        if !self
            .watches
            .iter()
            .any(|watch| watch.pid == pid && !watch.finished())
        {
            self.reap(Instant::now());
            if let Some(hwnd) = player_window(pid) {
                self.remember_window(hwnd, pid);
            }
        }
        if let Some(watch) = self.watches.iter_mut().find(|watch| {
            watch.pid == pid
                && matches!(
                    watch.player,
                    Some(Player::Mpv | Player::Stremio | Player::Nuvio | Player::Embedded)
                )
                && !watch.finished()
        }) && watch.playback_signal != Some(hdr)
        {
            watch.playback_signal = Some(hdr);
            self.schedule(false);
        }
    }
}

fn matches_automatic_game(
    games: &[library::SteamGame],
    prefs: &Preferences,
    executable: &str,
) -> bool {
    games.iter().any(|game| game.matches(prefs, executable))
}

fn active_player(path: &str, prefs: &Preferences) -> Option<Player> {
    if prefs.video_disabled {
        return None;
    }
    Player::from_exe(Path::new(path).file_name()?.to_str()?)
        .filter(|&player| {
            player != Player::Legacy || !prefs.video_labels_disabled || prefs.rtx_video
        })
        .or_else(|| {
            prefs
                .video_players
                .iter()
                .any(|known| super::same_path(known, path))
                .then_some(Player::Custom)
        })
}

fn player_window(process: u32) -> Option<HWND> {
    struct Search {
        process: u32,
        remaining: usize,
        hwnd: HWND,
    }
    unsafe extern "system" fn find(hwnd: HWND, state: LPARAM) -> i32 {
        let state = unsafe { &mut *(state as *mut Search) };
        state.remaining -= 1;
        if pid(hwnd) == state.process
            && unsafe { IsWindowVisible(hwnd) != 0 }
            && unsafe { GetWindow(hwnd, GW_OWNER) }.is_null()
        {
            state.hwnd = hwnd;
            return 0;
        }
        i32::from(state.remaining != 0)
    }
    let mut search = Search {
        process,
        remaining: 512,
        hwnd: null_mut(),
    };
    unsafe { EnumWindows(Some(find), (&raw mut search) as LPARAM) };
    (!search.hwnd.is_null()).then_some(search.hwnd)
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == STATUS {
        return CURRENT_STATUS.get() as LRESULT;
    } else if msg == SOURCE_STATUS {
        return (SOURCES.get() | DISPLAY_RESULT.get()) as LRESULT;
    } else if msg == AUDIO_STATUS {
        return AUDIO_READY.get() as LRESULT;
    } else if msg == GUARD_STATUS {
        return GUARD_FAILED.get() as LRESULT;
    } else if msg == SHORTCUT_STATUS {
        return SHORTCUT_MASK.get().into();
    } else if msg == TRAY {
        // Explorer can deliver callbacks directly to the window procedure.
        // Leave the popup and all preference updates on the main message loop.
        if tray_activation(l) {
            unsafe { PostMessageW(hwnd, TRAY_OPEN, 0, 0) };
        }
        return 0;
    } else if msg == WM_COMMAND && l == 0 {
        unsafe { PostMessageW(hwnd, TRAY_COMMAND, w & 0xffff, 0) };
        return 0;
    }
    if msg == WM_POWERBROADCAST && matches!(w, 7 | 10 | 18) {
        unsafe {
            PostMessageW(hwnd, events::BATTERY, 0, 0);
        }
    }
    if msg == WM_DISPLAYCHANGE || msg == WM_SETTINGCHANGE
        || msg == WM_DEVICECHANGE && w == 7 // DBT_DEVNODES_CHANGED
        || msg == WM_POWERBROADCAST && matches!(w, 7 | 18)
    // automatic or user resume
    {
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

fn tray_activation(notification: LPARAM) -> bool {
    let event = notification as u32 & 0xffff;
    let icon = (notification as u32 >> 16) & 0xffff;
    match icon {
        0 => matches!(event, WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU),
        TRAY_ICON => matches!(event, WM_CONTEXTMENU | NIN_SELECT | NIN_KEYSELECT),
        _ => false,
    }
}

fn tray_icon(hwnd: HWND, status: Status, operation: u32) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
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
        Status::Off => "RockyKit · Automatic HDR off",
        Status::NuvioFormatUnavailable => "RockyKit · Video HDR format unknown",
    };
    for (dest, ch) in data.szTip.iter_mut().zip(label.encode_utf16()) {
        *dest = ch;
    }
    let success = unsafe { Shell_NotifyIconW(operation, &data) != 0 };
    if success && operation == NIM_ADD {
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) };
    }
    success
}

fn tray_menu(agent: &Agent, displays: &[display::Display]) -> u32 {
    fn item(menu: HMENU, id: u32, label: &str, state: Option<bool>, enabled: bool) {
        let (text, check) = match state {
            Some(true) => (format!("{label} · On"), MF_CHECKED),
            Some(false) => (format!("{label} · Off"), MF_UNCHECKED),
            None => (label.to_owned(), 0),
        };
        let text: Vec<_> = text.encode_utf16().chain([0]).collect();
        let flags = MF_STRING | check | if enabled { 0 } else { MF_GRAYED };
        unsafe { AppendMenuW(menu, flags, id as usize, text.as_ptr()) };
    }

    fn submenu(menu: HMENU, title: *const u16, items: impl FnOnce(HMENU)) {
        let popup = unsafe { CreatePopupMenu() };
        if popup.is_null() {
            return;
        }
        items(popup);
        if unsafe { AppendMenuW(menu, MF_POPUP | MF_STRING, popup as usize, title) } == 0 {
            unsafe { DestroyMenu(popup) };
        }
    }

    let hwnd = agent.hwnd;
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        AppendMenuW(
            menu,
            MF_STRING,
            OPEN_SYSTEM as usize,
            w!("Open RockyKit System"),
        );
        item(menu, OPEN_UTILITIES, "Open Utilities", None, true);
        let status = match agent.status {
            Status::Active if agent.prelaunching => w!("HDR active for a game launched with HDR"),
            Status::Active if agent.prefs.mode != Mode::Automatic => w!("Always HDR is active"),
            Status::Active
                if agent.watches.iter().any(|watch| watch.game_triggered)
                    || !agent.after_exit.is_empty() =>
            {
                w!("HDR active for game")
            }
            Status::Active => w!("HDR active for playback"),
            Status::Watching => w!("Watching for HDR"),
            Status::Paused => w!("Automatic switching is paused"),
            Status::Unsupported => w!("HDR unsupported on the active display"),
            Status::Error => w!("An HDR setting or display change needs attention"),
            Status::Off => w!("Automatic HDR switching is off"),
            Status::NuvioFormatUnavailable => w!("Video HDR format unknown"),
        };
        let prefs = &agent.prefs;
        let video = prefs.enabled && !prefs.video_disabled;
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(menu, SWITCH_HDR, "Auto HDR", Some(prefs.enabled), true);
        item(
            menu,
            SWITCH_GAME,
            "Game Mode",
            Some(prefs.game_mode.enabled),
            true,
        );
        if GUARD_FAILED.get() {
            item(menu, 0, "Game controls unavailable", None, false);
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        submenu(menu, w!("HDR controls"), |menu| {
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, status);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            submenu(menu, w!("HDR mode"), |popup| {
                for (index, mode) in Mode::ALL.into_iter().enumerate() {
                    item(
                        popup,
                        FIRST_MODE + index as u32,
                        mode.label(),
                        Some(prefs.enabled && prefs.mode == mode),
                        prefs.enabled,
                    );
                }
            });
            item(
                menu,
                SWITCH_STEAM,
                "HDR-ready Steam games",
                Some(!prefs.steam_hdr_disabled),
                true,
            );
            let pause = if let Some(until) = agent.pause_until {
                let minutes = until
                    .saturating_duration_since(Instant::now())
                    .as_secs()
                    .div_ceil(60);
                format!("Pause HDR switching ({minutes} min left)")
            } else {
                "Pause HDR switching".to_owned()
            };
            item(menu, PAUSE, &pause, Some(agent.paused), prefs.enabled);
            if prefs.enabled {
                submenu(menu, w!("Pause for"), |popup| {
                    for (index, minutes) in PAUSE_MINUTES.into_iter().enumerate() {
                        item(
                            popup,
                            FIRST_PAUSE + index as u32,
                            &format!("{minutes} minutes"),
                            None,
                            true,
                        );
                    }
                });
            }
            if agent.active_game().is_some() {
                AppendMenuW(
                    menu,
                    MF_STRING,
                    FORGET_GAME as usize,
                    w!("Stop switching for this game"),
                );
            }
        });
        submenu(menu, w!("Video playback"), |menu| {
            item(
                menu,
                SWITCH_VIDEO,
                "Video detection",
                Some(video),
                prefs.enabled,
            );
            if super::player_setup::nuvio::available() {
                item(
                    menu,
                    SWITCH_NUVIO,
                    "Built-in player HDR reader",
                    Some(video && prefs.nuvio_selected()),
                    video,
                );
            }
            item(
                menu,
                SWITCH_LABELS,
                "HDR media labels",
                Some(video && !prefs.video_labels_disabled),
                video,
            );
            item(
                menu,
                SWITCH_FULLSCREEN,
                "Fullscreen only",
                Some(video && prefs.fullscreen_video),
                video,
            );
            item(
                menu,
                SWITCH_RTX_VIDEO,
                "RTX Video HDR",
                Some(video && prefs.rtx_video),
                video,
            );
            submenu(menu, w!("Streaming sites"), |popup| {
                for (index, site) in StreamingSite::ALL.into_iter().enumerate() {
                    item(
                        popup,
                        FIRST_SITE + index as u32,
                        site.label(),
                        Some(video && prefs.streaming_sites.contains(&site)),
                        video,
                    );
                }
            });
        });
        if !displays.is_empty() {
            submenu(menu, w!("Displays"), |menu| {
                for (index, display) in displays.iter().enumerate() {
                    let label = format!(
                        "{}  {}{}",
                        display.gdi.trim_start_matches(r"\\.\DISPLAY"),
                        display.name.replace('&', "&&"),
                        if display.primary { " (primary)" } else { "" }
                    );
                    item(
                        menu,
                        FIRST_DISPLAY + index as u32,
                        &label,
                        Some(display.enabled),
                        true,
                    );
                }
            });
        }
        item(menu, AUDIO_MENU, "Audio devices…", None, true);
        submenu(menu, w!("Preferences"), |menu| {
            item(
                menu,
                SWITCH_AUDIO_KEYS,
                "Audio shortcuts",
                Some(prefs.audio_keys),
                true,
            );
            item(
                menu,
                SWITCH_RULES,
                "Automation",
                Some(prefs.rules.enabled),
                true,
            );
            item(
                menu,
                SWITCH_STARTUP,
                "Start with Windows",
                Some(starts_with_windows(&agent.prefs_path)),
                true,
            );
            item(
                menu,
                SWITCH_SHORTCUTS,
                "Global shortcuts",
                Some(prefs.shortcuts),
                true,
            );
        });
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, QUIT as usize, w!("Restore HDR and quit"));
        let mut at = POINT::default();
        GetCursorPos(&mut at);
        SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            at.x,
            at.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        // Dismiss Explorer's foreground activation after a tracked tray popup.
        PostMessageW(hwnd, WM_NULL, 0, 0);
        if command == 0 {
            let icon = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_ICON,
                ..Default::default()
            };
            Shell_NotifyIconW(NIM_SETFOCUS, &icon);
        }
        command as u32
    }
}

pub fn run(path: &Path) -> io::Result<()> {
    let prefs = Preferences::load(path);
    if !needs_tray(&prefs, starts_with_windows(path), workbench_open()) {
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
    super::player_setup::sync(
        path,
        prefs.enabled && !prefs.video_disabled,
        prefs.use_nuvio(),
    );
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
    struct WindowClass(windows_sys::Win32::Foundation::HINSTANCE);
    impl Drop for WindowClass {
        fn drop(&mut self) {
            unsafe { UnregisterClassW(CLASS, self.0) };
        }
    }
    let _window_class = WindowClass(instance);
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
    EVENT_PENDING.set(false);
    CURRENT_STATUS.set(Status::Watching);
    // TaskbarCreated lets us register the icon when Explorer is ready or restarts.
    let tray_active = tray_icon(hwnd, Status::Watching, NIM_ADD);
    let mut agent = Agent {
        hwnd,
        guard: Default::default(),
        events: Default::default(),
        deferred_power: false,
        awake: Default::default(),
        background: Vec::new(),
        guard_window: null_mut(),
        mode_games: None,
        mode_scan: None,
        prefs_path: path.to_owned(),
        prefs,
        foreground_hook: None,
        show_hook: None,
        video_listener: None,
        watches: Vec::new(),
        automatic_games: Vec::new(),
        game_library_scan: None,
        game_library_checked: None,
        ownership: Ownership::default(),
        foreground: null_mut(),
        demand: BTreeSet::new(),
        paused: false,
        pause_until: None,
        stopping: false,
        timer: false,
        nuvio_playback_timer: false,
        force: false,
        status: Status::Watching,
        tray_active,
        hotkeys: 0,
        bound_keys: [None; 3],
        rtx_video: false,
        after_exit: BTreeMap::new(),
        prelaunching: false,
    };
    agent.configure();
    agent.refresh(true);
    if agent.tracking() && agent.foreground_hook.is_none() {
        agent.set_status(Status::Error);
    }
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        match message.message {
            REFRESH => {
                let force = message.wParam != 0;
                if message.wParam == 2 {
                    agent.ownership.retry_refusals();
                }
                if force && !agent.tray_active {
                    agent.tray_active = tray_icon(hwnd, agent.status, NIM_ADD);
                }
                agent.schedule(force);
                // The pending timer reads the latest state for the entire burst.
                EVENT_PENDING.set(agent.timer);
            }
            WM_TIMER if message.wParam == DEBOUNCE => {
                unsafe { KillTimer(hwnd, DEBOUNCE) };
                agent.timer = false;
                EVENT_PENDING.set(false);
                let force = std::mem::take(&mut agent.force);
                agent.refresh(force);
            }
            WM_TIMER if message.wParam == GAME_TIMING => agent.refresh(true),
            WM_TIMER
                if message.wParam == PAD_TIMER
                    && agent.guard.controller != 0
                    && agent.guard_window == unsafe { GetForegroundWindow() } =>
            {
                use ::windows::Win32::UI::Input::XboxController::*;
                let pressed = agent.guard.controller_press();
                if pressed & XINPUT_GAMEPAD_Y.0 != 0 {
                    agent.command(HOTKEY_HDR)
                } else if pressed & XINPUT_GAMEPAD_X.0 != 0 {
                    agent.command(PAUSE)
                }
            }
            WM_TIMER if message.wParam == NUVIO_PLAYBACK_TIMER && agent.nuvio_playback_timer => {
                agent.refresh(false)
            }
            WM_TIMER if message.wParam == PAUSE_TIMER => {
                if agent
                    .pause_until
                    .is_some_and(|until| Instant::now() >= until)
                {
                    agent.set_pause(false, None);
                }
            }
            WM_HOTKEY
                if AUDIO_READY.get()
                    && matches!(message.wParam as u32, CYCLE_OUTPUT | CYCLE_MIC) =>
            {
                crate::utility::audio::cycle(message.wParam as u32 == CYCLE_OUTPUT)
            }
            WM_HOTKEY
                if SHORTCUTS.iter().enumerate().any(|(index, command)| {
                    message.wParam == *command as usize && agent.hotkeys & (1 << index) != 0
                }) =>
            {
                agent.command(message.wParam as u32)
            }
            PRELAUNCH if agent.prefs.enabled && !agent.paused && !agent.stopping => {
                agent.remember_window(null_mut(), message.wParam as u32);
                agent.refresh(true);
            }
            VISIBLE_WINDOW if agent.show_hook.is_some() => {
                let window = message.wParam as HWND;
                let process = pid(window);
                if process != 0 {
                    agent.awake.attach(agent.hwnd, process, &agent.prefs);
                    if !agent.tracking() {
                        continue;
                    }
                    agent.remember_window(window, process);
                    if agent.watches.iter().any(|watch| watch.pid == process) {
                        agent.schedule(false);
                    }
                }
            }
            awake::MEDIA_CHANGED => agent.awake.changed(message.wParam != 0),
            awake::APP_EXIT => agent.awake.reap(),
            events::UNPLUG => agent.events.pause(),
            events::BATTERY => {
                if agent.guard.temporary_power() {
                    agent.deferred_power = true;
                } else {
                    agent.events.power(
                        !agent.stopping && agent.prefs.rules.enabled && agent.prefs.rules.battery,
                    );
                }
            }
            WM_TIMER if message.wParam == events::STORAGE_TIMER => {
                agent.events.storage(hwnd, TRAY_ICON)
            }
            RELOAD => agent.reload_settings(),
            GAME_LIBRARY_READY => agent.game_library_ready(),
            GAME_FOCUS => {
                agent.game_focus();
                if agent.tracking() {
                    agent.schedule(false);
                }
            }
            MODE_LIBRARY_READY => {
                if let Some(games) = agent.mode_scan.as_ref().and_then(|r| r.try_recv().ok()) {
                    agent.mode_scan = None;
                    agent.mode_games = Some(games);
                    agent.guard_window = null_mut();
                    agent.game_focus();
                }
            }
            TRAY_COMMAND => agent.command(message.wParam as u32),
            STOP => agent.command(QUIT),
            PLAYBACK_SIGNAL if matches!(message.lParam, 1 | 2) => {
                agent.playback_signal(message.wParam as u32, message.lParam == 1);
            }
            TRAY_RECREATE => {
                agent.tray_active = tray_icon(hwnd, agent.status, NIM_ADD);
            }
            TRAY_OPEN => {
                let displays = display::list().unwrap_or_default();
                let command = tray_menu(&agent, &displays);
                if let Some(display) = command
                    .checked_sub(FIRST_DISPLAY)
                    .and_then(|index| displays.get(index as usize))
                {
                    agent.toggle_display(display);
                } else {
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
    AUDIO_READY.set(false);
    AGENT_WINDOW.set(null_mut());
    unsafe { DestroyWindow(hwnd) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread, time::Duration};
    use windows_sys::Win32::Foundation::FILETIME;

    mod nuvio;
    mod players;

    #[test]
    fn window_markers_match_without_converting_media_titles() {
        for title in [
            "[RockyKit HDR] 🎬",
            "[RockyKit SDR] 映画",
            "[RockyKit HDR]",
            "[RockyKit ňDR] ",
            "",
            "HDR10",
        ] {
            assert_eq!(
                marker_from_units(&title.encode_utf16().collect::<Vec<_>>()),
                super::super::mpv_marker(title)
            );
        }
    }

    #[test]
    fn diagnostic_reasons_are_static_and_composable() {
        assert_eq!(describe(0), "");
        assert!(describe(ALWAYS | REFUSED).contains("Windows refused"));
        assert!(describe(GAME_BACKGROUND | MANUAL).contains("manual display change"));
        assert_eq!(describe(STEAM | SDR), "HDR-ready Steam game · SDR detected");
    }
    #[test]
    fn tray_switches_keep_the_agent_only_while_needed() {
        assert!(window().is_null());
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("hdr-v1.json");
        let off = hdr_core::shortcut::Binding::Off;
        Preferences {
            // Exercise source switches with the master off so this control test
            // never acts on playback or games running on the test machine.
            enabled: false,
            video_disabled: true,
            shortcut_keys: hdr_core::shortcut::Shortcuts {
                toggle_hdr: off.clone(),
                cycle_mode: off.clone(),
                pause: off,
            },
            ..Default::default()
        }
        .save(&path)
        .unwrap();
        let mutex = unsafe { CreateMutexW(null(), 0, WORKBENCH) };
        assert!(!mutex.is_null());
        let workbench = WorkbenchPresence(Some(unsafe { OwnedHandle::from_raw_handle(mutex) }));
        let agent_path = path.clone();
        let host = thread::spawn(move || run(&agent_path));
        let until = |ready: &dyn Fn() -> bool| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !ready() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(20));
            }
            ready()
        };
        let command = |id| {
            let hwnd = window();
            assert!(!hwnd.is_null());
            let mut result = 0;
            assert_ne!(
                unsafe {
                    SendMessageTimeoutW(
                        hwnd,
                        WM_COMMAND,
                        id as usize,
                        0,
                        SMTO_ABORTIFHUNG,
                        3000,
                        &mut result,
                    )
                },
                0,
                "tray command {id} failed"
            );
        };
        let result = std::panic::catch_unwind(|| {
            assert!(until(&|| status() == Some(Status::Off)));
            assert!(!Preferences::load(&path).steam_hdr_disabled);
            command(SWITCH_STEAM);
            assert!(until(&|| Preferences::load(&path).steam_hdr_disabled));
            command(SWITCH_STEAM);
            assert!(until(&|| !Preferences::load(&path).steam_hdr_disabled));
            command(SWITCH_STEAM);
            assert!(until(&|| Preferences::load(&path).steam_hdr_disabled));
            command(SWITCH_VIDEO);
            assert!(until(&|| !Preferences::load(&path).video_disabled));
            assert!(Preferences::load(&path).nuvio_selected());
            command(SWITCH_NUVIO);
            assert!(until(&|| !Preferences::load(&path).nuvio_selected()));
            command(SWITCH_VIDEO);
            assert!(until(&|| Preferences::load(&path).video_disabled));
            command(SWITCH_HDR);
            assert!(until(&|| status() == Some(Status::Watching)));
            command(FIRST_PAUSE);
            assert!(until(&|| status() == Some(Status::Paused)));
            command(PAUSE);
            assert!(until(&|| status() == Some(Status::Watching)));
            command(SWITCH_HDR);
            assert!(until(&|| status() == Some(Status::Off)));
            assert!(!Preferences::load(&path).enabled);
            assert!(!window().is_null());
            command(SWITCH_SHORTCUTS);
            assert!(until(&|| Preferences::load(&path).shortcuts));
            command(SWITCH_GAME);
            assert!(until(&|| Preferences::load(&path).game_mode.enabled));
            drop(workbench);
            assert!(until(&|| status() == Some(Status::Off)));
            assert!(!window().is_null());
            command(SWITCH_SHORTCUTS);
            assert!(until(&|| !Preferences::load(&path).shortcuts));
            assert!(!window().is_null());
            command(SWITCH_GAME);
            assert!(until(&|| window().is_null()));
            assert!(!Preferences::load(&path).game_mode.enabled);
        });
        if !host.is_finished() {
            unsafe { PostMessageW(window(), STOP, 0, 0) };
        }
        host.join().unwrap().unwrap();
        if let Err(error) = result {
            std::panic::resume_unwind(error);
        }
        assert!(window().is_null());
    }

    #[test]
    fn tray_dependencies_do_not_run_inactive_features() {
        let prefs = Preferences {
            fullscreen_video: true,
            ..Default::default()
        };
        assert!(!needs_tray(&prefs, false, false));
        assert!(needs_tray(&prefs, true, false));
        assert!(needs_tray(&prefs, false, true));
        let mut only_game = Preferences::default();
        only_game.game_mode.enabled = true;
        assert!(needs_tray(&only_game, false, false));
        let audio = Preferences {
            audio_keys: true,
            ..Default::default()
        };
        assert!(needs_tray(&audio, false, false));
        let mut rules = Preferences::default();
        rules.rules.enabled = true;
        assert!(needs_tray(&rules, false, false));
    }

    #[test]
    fn tray_handles_legacy_and_version_four_activation() {
        assert!(tray_activation(WM_RBUTTONUP as LPARAM));
        assert!(tray_activation(WM_LBUTTONUP as LPARAM));
        let v4 = |notification| ((TRAY_ICON << 16) | notification) as LPARAM;
        assert!(tray_activation(v4(WM_CONTEXTMENU)));
        assert!(tray_activation(v4(NIN_KEYSELECT)));
        assert!(tray_activation(v4(NIN_SELECT)));
        assert!(!tray_activation(v4(WM_RBUTTONUP)));
        assert!(!tray_activation(((77 << 16) | WM_CONTEXTMENU) as LPARAM));
    }

    #[test]
    #[ignore = "requires an HDR display and a Windows fixture that opens a foreground window"]
    fn game_delays_and_prelaunch_restore_display() {
        let Ok(game) = std::env::var("ROCKYKIT_TEST_GAME_EXE") else {
            return;
        };
        assert_eq!(
            std::env::var("ROCKYKIT_TEST_DISPLAY_SWITCH").as_deref(),
            Ok("1")
        );
        let fixture = || {
            display::list()
                .unwrap()
                .into_iter()
                .map(|d| (d.stable_id, d.enabled))
                .collect::<BTreeMap<_, _>>()
        };
        let original = fixture();
        assert!(original.values().any(|&enabled| !enabled));
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("hdr-v1.json");
        Preferences {
            enabled: true,
            games: vec![game.clone()],
            game_timing: BTreeMap::from([(
                game.clone(),
                super::super::GameTiming {
                    start_seconds: 2,
                    stop_seconds: 3,
                },
            )]),
            ..Default::default()
        }
        .save(&path)
        .unwrap();
        let host = thread::spawn(move || run(&path));
        let wait = |wanted, seconds| {
            let deadline = Instant::now() + Duration::from_secs(seconds);
            while status() != Some(wanted) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(30));
            }
            assert_eq!(status(), Some(wanted));
        };
        let result = std::panic::catch_unwind(|| {
            wait(Status::Watching, 5);
            let mut example = Command::new(game).spawn().unwrap();
            let start = Instant::now();
            println!("Waiting for game start delay");
            wait(Status::Active, 8);
            let start_delay = start.elapsed();
            let active = fixture();
            example.wait().unwrap();
            let exit = Instant::now();
            println!("Waiting for game exit delay");
            wait(Status::Watching, 6);
            let stop_delay = exit.elapsed();
            assert_ne!(active, original);
            assert!(start_delay >= Duration::from_secs(2), "{start_delay:?}");
            assert!(stop_delay >= Duration::from_secs(2), "{stop_delay:?}");
            assert_eq!(fixture(), original);
            assert!(prelaunch());
            println!("Waiting for pre-launch HDR");
            wait(Status::Active, 5);
            assert!(
                display::list()
                    .unwrap()
                    .iter()
                    .any(|d| d.primary && d.enabled)
            );
        });
        let hwnd = window();
        if !hwnd.is_null() {
            unsafe { PostMessageW(hwnd, STOP, 0, 0) };
        }
        host.join().unwrap().unwrap();
        assert_eq!(fixture(), original);
        if let Err(error) = result {
            std::panic::resume_unwind(error);
        }
    }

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
    #[ignore = "switches the physical primary display when explicitly enabled"]
    fn primary_mode_restores_the_original_hdr_state_on_quit() {
        if std::env::var_os("ROCKYKIT_TEST_DISPLAY_SWITCH").as_deref()
            != Some(std::ffi::OsStr::new("1"))
        {
            return;
        }
        let original = display::list()
            .unwrap()
            .into_iter()
            .find(|display| display.primary)
            .expect("an HDR-capable primary display");
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("hdr-v1.json");
        Preferences {
            enabled: true,
            mode: Mode::Primary,
            video_disabled: true,
            ..Default::default()
        }
        .save(&path)
        .unwrap();
        let start = Instant::now();
        let host = thread::spawn(move || run(&path));
        while start.elapsed() < Duration::from_secs(10)
            && status() != Some(Status::Active)
            && !host.is_finished()
        {
            thread::sleep(Duration::from_millis(25));
        }
        let activation_time = start.elapsed();
        let active_status = status();
        let states = || {
            display::list()
                .unwrap()
                .into_iter()
                .find(|display| display.stable_id == original.stable_id)
                .map(|display| display.enabled)
        };
        let active_state = states();
        let stop = Instant::now();
        let hwnd = window();
        if !hwnd.is_null() {
            unsafe { PostMessageW(hwnd, STOP, 0, 0) };
        }
        let deadline = stop + Duration::from_secs(10);
        while !host.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(25));
        }
        let stopped = host.is_finished();
        let restored_state = states();
        if !stopped || restored_state != Some(original.enabled) {
            let _ = original.set(original.enabled);
        }
        assert!(stopped, "watcher did not stop after restoring HDR");
        host.join().unwrap().unwrap();
        assert_eq!(
            active_status,
            Some(Status::Active),
            "observed display state {active_state:?}"
        );
        assert_eq!(active_state, Some(true));
        assert_eq!(restored_state, Some(original.enabled));
        println!(
            "{}: initial HDR {}, observed on after {} ms, original state restored after {} ms",
            original.name,
            original.enabled,
            activation_time.as_millis(),
            stop.elapsed().as_millis()
        );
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
