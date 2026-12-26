// One message-only window while optional Workbench shortcuts or history are enabled.
use super::{Report, Row};
use crate::Workbench;
use slint::ComponentHandle;
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::PathBuf,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
thread_local! {static CLIENT:RefCell<Option<slint::Weak<Workbench>>>=const{RefCell::new(None)};}
const CLASS: *const u16 = w!("RockyKit.Tools.v1");
const TEXT: u32 = 13;
unsafe extern "system" fn dispatch(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE || msg == WM_HOTKEY {
        let event = match (msg, w) {
            (WM_CLIPBOARDUPDATE, _) => "clip-update",
            (WM_HOTKEY, 1) => "pin-now",
            (WM_HOTKEY, 2) => "preview-selected",
            (WM_HOTKEY, 3) => "clip-paste",
            _ => return 0,
        };
        let target = if event == "clip-paste" {
            PasteTarget::current()
        } else {
            None
        };
        CLIENT.with(|slot| {
            if let Some(weak) = slot.borrow().as_ref() {
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    if event != "clip-paste" || target.is_some() && target == PasteTarget::current()
                    {
                        ui.invoke_action(event.into(), "".into())
                    }
                });
            }
        });
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}
struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
impl Clipboard {
    fn open(hwnd: HWND) -> Option<Self> {
        (unsafe { OpenClipboard(hwnd) } != 0).then(|| Self)
    }
    fn copied(&self) -> Option<String> {
        unsafe {
            for marker in [
                w!("ExcludeClipboardContentFromMonitorProcessing"),
                w!("CanIncludeInClipboardHistory"),
                w!("CanUploadToCloudClipboard"),
                w!("Clipboard Viewer Ignore"),
            ] {
                if IsClipboardFormatAvailable(RegisterClipboardFormatW(marker)) != 0 {
                    return None;
                }
            }
            let mem = GetClipboardData(TEXT);
            if mem.is_null() {
                return None;
            }
            let n = GlobalSize(mem) / 2;
            if n == 0 || n > 16385 {
                return None;
            }
            let p = GlobalLock(mem).cast::<u16>();
            if p.is_null() {
                return None;
            }
            let data = std::slice::from_raw_parts(p, n);
            let text =
                String::from_utf16_lossy(&data[..data.iter().position(|&c| c == 0).unwrap_or(n)]);
            GlobalUnlock(mem);
            (!text.is_empty()).then_some(text)
        }
    }
    fn plain(&self, s: &str) -> bool {
        let text = s.encode_utf16().chain([0]).collect::<Vec<_>>();
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
            if mem.is_null() {
                return false;
            }
            let p = GlobalLock(mem).cast::<u16>();
            if p.is_null() {
                GlobalFree(mem);
                return false;
            }
            p.copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(mem);
            if EmptyClipboard() == 0 || SetClipboardData(TEXT, mem).is_null() {
                GlobalFree(mem);
                return false;
            }
            true
        }
    }
}

// Wait briefly for the shortcut keys to come up. Cancel if focus or clipboard
// ownership changes before the paste. The pending request holds no text.
#[derive(Clone, Copy, PartialEq, Eq)]
struct PasteTarget {
    foreground: usize,
    focus: usize,
    sequence: u32,
}
impl PasteTarget {
    fn current() -> Option<Self> {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let foreground = GetForegroundWindow();
            if foreground.is_null()
                || GetGUIThreadInfo(0, &mut info) == 0
                || info.hwndActive != foreground
                || info.hwndFocus.is_null()
                || !info.hwndMenuOwner.is_null()
            {
                return None;
            }
            Some(Self {
                foreground: foreground as usize,
                focus: info.hwndFocus as usize,
                sequence: GetClipboardSequenceNumber(),
            })
        }
    }
    fn paste(self, hwnd: HWND) -> bool {
        let Some(clipboard) = Clipboard::open(hwnd) else {
            return false;
        };
        if Self::current() != Some(self) {
            return false;
        }
        let Some(s) = clipboard.copied() else {
            return false;
        };
        if Self::current() != Some(self) || !clipboard.plain(&s) {
            return false;
        }
        let target = Self {
            sequence: unsafe { GetClipboardSequenceNumber() },
            ..self
        };
        drop(clipboard);
        if Self::current() != Some(target) {
            return false;
        }
        let key = |code, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: code,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let keys = [
            key(VK_CONTROL, 0),
            key(VK_V, 0),
            key(VK_V, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        unsafe {
            SendInput(keys.len() as u32, keys.as_ptr(), size_of::<INPUT>() as i32)
                == keys.len() as u32
        }
    }
}

#[derive(Default)]
pub(crate) struct Desktop {
    hwnd: HWND,
    clip: bool,
    paste: bool,
    pending: Option<(PasteTarget, Instant)>,
    release: slint::Timer,
    pin: bool,
    preview: bool,
    items: VecDeque<(String, bool)>,
    pinned: Vec<(HWND, u32)>,
}
fn owner(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, &mut pid);
    }
    pid
}
fn set_pin(window: HWND, enabled: bool) -> bool {
    unsafe {
        SetWindowPos(
            window,
            if enabled {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            },
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
        ) != 0
    }
}
impl Desktop {
    fn try_paste(&mut self, ui: &Workbench) {
        let Some((target, start)) = self.pending.take() else {
            return;
        };
        if start.elapsed() > Duration::from_secs(2) || PasteTarget::current() != Some(target) {
            return;
        }
        if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_V]
            .iter()
            .any(|v| unsafe { GetAsyncKeyState(*v as i32) } < 0)
        {
            self.pending = Some((target, start));
            let weak = ui.as_weak();
            self.release.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(40),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.invoke_action("clip-paste-ready".into(), "".into());
                    }
                },
            );
        } else if !target.paste(self.hwnd) {
            ui.set_notice("Plain paste unavailable for this clipboard or application.".into());
        }
    }
    fn release_pins(&mut self) {
        for (hwnd, pid) in self.pinned.drain(..) {
            if owner(hwnd) == pid {
                set_pin(hwnd, false);
            }
        }
    }
    fn toggle_pin(&mut self) {
        let hwnd = unsafe { GetForegroundWindow() };
        let pid = owner(hwnd);
        if hwnd.is_null()
            || pid == 0
            || unsafe { hwnd == GetShellWindow() || hwnd == GetDesktopWindow() }
        {
            return;
        }
        self.pinned.retain(|(w, p)| owner(*w) == *p);
        if let Some(i) = self.pinned.iter().position(|x| x.0 == hwnd) {
            if set_pin(hwnd, false) {
                self.pinned.swap_remove(i);
            }
        } else if self.pinned.len() < 32
            && unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 } & WS_EX_TOPMOST == 0
            && set_pin(hwnd, true)
        {
            self.pinned.push((hwnd, pid))
        }
    }
    fn init(&mut self, ui: &Workbench) -> bool {
        if !self.hwnd.is_null() {
            return true;
        }
        unsafe {
            let instance = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(dispatch),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            });
            self.hwnd = CreateWindowExW(
                0,
                CLASS,
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                instance,
                null(),
            );
        }
        CLIENT.with(|slot| *slot.borrow_mut() = Some(ui.as_weak()));
        !self.hwnd.is_null()
    }
    fn insert(&mut self, text: String) {
        if self.items.iter().any(|x| x.0 == text) {
            return;
        }
        if self.items.len() >= 20 {
            if let Some(i) = self.items.iter().rposition(|x| !x.1) {
                self.items.remove(i);
            } else {
                return;
            }
        }
        self.items.push_front((text, false));
    }
    pub(crate) fn show(&self, ui: &Workbench) {
        ui.set_clip_enabled(self.clip);
        ui.set_paste_enabled(self.paste);
        ui.set_pin_enabled(self.pin);
        ui.set_explorer_enabled(self.preview);
        if ui.get_page() == "system"
            && ui.get_system_tab() == "utilities"
            && ui.get_util_id() == "util-clipboard"
        {
            let rows = self
                .items
                .iter()
                .enumerate()
                .map(|(i, (text, pin))| Row {
                    title: text
                        .chars()
                        .take(150)
                        .collect::<String>()
                        .replace(['\n', '\r'], " "),
                    detail: format!("{} characters", text.chars().count()),
                    button: "Copy plain".into(),
                    key: i.to_string(),
                    value: if *pin { "Unpin" } else { "Pin" }.into(),
                    ..Default::default()
                })
                .collect();
            Report {
                summary: format!("{} / 20 in memory", self.items.len()),
                rows,
            }
            .show(ui)
        }
    }
    pub(crate) fn action(&mut self, ui: &Workbench, a: &str, v: &str) -> Option<PathBuf> {
        if matches!(
            a,
            "clip-toggle" | "clip-paste-toggle" | "pin-toggle" | "preview-toggle"
        ) && !self.init(ui)
        {
            ui.set_notice("Desktop listener unavailable.".into());
            return None;
        }
        match a {
            "clip-toggle" => {
                if self.clip {
                    unsafe {
                        RemoveClipboardFormatListener(self.hwnd);
                    }
                    self.clip = false;
                    self.items.clear()
                } else if super::confirm(
                    "Enable text history?",
                    "Copied text may contain secrets. Keep up to 20 items in memory while the Workbench is open? Turning this off clears all entries.",
                ) {
                    self.clip = unsafe { AddClipboardFormatListener(self.hwnd) } != 0;
                    if !self.clip {
                        ui.set_notice("Text history unavailable.".into());
                    }
                }
            }
            "clip-update" if self.clip => {
                if let Some(s) = Clipboard::open(self.hwnd).and_then(|c| c.copied()) {
                    self.insert(s)
                } else {
                    return None;
                }
            }
            "clip-clear" => self.items.clear(),
            "clip-pin" | "clip-copy" if self.clip => {
                if let Some(entry) = v.parse::<usize>().ok().and_then(|i| self.items.get_mut(i)) {
                    if a == "clip-pin" {
                        entry.1 = !entry.1
                    } else {
                        ui.set_notice(
                            if Clipboard::open(self.hwnd).is_some_and(|c| c.plain(&entry.0)) {
                                "Plain text ready to paste with Ctrl+V."
                            } else {
                                "Clipboard busy."
                            }
                            .into(),
                        )
                    }
                }
            }
            "clip-paste" | "clip-paste-ready" if self.paste => {
                if a == "clip-paste" {
                    self.pending = PasteTarget::current().map(|target| (target, Instant::now()));
                }
                self.try_paste(ui);
                return None;
            }
            "pin-toggle" | "preview-toggle" | "clip-paste-toggle" => {
                let (key, id, flag) = match a {
                    "pin-toggle" => (VK_T, 1, &mut self.pin),
                    "preview-toggle" => (VK_SPACE, 2, &mut self.preview),
                    _ => (VK_V, 3, &mut self.paste),
                };
                if *flag {
                    unsafe {
                        UnregisterHotKey(self.hwnd, id);
                    }
                    *flag = false;
                } else if id != 3
                    || super::confirm(
                        "Enable plain paste?",
                        "Ctrl+Alt+V will replace clipboard formatting with plain text and paste into the active window. This shortcut works without enabling history.",
                    )
                {
                    *flag = unsafe {
                        RegisterHotKey(
                            self.hwnd,
                            id,
                            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                            key as u32,
                        )
                    } != 0;
                    if !*flag {
                        ui.set_notice("Shortcut already in use.".into())
                    }
                }
                if !self.paste {
                    self.pending = None;
                    self.release.stop();
                }
                if !self.pin {
                    self.release_pins()
                }
            }
            "pin-now" if self.pin => self.toggle_pin(),
            "preview-selected" if self.preview => return selected(),
            _ => return None,
        }
        self.show(ui);
        if !self.preview && !self.clip && !self.pin && !self.paste {
            self.close()
        }
        None
    }
    fn close(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        self.release_pins();
        CLIENT.with(|slot| slot.borrow_mut().take());
        unsafe {
            if self.clip {
                RemoveClipboardFormatListener(self.hwnd);
            }
            if self.pin {
                UnregisterHotKey(self.hwnd, 1);
            }
            if self.preview {
                UnregisterHotKey(self.hwnd, 2);
            }
            if self.paste {
                UnregisterHotKey(self.hwnd, 3);
            }
            DestroyWindow(self.hwnd);
            UnregisterClassW(CLASS, GetModuleHandleW(null()));
        }
        self.hwnd = null_mut();
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        self.close()
    }
}
fn selected() -> Option<PathBuf> {
    use windows::{
        Win32::{
            System::{Com::*, Variant::VARIANT},
            UI::Shell::*,
        },
        core::Interface,
    };
    let _apt = super::audio::Apartment::open();
    unsafe {
        let foreground = GetForegroundWindow();
        let windows: IShellWindows =
            CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).ok()?;
        for i in 0..windows.Count().ok()?.min(128) {
            let Ok(item) = windows.Item(&VARIANT::from(i)) else {
                continue;
            };
            let Ok(browser) = item.cast::<IWebBrowser2>() else {
                continue;
            };
            if browser
                .HWND()
                .ok()
                .is_none_or(|w| w.0 != foreground as isize)
            {
                continue;
            }
            let view = browser
                .Document()
                .ok()?
                .cast::<IShellFolderViewDual>()
                .ok()?;
            let items = view.SelectedItems().ok()?;
            if items.Count().ok()? != 1 {
                continue;
            }
            let path = PathBuf::from(
                items
                    .Item(&VARIANT::from(0i32))
                    .ok()?
                    .Path()
                    .ok()?
                    .to_string(),
            );
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}
#[cfg(test)]
mod tests {
    #[test]
    fn pending_paste_is_bound_to_focus_and_clipboard() {
        let paste = super::PasteTarget {
            foreground: 8,
            focus: 12,
            sequence: 2,
        };
        assert!(
            paste
                != super::PasteTarget {
                    sequence: 3,
                    ..paste
                }
        );
        assert!(paste != super::PasteTarget { focus: 13, ..paste });
        assert!(
            paste
                != super::PasteTarget {
                    foreground: 9,
                    ..paste
                }
        );
    }
    #[test]
    fn pinned_entries_are_never_evicted_for_new_copies() {
        let mut h = super::Desktop::default();
        for i in 0..20 {
            h.insert(i.to_string());
            h.items[0].1 = true;
        }
        h.insert("new".into());
        assert_eq!(h.items.len(), 20);
        assert!(h.items.iter().all(|v| v.1));
    }
    #[test]
    fn history_deduplicates_and_keeps_pins() {
        let mut h = super::Desktop::default();
        h.insert("keep".into());
        h.items[0].1 = true;
        for i in 0..25 {
            h.insert(i.to_string());
            h.insert(i.to_string());
        }
        assert_eq!(h.items.len(), 20);
        assert!(h.items.back().unwrap().1)
    }
}
