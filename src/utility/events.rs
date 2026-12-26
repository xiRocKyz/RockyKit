use super::{audio, automation::Rules};
use std::{
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
};
use windows::{
    Media::Control::GlobalSystemMediaTransportControlsSessionManager as MediaManager,
    Win32::{Foundation::PROPERTYKEY, Media::Audio::*, System::WinRT::*},
    core::{PCWSTR, implement},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LocalFree},
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::Power::*,
        UI::{
            Shell::*,
            WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_APP},
        },
    },
    core::GUID,
};

pub(crate) const STORAGE_TIMER: usize = 6;
pub(crate) const BATTERY: u32 = WM_APP + 18;
pub(crate) const UNPLUG: u32 = WM_APP + 19;
const SAVER: GUID = GUID::from_u128(0xa1841308_3541_4fab_bc81_f71556f20b4a);
fn saver(id: GUID) -> bool {
    id.data1 == SAVER.data1
        && id.data2 == SAVER.data2
        && id.data3 == SAVER.data3
        && id.data4 == SAVER.data4
}
fn active() -> Option<GUID> {
    let mut id = null_mut();
    unsafe {
        if PowerGetActiveScheme(null_mut(), &mut id) != 0 || id.is_null() {
            return None;
        }
        let value = *id;
        LocalFree(id.cast());
        Some(value)
    }
}
struct Power(GUID);
impl Drop for Power {
    fn drop(&mut self) {
        if active().is_some_and(saver) {
            unsafe {
                PowerSetActiveScheme(null_mut(), &self.0);
            }
        }
    }
}
#[derive(Default)]
pub(crate) struct Events {
    low: bool,
    timer: bool,
    battery: Option<Power>,
    on_dc: bool,
    listener: Option<Listener>,
}
impl Events {
    pub(crate) fn configure(&mut self, hwnd: HWND, rules: &Rules, closing: bool, tray: u32) {
        let enabled = rules.enabled && !closing;
        if enabled && rules.storage {
            if !self.timer {
                self.timer = unsafe { SetTimer(hwnd, STORAGE_TIMER, 300_000, None) } != 0;
                self.storage(hwnd, tray)
            }
        } else if self.timer {
            unsafe {
                KillTimer(hwnd, STORAGE_TIMER);
            }
            self.timer = false;
            self.low = false;
        }
        if !enabled || rules.headphones.is_empty() {
            self.listener = None
        } else if self
            .listener
            .as_ref()
            .is_none_or(|l| l.id != rules.headphones)
        {
            self.listener = Listener::new(hwnd, &rules.headphones)
        }
        self.power(enabled && rules.battery);
    }
    pub(crate) fn power(&mut self, enabled: bool) {
        let mut status = SYSTEM_POWER_STATUS::default();
        if !enabled && !self.on_dc {
            return;
        }
        if enabled && unsafe { GetSystemPowerStatus(&mut status) } == 0 {
            return;
        }
        let dc = enabled && status.ACLineStatus == 0;
        if self.on_dc == dc {
            return;
        }
        self.on_dc = dc;
        if !dc {
            self.battery = None;
        } else if let Some(old) = active()
            && !saver(old)
            && unsafe { PowerSetActiveScheme(null_mut(), &SAVER) } == 0
        {
            self.battery = Some(Power(old))
        }
    }
    pub(crate) fn storage(&mut self, hwnd: HWND, tray: u32) {
        if !self.timer {
            return;
        }
        let Some(root) = std::env::var("SystemDrive")
            .ok()
            .filter(|s| s.len() == 2 && s.ends_with(':'))
        else {
            return;
        };
        let path = format!("{root}\\\0").encode_utf16().collect::<Vec<_>>();
        let mut free = 0;
        if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, null_mut(), null_mut()) } == 0 {
            return;
        }
        if free >= 10 << 30 {
            self.low = false;
            return;
        }
        if self.low {
            return;
        }
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: tray,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_WARNING,
            ..Default::default()
        };
        for (a, b) in data
            .szInfoTitle
            .iter_mut()
            .zip("RockyKit · Low storage".encode_utf16())
        {
            *a = b
        }
        for (a, b) in data.szInfo.iter_mut().zip(
            format!("Under 10 GiB free on {root} Open Storage Analyzer to review files.")
                .encode_utf16(),
        ) {
            *a = b
        }
        self.low = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } != 0;
    }
    pub(crate) fn pause(&self) {
        if self.listener.is_none() {
            return;
        }
        static ACTIVE: AtomicBool = AtomicBool::new(false);
        if ACTIVE.swap(true, Ordering::AcqRel) {
            return;
        }
        if std::thread::Builder::new()
            .name("pause-session".into())
            .spawn(|| {
                unsafe {
                    if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                        let _ = MediaManager::RequestAsync()
                            .and_then(|x| x.join())
                            .and_then(|m| m.GetCurrentSession())
                            .and_then(|s| s.TryPauseAsync())
                            .and_then(|v| v.join());
                        RoUninitialize();
                    }
                }
                ACTIVE.store(false, Ordering::Release);
            })
            .is_err()
        {
            ACTIVE.store(false, Ordering::Release);
        }
    }
}
#[implement(IMMNotificationClient)]
struct Watch {
    hwnd: usize,
    id: String,
    connected: AtomicBool,
}
#[allow(non_snake_case)]
impl IMMNotificationClient_Impl for Watch_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, state: DEVICE_STATE) -> windows::core::Result<()> {
        if !id.is_null() && unsafe { id.to_string() }.is_ok_and(|value| value == self.id) {
            let active = state == DEVICE_STATE_ACTIVE;
            if self.connected.swap(active, Ordering::AcqRel) && !active {
                unsafe {
                    PostMessageW(self.hwnd as HWND, UNPLUG, 0, 0);
                }
            }
        }
        Ok(())
    }
    fn OnDeviceRemoved(&self, id: &PCWSTR) -> windows::core::Result<()> {
        self.OnDeviceStateChanged(id, DEVICE_STATE_NOTPRESENT)
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        _: EDataFlow,
        _: ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}
struct Listener {
    id: String,
    devices: IMMDeviceEnumerator,
    watch: IMMNotificationClient,
    _com: audio::Apartment,
}
impl Listener {
    fn new(hwnd: HWND, id: &str) -> Option<Self> {
        let com = audio::Apartment::open();
        let devices = audio::devices()?;
        let watch: IMMNotificationClient = Watch {
            hwnd: hwnd as usize,
            id: id.into(),
            connected: AtomicBool::new(true),
        }
        .into();
        unsafe { devices.RegisterEndpointNotificationCallback(&watch).ok()? }
        Some(Self {
            id: id.into(),
            devices,
            watch,
            _com: com,
        })
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        unsafe {
            let _ = self
                .devices
                .UnregisterEndpointNotificationCallback(&self.watch);
        }
    }
}
