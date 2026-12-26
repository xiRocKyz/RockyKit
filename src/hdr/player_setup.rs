use super::{Preferences, mpv_script};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};
use windows_sys::Win32::{
    Foundation::GENERIC_READ,
    Storage::FileSystem::{
        DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        FileDispositionInfo, SetFileInformationByHandle,
    },
};

pub(super) mod nuvio;

const SCRIPT: &str = "scripts/rockykit-automatic-hdr-v1.lua";

pub fn sync(preferences: &Path, enabled: bool, nuvio_enabled: bool) {
    // The desktop regression watcher uses temporary preferences and separate player profiles.
    if Preferences::path().as_deref() != Some(preferences) {
        return;
    }
    if let Some(dirs) = directories::BaseDirs::new() {
        sync_profiles(preferences, dirs.config_dir(), enabled);
        nuvio::sync(&dirs, nuvio_enabled);
    }
}

pub(super) fn sync_profiles(preferences: &Path, roaming: &Path, enabled: bool) {
    let bytes = mpv_script(preferences);
    for dir in ["mpv", "mpv.net"] {
        update(&roaming.join(dir).join(SCRIPT), bytes.as_bytes(), enabled);
    }
    stremio_profile(preferences, roaming, enabled);
}

pub(super) fn stremio_profile(preferences: &Path, roaming: &Path, enabled: bool) {
    let bytes = mpv_script(preferences);
    let root = preferences.with_file_name("hdr-playback-v1");
    let lua = root.join("rockykit.lua");
    let config = root.join("stremio.conf");
    let setting = roaming.join("Stremio/mpv-config.txt");
    let (Some(lua_path), Some(config_path)) = (lua.to_str(), config.to_str()) else {
        return;
    };
    let conf = format!("script=\"{}\"\n", lua_path.replace('\\', "/"));
    if enabled {
        if setting.exists() && !matches_file(&setting, config_path.as_bytes()) {
            return;
        }
        if add_file(&lua, bytes.as_bytes()) && add_file(&config, conf.as_bytes()) {
            add_file(&setting, config_path.as_bytes());
        }
    } else {
        // Drop the player's reference first, and only if the pointer is still ours.
        remove_file(&setting, config_path.as_bytes());
        if !matches_file(&setting, config_path.as_bytes()) {
            remove_file(&config, conf.as_bytes());
            remove_file(&lua, bytes.as_bytes());
        }
    }
}

fn update(path: &Path, bytes: &[u8], enabled: bool) {
    if enabled {
        add_file(path, bytes);
    } else {
        remove_file(path, bytes);
    }
}

fn matches_file(path: &Path, bytes: &[u8]) -> bool {
    File::open(path).is_ok_and(|file| matches_contents(&file, bytes))
}

fn matches_contents(mut file: &File, bytes: &[u8]) -> bool {
    // Compare even the bundled playback library in bounded chunks. Keep
    // the last read to detect trailing bytes on a changing file.
    let mut data = [0; 4096];
    for expected in bytes.chunks(data.len()) {
        let chunk = &mut data[..expected.len()];
        if file.read_exact(chunk).is_err() || chunk != expected {
            return false;
        }
    }
    matches!(file.read(&mut data[..1]), Ok(0))
}

fn add_file(path: &Path, bytes: &[u8]) -> bool {
    if path.exists() {
        return matches_file(path, bytes);
    }
    let create = || -> io::Result<()> {
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(parent)?;
        let mut pending = tempfile::NamedTempFile::new_in(parent)?;
        pending.write_all(bytes)?;
        pending.persist_noclobber(path)?;
        Ok(())
    };
    create().is_ok() || matches_file(path, bytes)
}

fn remove_file(path: &Path, bytes: &[u8]) {
    // Verify and delete using the same handle. Deny concurrent writes and replacement.
    let Ok(file) = OpenOptions::new()
        .access_mode(GENERIC_READ | DELETE)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    else {
        return;
    };
    if matches_contents(&file, bytes) {
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                (&raw const disposition).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_owned_files_across_chunks_and_rejects_trailing_data() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("component");
        let mut bytes = vec![7; 8193];
        fs::write(&path, &bytes).unwrap();
        assert!(matches_file(&path, &bytes));
        assert!(!matches_file(&path, &bytes[..8192]));
        bytes[4096] = 8;
        assert!(!matches_file(&path, &bytes));
        remove_file(&path, &bytes);
        assert!(path.is_file());
    }

    #[test]
    fn automatically_stages_only_owned_player_files() {
        let root = tempfile::tempdir().unwrap();
        let roaming = root.path().join("Roaming");
        let prefs = root.path().join("RockyKit/hdr-v1.json");
        let pointer = roaming.join("Stremio/mpv-config.txt");
        let mpv = roaming.join("mpv").join(SCRIPT);
        let mpv_net = roaming.join("mpv.net").join(SCRIPT);
        sync_profiles(&prefs, &roaming, true);
        assert!(mpv.is_file() && mpv_net.is_file());
        let config = fs::read_to_string(&pointer).unwrap();
        assert!(fs::read_to_string(config).unwrap().starts_with("script="));
        sync_profiles(&prefs, &roaming, true);
        fs::write(&pointer, b"user-selected.conf").unwrap();
        fs::write(&mpv, b"-- A user script").unwrap();
        sync_profiles(&prefs, &roaming, true);
        sync_profiles(&prefs, &roaming, false);
        assert_eq!(fs::read(&pointer).unwrap(), b"user-selected.conf");
        assert_eq!(fs::read(&mpv).unwrap(), b"-- A user script");
        assert!(!mpv_net.exists());
        let isolated = root.path().join("second-profile");
        sync_profiles(&prefs, &isolated, true);
        sync_profiles(&prefs, &isolated, false);
        assert!(!isolated.join("Stremio/mpv-config.txt").exists());
    }
}
