//! Nuvio supports a per-user libmpv selection at its next launch.
//! Only the watcher reconciles this setting. The workbench reads status on demand.
use super::{Preferences, add_file, matches_file, remove_file};
use directories::BaseDirs;
use std::{
    ffi::OsString,
    fs,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_SZ,
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
        },
        UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
        },
    },
    core::w,
};

#[cfg(target_arch = "x86_64")]
const BACKEND: &[u8] = include_bytes!(env!("ROCKYKIT_NUVIO_DLL"));
#[cfg(not(target_arch = "x86_64"))]
const BACKEND: &[u8] = &[];

const KEY: *const u16 = w!("Environment");
const MACHINE: *const u16 = w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment");
const NAME: *const u16 = w!("NUVIO_LIBMPV_PATH");
const FILE: &str = "RockyKit/Playback/rockykit-nuvio-v1.dll";

fn installed(dirs: &BaseDirs) -> bool {
    dirs.data_local_dir()
        .join("Nuvio/Cache/native-player-bridge/windows")
        .is_dir()
        || dirs.config_dir().join("Nuvio").is_dir()
}

pub(crate) fn available() -> bool {
    !BACKEND.is_empty() && BaseDirs::new().is_some_and(|dirs| installed(&dirs))
}

// A foreign value, unexpected registry type, excessive length or access error
// must never be interpreted as permission to replace a setting.
fn read(hive: HKEY, key: *const u16) -> Result<Option<PathBuf>, ()> {
    let mut data = [0u16; 2048];
    let mut bytes = size_of_val(&data) as u32;
    match unsafe {
        RegGetValueW(
            hive,
            key,
            NAME,
            RRF_RT_REG_SZ | RRF_NOEXPAND,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    } {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS if bytes >= 2 && bytes.is_multiple_of(2) => {
            let value = &data[..bytes as usize / 2 - 1];
            if value.contains(&0) || value.is_empty() {
                return Err(());
            }
            Ok(Some(OsString::from_wide(value).into()))
        }
        _ => Err(()),
    }
}

fn custom_backend(file: &Path) -> bool {
    !matches!(read(HKEY_LOCAL_MACHINE, MACHINE), Ok(None))
        || std::env::var_os("NUVIO_LIBMPV_PATH")
            .is_some_and(|value| !value.is_empty() && value != file.as_os_str())
}

fn update(file: &Path, enabled: bool) -> bool {
    // Re-read after staging the file, in case another app changed the selection.
    let Ok(current) = read(HKEY_CURRENT_USER, KEY) else {
        return false;
    };
    let result = if enabled {
        let value: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        if current.is_some() || custom_backend(file) || value.len() > 2048 {
            return false;
        }
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                KEY,
                NAME,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * size_of::<u16>()) as u32,
            )
        }
    } else {
        if current.as_deref() != Some(file) {
            return false;
        }
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME) }
    };
    if result != ERROR_SUCCESS {
        return false;
    }
    // Refresh Explorer's environment for ordinary shortcut launches. No idle worker.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            w!("Environment") as isize,
            SMTO_ABORTIFHUNG,
            100,
            null_mut(),
        );
    }
    true
}

fn regular(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

// Separate the policy and owned-file operations from the real Windows setting.
fn reconcile(
    file: &Path,
    enabled: bool,
    current: Option<&Path>,
    custom: bool,
    change: impl FnOnce(bool) -> bool,
) {
    if BACKEND.is_empty()
        || !file.is_absolute()
        || !file.ancestors().take(3).all(regular)
        || current.is_some_and(|path| path != file)
    {
        return;
    }
    if enabled {
        if !custom && add_file(file, BACKEND) && current.is_none() && !change(true) {
            remove_file(file, BACKEND);
        }
    } else {
        if current.is_some() {
            if !matches!(file.try_exists(), Ok(false)) && !matches_file(file, BACKEND) {
                return;
            }
            if !change(false) {
                return;
            }
        }
        // Nuvio can still have the file open. A later sync retries removal.
        remove_file(file, BACKEND);
    }
}

pub(crate) fn sync(dirs: &BaseDirs, enabled: bool) {
    if BACKEND.is_empty() || (enabled && !installed(dirs)) {
        return;
    }
    let file = dirs.data_local_dir().join(FILE);
    if let Ok(current) = read(HKEY_CURRENT_USER, KEY) {
        reconcile(
            &file,
            enabled,
            current.as_deref(),
            enabled && custom_backend(&file),
            |on| update(&file, on),
        );
    }
}

pub(crate) fn note(prefs: &Preferences) -> &'static str {
    let Some(dirs) = BaseDirs::new() else {
        return "";
    };
    if BACKEND.is_empty() || !installed(&dirs) {
        return "";
    }
    let file = dirs.data_local_dir().join(FILE);
    let Ok(current) = read(HKEY_CURRENT_USER, KEY) else {
        return "The decoder setting is unavailable. RockyKit will leave it unchanged.";
    };
    if current.as_deref().is_some_and(|path| path != file) || custom_backend(&file) {
        return "Your player uses a custom decoder. RockyKit keeps it and checks available HDR labels.";
    }
    if current.is_some() {
        if !prefs.use_nuvio() {
            return "The player’s startup setting is still present. Refresh status to check removal.";
        }
        if !matches_file(&file, BACKEND) {
            return "RockyKit could not verify its HDR reader. Check the decoder setting.";
        }
        return "The player loads RockyKit’s HDR reader on launch. If the player was open, reopen it once.";
    }
    if prefs.use_nuvio() {
        return "The HDR reader is not set up yet. Refresh status to check again.";
    }
    if !prefs.nuvio_selected() || prefs.video_disabled {
        return "Enable the built-in player HDR reader for unlabelled streams. This sets a Windows user environment variable. Reopen the player after changes.";
    }
    "Auto HDR sets a Windows user environment variable to load RockyKit’s HDR reader in a compatible player. Turning it off removes the setting. Reopen the player after changes."
}

#[cfg(test)]
pub(crate) fn test_backend(profile: &Path) -> PathBuf {
    let file = profile.join(FILE);
    reconcile(&file, true, None, false, |enable| enable);
    assert!(file.is_file());
    file
}

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    use super::*;

    #[test]
    fn install_is_idempotent_and_removal_drops_reference_first() {
        let root = tempfile::tempdir().unwrap();
        let file = test_backend(root.path());
        assert!(matches_file(&file, BACKEND));
        reconcile(&file, true, Some(&file), false, |_| panic!());
        reconcile(&file, false, Some(&file), false, |_| false);
        assert!(file.exists());
        reconcile(&file, false, Some(&file), false, |on| !on && file.is_file());
        assert!(!file.exists());
        let mut cleared = false;
        reconcile(&file, false, Some(&file), false, |on| {
            cleared = !on;
            true
        });
        assert!(cleared);
    }

    #[test]
    fn preserve_custom_settings_and_files_and_roll_back_failed_setup() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join(FILE);
        let foreign = root.path().join("other.dll");
        for enabled in [true, false] {
            reconcile(&file, enabled, Some(&foreign), false, |_| panic!());
        }
        reconcile(&file, true, None, true, |_| panic!());
        assert!(!file.exists());
        reconcile(&file, true, None, false, |_| false);
        assert!(!file.exists());
        fs::write(&file, b"unrelated").unwrap();
        reconcile(&file, true, None, false, |_| panic!());
        reconcile(&file, false, Some(&file), false, |_| panic!());
        assert_eq!(fs::read(&file).unwrap(), b"unrelated");
    }
}
