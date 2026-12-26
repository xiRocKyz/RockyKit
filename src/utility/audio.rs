use super::{Report, Row};
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::*,
        System::Com::{StructuredStorage::*, *},
    },
    core::{GUID, HRESULT, IUnknown_Vtbl, Interface, PCWSTR, PWSTR},
};

pub(super) struct Apartment(bool);
impl Apartment {
    pub(super) fn open() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

// PolicyConfig is optional and has no public Win32 binding. Use only this IID.
// ABI reference: github.com/frgnca/AudioDeviceCmdlets/blob/master/SOURCE/IPolicyConfig.cs
windows::core::imp::define_interface!(Policy, PolicyVtable, 0xf8679f50_850a_41cf_9c72_430f290290c8);
#[repr(C)]
pub struct PolicyVtable {
    base: IUnknown_Vtbl,
    unused: [usize; 10],
    set: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}
pub(super) fn string(p: PWSTR) -> Option<String> {
    unsafe {
        if p.is_null() {
            return None;
        }
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}
fn id(d: &IMMDevice) -> Option<String> {
    string(unsafe { d.GetId().ok()? })
}
fn name(d: &IMMDevice) -> Option<String> {
    let key = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };
    unsafe {
        let mut prop = d.OpenPropertyStore(STGM_READ).ok()?.GetValue(&key).ok()?;
        let label = PropVariantToStringAlloc(&prop).ok().and_then(string);
        let _ = PropVariantClear(&mut prop);
        label
    }
}
pub(super) fn devices() -> Option<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).ok() }
}
fn current(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Option<String> {
    id(&unsafe { e.GetDefaultAudioEndpoint(flow, eConsole).ok()? })
}
fn set(id: &str) -> bool {
    let wide: Vec<_> = id.encode_utf16().chain([0]).collect();
    let class = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    unsafe {
        let Ok(policy): windows::core::Result<Policy> =
            CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER)
        else {
            return false;
        };
        (policy.vtable().set)(policy.as_raw(), PCWSTR(wide.as_ptr()), eConsole).is_ok()
    }
}
pub(super) fn list() -> Report {
    let _com = Apartment::open();
    let Some(e) = devices() else {
        return Report::message("Audio endpoints unavailable.");
    };
    let mut rows = Vec::new();
    for (label, flow) in [("Output", eRender), ("Microphone", eCapture)] {
        let active = current(&e, flow);
        let Ok(items) = (unsafe { e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) }) else {
            continue;
        };
        for i in 0..unsafe { items.GetCount() }.unwrap_or(0).min(64) {
            let Ok(d) = (unsafe { items.Item(i) }) else {
                continue;
            };
            let Some(key) = id(&d) else { continue };
            let selected = Some(&key) == active.as_ref();
            rows.push(Row {
                title: name(&d).unwrap_or_else(|| format!("Device {}", i + 1)),
                detail: label.into(),
                button: if selected {
                    "".into()
                } else {
                    "Set default".into()
                },
                value: if selected {
                    "Default".into()
                } else {
                    "".into()
                },
                key,
                ..Default::default()
            })
        }
    }
    Report {
        summary: "Active audio devices".into(),
        rows,
    }
}
fn next_device(rows: &[Row], flow: &str) -> Option<String> {
    let devices = rows.iter().filter(|r| r.detail == flow).collect::<Vec<_>>();
    if devices.len() < 2 {
        return None;
    }
    let index = devices
        .iter()
        .position(|r| r.button.is_empty())
        .map_or(0, |i| (i + 1) % devices.len());
    Some(devices[index].key.clone())
}
pub(crate) fn cycle(output: bool) {
    let _com = Apartment::open();
    if let Some(key) = next_device(&list().rows, if output { "Output" } else { "Microphone" }) {
        set(&key);
    }
}
pub(super) fn shortcuts(ui: &crate::Workbench, toggle: bool) {
    use crate::hdr::{Preferences, agent};
    let Some(path) = Preferences::path() else {
        return;
    };
    let mut prefs = Preferences::load(&path);
    if toggle {
        prefs.audio_keys = !prefs.audio_keys;
        if prefs.save(&path).is_err() || agent::apply(prefs.enabled).is_err() {
            ui.set_util_status("Could not update audio shortcuts.".into());
            return;
        }
    }
    ui.set_audio_keys(prefs.audio_keys);
    let mut report = list();
    if prefs.audio_keys {
        report.summary = if toggle {
            "Requested shortcuts. Refresh to check availability."
        } else if agent::audio_ready() {
            "Ctrl+Alt+F9 cycles outputs · Ctrl+Alt+F10 cycles microphones"
        } else {
            "Shortcuts unavailable. Check for conflicts or restart the tray watcher."
        }
        .into()
    }
    report.show(ui)
}
pub(super) fn select(key: &str) -> Report {
    let _com = Apartment::open();
    let ok = set(key);
    let mut out = list();
    out.summary = if ok && out.rows.iter().any(|r| r.key == key && r.button.is_empty()) {
        "Windows default updated."
    } else {
        "The driver or Windows did not accept the change."
    }
    .into();
    out
}

#[derive(Default)]
pub(crate) struct Restore(Vec<(EDataFlow, String, String)>);
impl Restore {
    pub(crate) fn switch(&mut self, output: bool, key: &str) -> bool {
        let _com = Apartment::open();
        let Some(e) = devices() else { return false };
        let flow = if output { eRender } else { eCapture };
        let Some(old) = current(&e, flow) else {
            return false;
        };
        if key == old {
            return true;
        }
        if !list()
            .rows
            .iter()
            .any(|r| r.key == key && (r.detail == "Output") == output)
            || !set(key)
        {
            return false;
        }
        self.0.push((flow, old, key.into()));
        true
    }
}
impl Drop for Restore {
    fn drop(&mut self) {
        if self.0.is_empty() {
            return;
        }
        let _com = Apartment::open();
        if let Some(e) = devices() {
            for (flow, old, applied) in self.0.drain(..).rev() {
                if current(&e, flow).as_ref() == Some(&applied) {
                    set(&old);
                }
            }
        }
    }
}
pub(crate) fn popup(owner: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::*};
    let devices = list();
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        if devices.rows.is_empty() {
            AppendMenuW(menu, MF_GRAYED, 0, windows_sys::w!("No active devices"));
        }
        for (i, r) in devices.rows.iter().enumerate() {
            let caption = format!("{} · {}", r.detail, r.title.replace('&', "&&"));
            let name = caption.encode_utf16().chain([0]).collect::<Vec<_>>();
            AppendMenuW(
                menu,
                MF_STRING
                    | if r.button.is_empty() {
                        MF_CHECKED | MF_GRAYED
                    } else {
                        0
                    },
                i + 1,
                name.as_ptr(),
            );
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(owner);
        let item = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            owner,
            std::ptr::null(),
        );
        DestroyMenu(menu);
        PostMessageW(owner, WM_NULL, 0, 0);
        if let Some(row) = devices.rows.get(item.wrapping_sub(1) as usize) {
            let _com = Apartment::open();
            if !set(&row.key) {
                MessageBoxW(
                    owner,
                    windows_sys::w!("Windows did not accept the audio change."),
                    windows_sys::w!("RockyKit"),
                    MB_ICONWARNING,
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn cycle_stays_on_selected_flow() {
        let rows = [
            ("A", "Output", false),
            ("B", "Microphone", true),
            ("C", "Output", true),
        ]
        .map(|(key, kind, on)| super::Row {
            key: key.into(),
            detail: kind.into(),
            button: if on { "" } else { "Select" }.into(),
            ..Default::default()
        });
        assert_eq!(super::next_device(&rows, "Output").as_deref(), Some("A"));
        assert!(super::next_device(&rows, "Microphone").is_none())
    }
    #[test]
    #[ignore = "uses Windows audio endpoints, read only"]
    fn read_devices() {
        let report = super::list();
        assert!(
            report
                .rows
                .iter()
                .all(|r| !r.key.is_empty() && !r.title.is_empty())
        );
        assert_eq!(report.summary, "Active audio devices");
    }
}
