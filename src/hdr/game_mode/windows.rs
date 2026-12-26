//! The watcher owns both hooks. Only a matching foreground game needs one.
//! No text conversion, event history, file I/O or UI work in either callback.
use super::{ALT, CTRL, InstalledGame, Preferences, SHIFT, WIN, WIN_KEY, known_game, parse};
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*},
};

struct Filter {
    window: HWND,
    masks: [u16; 256],
    // Suppress repeats and the matching release even if a modifier goes up first.
    held: [u64; 4],
}

impl Filter {
    fn new(window: HWND, global: &[String], local: &[String]) -> Self {
        let mut state = Self {
            window,
            masks: [0; 256],
            held: [0; 4],
        };
        for name in global.iter().chain(local) {
            if let Some((key, _)) = parse(name) {
                state.masks[key.key as usize] |= 1 << key.mods;
            }
        }
        state
    }

    fn suppress(&mut self, key: u8, up: bool, mods: impl FnOnce() -> u8) -> bool {
        let idx = key as usize;
        let held = &mut self.held[idx / 64];
        let bit = 1u64 << (idx % 64);
        if *held & bit != 0 {
            if up {
                *held &= !bit;
            }
            return true;
        }
        if up || self.masks[idx] == 0 {
            return false;
        }
        if key == WIN_KEY || self.masks[idx] & (1 << mods()) != 0 {
            *held |= bit;
            return true;
        }
        false
    }
}

thread_local! {
    static FILTER: RefCell<Option<Box<Filter>>> = const { RefCell::new(None) };
}

fn modifiers() -> u8 {
    let down = |vk| unsafe { GetAsyncKeyState(vk) < 0 };
    let mut mask = 0;
    if down(0x11) {
        mask |= CTRL
    }
    if down(0x12) {
        mask |= ALT
    }
    if down(0x10) {
        mask |= SHIFT
    }
    if down(0x5b) || down(0x5c) {
        mask |= WIN
    }
    mask
}

fn block(key: u8, up: bool) -> bool {
    FILTER.with(|slot| {
        let Ok(mut filter) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(filter) = filter.as_mut() else {
            return false;
        };
        filter.masks[key as usize] != 0
            && filter.window == unsafe { GetForegroundWindow() }
            && filter.suppress(key, up, modifiers)
    })
}

unsafe extern "system" fn keyboard(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32
        && matches!(
            w as u32,
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP
        )
    {
        let event = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        if let Ok(key) = u8::try_from(event.vkCode)
            && block(
                if key == 0x5c { WIN_KEY } else { key },
                matches!(w as u32, WM_KEYUP | WM_SYSKEYUP),
            )
        {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}

unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let key = match w as u32 {
            WM_MBUTTONDOWN | WM_MBUTTONUP => 4,
            WM_XBUTTONDOWN | WM_XBUTTONUP => {
                match unsafe { (*(l as *const MSLLHOOKSTRUCT)).mouseData } >> 16 {
                    1 => 5,
                    2 => 6,
                    _ => 0,
                }
            }
            _ => 0,
        };
        if key != 0 && block(key, matches!(w as u32, WM_MBUTTONUP | WM_XBUTTONUP)) {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}

#[derive(Default)]
pub(crate) struct Guard {
    pub controller: u16,
    pub close: Option<(String, bool)>,
    held: u16,
    bindings: [u16; 2],
    effects: super::effects::Effects,
    keyboard: HHOOK,
    mouse: HHOOK,
}

impl Guard {
    pub(crate) fn temporary_power(&self) -> bool {
        self.effects.power.is_some()
    }
    pub fn controller_press(&mut self) -> u16 {
        use ::windows::Win32::UI::Input::XboxController::*;
        let mut state = XINPUT_STATE::default();
        let buttons = if unsafe { XInputGetState(0, &mut state) } == 0 {
            state.Gamepad.wButtons.0
        } else {
            0
        };
        self.pressed(buttons)
    }
    fn pressed(&mut self, buttons: u16) -> u16 {
        use ::windows::Win32::UI::Input::XboxController::*;
        let mut mask = 0;
        for (binding, command) in self
            .bindings
            .iter()
            .zip([XINPUT_GAMEPAD_Y.0, XINPUT_GAMEPAD_X.0])
        {
            if *binding != 0 && buttons & *binding == *binding {
                mask |= command;
            }
        }
        let pressed = mask & !self.held;
        self.held = mask;
        pressed
    }
    pub fn clear(&mut self) {
        self.controller = 0;
        self.bindings = [0; 2];
        self.close = None;
        self.held = 0;
        FILTER.with(|slot| *slot.borrow_mut() = None);
        for handle in [&mut self.keyboard, &mut self.mouse] {
            if !handle.is_null() {
                unsafe { UnhookWindowsHookEx(*handle) };
                *handle = null_mut();
            }
        }
        self.effects = Default::default();
    }

    pub fn focus(
        &mut self,
        window: HWND,
        path: &str,
        prefs: &Preferences,
        games: &[InstalledGame],
    ) -> bool {
        let known = std::cell::LazyCell::new(|| known_game(prefs, games, path));
        let mut actions = prefs.game_mode.actions(path, || *known);
        prefs.rules.merge(path, &mut actions);
        self.close = actions
            .iter()
            .find_map(|a| a.strip_prefix("close:"))
            .map(|p| (p.to_owned(), actions.iter().any(|a| a == "reopen")));
        use ::windows::Win32::UI::Input::XboxController::*;
        for (index, (key, _)) in super::choices::PAD.iter().enumerate() {
            if let Some(pair) = actions
                .iter()
                .find(|s| super::channel(s) == *key)
                .and_then(|s| super::choices::chord(s))
            {
                self.bindings[index] = pair;
                self.controller |= [XINPUT_GAMEPAD_Y.0, XINPUT_GAMEPAD_X.0][index];
            }
        }
        let applied = self.effects.start(window, &actions, prefs);
        let (global, local) = prefs.game_mode.rules(path, || *known);
        if global.is_empty() && local.is_empty() {
            return applied;
        }
        let filter = Box::new(Filter::new(window, global, local));
        let needs_keys = filter.masks[7..].iter().any(|&m| m != 0);
        let needs_mouse = filter.masks[4..7].iter().any(|&m| m != 0);
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            if needs_keys {
                self.keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0);
            }
            if needs_mouse {
                self.mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0);
            }
        }
        if (needs_keys && self.keyboard.is_null()) || (needs_mouse && self.mouse.is_null()) {
            self.clear();
            return false;
        }
        FILTER.with(|slot| *slot.borrow_mut() = Some(filter));
        applied
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a Windows desktop session"]
    fn native_hooks_only_exist_for_matching_profiles() {
        let mut prefs = Preferences::default();
        let exe = r"C:\Fixture\game.exe";
        prefs.game_mode.enabled = true;
        prefs.game_mode.profiles.push(super::super::Profile {
            actions: vec![],
            exe: exe.into(),
            inherit: false,
            keys: vec!["F24".into(), "Mouse5".into()],
        });
        let mut guard = Guard::default();
        // A non-window target makes this registration test unable to suppress real input.
        let target = HWND_MESSAGE;
        assert!(guard.focus(target, r"C:\Fixture\other.exe", &prefs, &[]));
        assert!(guard.keyboard.is_null() && guard.mouse.is_null());
        assert!(guard.focus(target, exe, &prefs, &[]));
        assert!(!guard.keyboard.is_null() && !guard.mouse.is_null());
        assert!(!block(135, false));
        guard.clear();
        assert!(guard.keyboard.is_null() && guard.mouse.is_null());
        FILTER.with(|slot| assert!(slot.borrow().is_none()));
    }
    #[test]
    fn custom_controller_pairs_trigger_once_per_press() {
        use ::windows::Win32::UI::Input::XboxController::*;
        let mut guard = Guard::default();
        let pair = XINPUT_GAMEPAD_START.0 | XINPUT_GAMEPAD_A.0;
        guard.bindings = [pair, XINPUT_GAMEPAD_LEFT_SHOULDER.0 | XINPUT_GAMEPAD_B.0];
        assert_eq!(guard.pressed(XINPUT_GAMEPAD_A.0), 0);
        assert_eq!(guard.pressed(pair), XINPUT_GAMEPAD_Y.0);
        assert_eq!(guard.pressed(pair), 0);
        assert_eq!(guard.pressed(0), 0);
        assert_eq!(guard.pressed(pair), XINPUT_GAMEPAD_Y.0);
        assert_eq!(guard.pressed(guard.bindings[1]), XINPUT_GAMEPAD_X.0);
        guard.clear();
        assert_eq!(guard.pressed(pair), 0);
    }
    #[test]
    fn matches_only_configured_chords_and_preserves_key_pairing() {
        let mut f = Filter::new(
            null_mut(),
            &["Alt+Tab".into(), "Win".into()],
            &["Mouse5".into()],
        );
        assert!(!f.suppress(9, false, || 0));
        assert!(!f.suppress(9, false, || ALT | SHIFT));
        assert!(f.suppress(9, false, || ALT));
        assert!(f.suppress(9, false, || 0));
        assert!(f.suppress(9, true, || 0));
        assert!(!f.suppress(9, true, || ALT));
        assert!(f.suppress(WIN_KEY, false, || CTRL));
        assert!(!f.suppress(b'A', false, || panic!()));
        assert!(f.suppress(6, false, || 0));
        assert!(!f.suppress(5, false, || 0));
    }
}
