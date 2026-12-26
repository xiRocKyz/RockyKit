// One message-only window while optional Workbench shortcuts or history are enabled.
use super::{Report, Row};
use crate::Workbench;
use slint::ComponentHandle;
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::PathBuf,
    ptr::{null, null_mut},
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
        let event = if msg == WM_CLIPBOARDUPDATE {
            "clip-update"
        } else if w == 1 {
            "pin-now"
        } else {
            "preview-selected"
        };
        CLIENT.with(|slot| {
            if let Some(weak) = slot.borrow().as_ref() {
                let _ =
                    weak.upgrade_in_event_loop(move |ui| ui.invoke_action(event.into(), "".into()));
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
fn copied(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let _close = Clipboard;
        for marker in [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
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
fn plain(hwnd: HWND, s: &str) -> bool {
    let text = s.encode_utf16().chain([0]).collect::<Vec<_>>();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        let _close = Clipboard;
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

#[derive(Default)]
pub(crate) struct Desktop {
    hwnd: HWND,
    clip: bool,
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
        if matches!(a, "clip-toggle" | "pin-toggle" | "preview-toggle") && !self.init(ui) {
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
                }
            }
            "clip-update" if self.clip => {
                if let Some(s) = copied(self.hwnd) {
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
                            if plain(self.hwnd, &entry.0) {
                                "Plain text ready to paste with Ctrl+V."
                            } else {
                                "Clipboard busy."
                            }
                            .into(),
                        )
                    }
                }
            }
            "pin-toggle" | "preview-toggle" => {
                let (key, id, flag) = if a == "pin-toggle" {
                    (b'T', 1, &mut self.pin)
                } else {
                    (32, 2, &mut self.preview)
                };
                if *flag {
                    unsafe {
                        UnregisterHotKey(self.hwnd, id);
                    }
                    *flag = false;
                } else {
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
                if !self.pin {
                    self.release_pins()
                }
            }
            "pin-now" if self.pin => self.toggle_pin(),
            "preview-selected" if self.preview => return selected(),
            _ => return None,
        }
        self.show(ui);
        if !self.preview && !self.clip && !self.pin {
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
