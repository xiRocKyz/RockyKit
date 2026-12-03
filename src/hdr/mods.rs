// Download, plan and rollback flow adapted from the pinned upstream mod worker (Apache-2.0).
use hdr_core::{
    gameinfo,
    library::{GameId, Store},
    mods::{self, Arch, Manifest, Mod, Source},
};
use hdr_win::{hash, http, process};
use std::{
    ffi::OsStr,
    fs,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

const RENODX_FILE: &str = "renodx.md";
const LUMA_FILE: &str = "luma.md";
const TAR_TIMEOUT: Duration = Duration::from_secs(120);

fn user_agent() -> String {
    format!("RockyKit/{} (HDR mod catalog)", env!("CARGO_PKG_VERSION"))
}
pub fn load_lists(folder: &Path) -> Vec<Mod> {
    let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap_or_default();
    let mut found = mods::parse_renodx(&read(RENODX_FILE));
    found.extend(mods::parse_luma(&read(LUMA_FILE)));
    found
}

fn fresh(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|time| SystemTime::now().duration_since(time).ok())
        .is_some_and(|age| age.as_secs() < mods::LIST_MAX_AGE_SECS)
}

fn refresh_lists(folder: &Path) {
    for (name, path) in [
        (RENODX_FILE, mods::RENODX_LIST),
        (LUMA_FILE, mods::LUMA_LIST),
    ] {
        let file = folder.join(name);
        if !fresh(&file)
            && let Ok(response) =
                http::get(mods::LIST_HOST, path, &user_agent(), mods::MAX_LIST_BYTES)
            && response.status == 200
            && fs::create_dir_all(folder).is_ok()
        {
            let _ = hdr_core::files::write_atomic(&file, &response.body);
        }
    }
}

/// What an install will do, worked out before the user is asked.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The game.
    pub game: GameId,
    /// The mod.
    pub entry: Mod,
    /// The download for the game's architecture.
    pub url: String,
    /// The game's architecture.
    pub arch: Arch,
    /// The folder the files go into (the program's).
    pub folder: PathBuf,
    /// ReShade's name in the game folder (RenoDX only).
    pub proxy: Option<&'static str>,
    /// The add-on's file name (RenoDX only).
    pub addon: Option<String>,
}

impl Plan {
    /// What will change, for the confirmation dialog.
    pub fn changes(&self) -> Vec<String> {
        let host = mods::trusted(&self.url).map_or("", |(host, _)| host);
        let mut lines = Vec::new();
        match (self.entry.source, self.proxy, &self.addon) {
            (Source::RenoDx, Some(proxy), Some(addon)) => {
                lines.push(format!(
                    "Download ReShade from reshade.me and add it as {proxy}"
                ));
                lines.push(format!("Download {addon} from {host} and add it"));
            }
            _ => lines.push(format!(
                "Download the mod from {host} and add its files: its own ReShade (dxgi.dll), its add-on and the Luma folder"
            )),
        }
        lines.push(format!("Into {}", self.folder.display()));
        lines.push(
            "Files it replaces are kept in RockyKit's folder and come back when you remove the mod"
                .to_owned(),
        );
        lines.push("Use this only in offline games without anti-cheat.".to_owned());
        lines
    }
}

/// Works out an install for a game's program, or says why it cannot be done.
///
/// # Errors
/// A sentence for the user.
pub fn plan(game: &GameId, entry: &Mod, program: &Path) -> Result<Plan, String> {
    let folder = program
        .parent()
        .ok_or("The game's folder is unknown.")?
        .to_path_buf();
    if folder
        .to_string_lossy()
        .to_lowercase()
        .contains(r"\windowsapps\")
    {
        return Err(
            "Games from the Microsoft Store are in a protected folder that mods can't be added to."
                .into(),
        );
    }
    let read = fs::File::open(program)
        .ok()
        .and_then(|mut file| mods::read_program(&mut file).ok().flatten())
        .ok_or_else(|| format!("RockyKit couldn't read {}.", program.display()))?;
    let url = entry
        .url(read.arch)
        .ok_or(match read.arch {
            Arch::X64 => "This mod is for 32-bit games, and this game is 64-bit.",
            Arch::X86 => "This mod is for 64-bit games, and this game is 32-bit.",
        })?
        .to_owned();
    if mods::trusted(&url).is_none() {
        return Err(
            "The mod's download isn't on a site RockyKit downloads from (GitHub or reshade.me)."
                .into(),
        );
    }
    let (proxy, addon) = match entry.source {
        Source::RenoDx => {
            let proxy = mods::proxy_dll(&read).ok_or(
                "The game uses Vulkan, which ReShade reaches another way. Install this one by hand.",
            )?;
            let addon = mods::file_name(&url).ok_or("The mod's file name can't be used.")?;
            (Some(proxy), Some(addon))
        }
        Source::Luma => (None, None),
    };
    Ok(Plan {
        game: game.clone(),
        entry: entry.clone(),
        url,
        arch: read.arch,
        folder,
        proxy,
        addon,
    })
}

/// Whether a program in the folder (or below it) is running.
fn running_in(folder: &Path) -> bool {
    let mut prefix = folder.to_string_lossy().to_lowercase();
    if !prefix.ends_with('\\') {
        prefix.push('\\');
    }
    process::pids()
        .into_iter()
        .filter_map(process::image_path)
        .any(|path| path.to_lowercase().starts_with(&prefix))
}

/// Downloads a file from a trusted site straight to disk.
fn fetch_to(url: &str, file: &Path) -> Result<(), String> {
    let (host, path) = mods::trusted(url).ok_or("The address isn't on a trusted site.")?;
    match http::download(host, path, &user_agent(), mods::MAX_DOWNLOAD_BYTES, file) {
        Ok(200) => Ok(()),
        Ok(status) => Err(format!("The download from {host} failed (HTTP {status}).")),
        Err(http::HttpError::TooLarge(max)) => Err(format!(
            "The download from {host} is larger than RockyKit accepts ({} MB).",
            max >> 20
        )),
        Err(http::HttpError::File(error)) => {
            Err(format!("RockyKit couldn't save the download ({error})."))
        }
        Err(_) => Err(format!(
            "The download from {host} failed. Check the connection and try again."
        )),
    }
}

/// The newest ReShade setup with add-on support, by the versioned link on
/// ReShade's home page (the short link redirects through plain http).
fn reshade_setup_to(file: &Path) -> Result<(), String> {
    let newest = http::get("reshade.me", "/", &user_agent(), mods::MAX_LIST_BYTES)
        .ok()
        .filter(|page| page.status == 200)
        .and_then(|page| mods::reshade_setup_url(&String::from_utf8_lossy(&page.body)));
    fetch_to(newest.as_deref().unwrap_or(mods::RESHADE_URL), file)
}

fn unpack(tar: &Path, archive: &Path, into: &Path, only: Option<&str>) -> Result<(), String> {
    if only.is_none() {
        let file = fs::File::open(archive).map_err(|error| error.to_string())?;
        let mut files = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
        let mut expanded = 0u64;
        if files.len() > 2048 {
            return Err("The archive contains too many files.".into());
        }
        for index in 0..files.len() {
            let member = files
                .by_index_raw(index)
                .map_err(|error| error.to_string())?;
            expanded = expanded.saturating_add(member.size());
            let name = member.name().map_err(|error| error.to_string())?;
            if member.is_symlink()
                || !local_mod_path(into, name.trim_end_matches('/'))
                || expanded > (512 << 20)
            {
                return Err("The archive contains an unsupported file path or size.".into());
            }
        }
    }
    let mut args: Vec<&OsStr> = vec![
        OsStr::new("-xf"),
        archive.as_os_str(),
        OsStr::new("-C"),
        into.as_os_str(),
    ];
    if let Some(only) = only {
        args.push(OsStr::new(only));
    }
    if process::run_hidden(tar, &args, TAR_TIMEOUT) {
        Ok(())
    } else {
        Err("The download couldn't be unpacked.".into())
    }
}

const CANCELED: &str = "Canceled. Nothing in the game folder was changed.";

fn run_install(
    plan: &Plan,
    mods_dir: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(&str, f32),
) -> Result<Manifest, String> {
    if running_in(&plan.folder) {
        return Err("Close the game first, then install the mod.".into());
    }
    let work = mods::work_folder(mods_dir, &plan.game);
    let download = work.join("download");
    let staged = work.join("staged");
    for dir in [&download, &staged] {
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir).map_err(|e| format!("RockyKit couldn't make a folder ({e})."))?;
    }
    let tar = process::system_folder()
        .map(|dir| dir.join("tar.exe"))
        .filter(|p| p.is_file())
        .ok_or("Windows' tar.exe, which unpacks the download, is missing.")?;
    let canceled = || cancel.load(Ordering::Relaxed);
    let files: Vec<(String, String)> = match (plan.entry.source, plan.proxy, &plan.addon) {
        (Source::RenoDx, Some(proxy), Some(addon)) => {
            progress("Downloading ReShade from reshade.me", 0.1);
            let setup = download.join("reshade-setup.exe");
            reshade_setup_to(&setup)?;
            if canceled() {
                return Err(CANCELED.into());
            }
            progress("Unpacking ReShade", 0.35);
            let dll = match plan.arch {
                Arch::X64 => "ReShade64.dll",
                Arch::X86 => "ReShade32.dll",
            };
            unpack(&tar, &setup, &staged, Some(dll))?;
            if !staged.join(dll).is_file() {
                return Err("ReShade wasn't in the download.".into());
            }
            if canceled() {
                return Err(CANCELED.into());
            }
            progress(&format!("Downloading {addon}"), 0.55);
            fetch_to(&plan.url, &staged.join(addon))?;
            vec![
                (dll.to_owned(), proxy.to_owned()),
                (addon.clone(), addon.clone()),
            ]
        }
        _ => {
            progress("Downloading the mod from GitHub", 0.15);
            let archive = download.join("mod.zip");
            fetch_to(&plan.url, &archive)?;
            if canceled() {
                return Err(CANCELED.into());
            }
            progress("Unpacking the mod", 0.5);
            unpack(&tar, &archive, &staged, None)?;
            let found =
                mods::files_in(&staged).map_err(|e| format!("The mod can't be used ({e})."))?;
            if found.is_empty() {
                return Err("The download held no files.".into());
            }
            found.into_iter().map(|f| (f.clone(), f)).collect()
        }
    };
    if canceled() {
        return Err(CANCELED.into());
    }
    progress("Copying the files into the game folder", 0.8);
    let mut manifest = Manifest {
        game: plan.game.clone(),
        name: plan.entry.name.clone(),
        source: plan.entry.source,
        author: plan.entry.author.clone(),
        url: plan.url.clone(),
        folder: plan.folder.display().to_string(),
        installed: SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        complete: false,
        files: Vec::new(),
        dirs: Vec::new(),
        absent: Vec::new(),
    };
    if files
        .iter()
        .any(|(_, target)| !local_mod_path(&plan.folder, target))
    {
        return Err("The mod would write through a link or an unsupported Windows path.".into());
    }
    let result = mods::place(
        mods_dir,
        &mut manifest,
        &staged,
        &files,
        &hash::sha256_hex,
        &canceled,
    );
    let _ = fs::remove_dir_all(&download);
    let _ = fs::remove_dir_all(&staged);
    match result {
        Ok(()) => Ok(manifest),
        Err(error) => {
            let undone = mods::remove(mods_dir, &manifest, &hash::sha256_hex).is_ok();
            Err(match (error.kind(), undone) {
                (std::io::ErrorKind::Interrupted, true) => CANCELED.into(),
                (_, true) => format!(
                    "Copying into the game folder failed ({error}). What was copied has been taken out again."
                ),
                (_, false) => format!(
                    "Copying into the game folder failed ({error}). Use Remove to take out what was copied."
                ),
            })
        }
    }
}

fn local_mod_path(root: &Path, path: &str) -> bool {
    let Some(path) = mods::safe_relative(path) else {
        return false;
    };
    if root.ancestors().any(is_link) {
        return false;
    }
    let mut target = root.to_owned();
    for part in path.split('/') {
        let base = part.split('.').next().unwrap_or_default();
        if part.ends_with([' ', '.'])
            || part.chars().any(|c| c.is_control())
            || ["CON", "PRN", "AUX", "NUL"]
                .iter()
                .any(|name| base.eq_ignore_ascii_case(name))
            || base.get(..3).is_some_and(|prefix| {
                prefix.eq_ignore_ascii_case("COM") || prefix.eq_ignore_ascii_case("LPT")
            }) && base.get(3..).is_some_and(|suffix| {
                ["1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³"].contains(&suffix)
            })
        {
            return false;
        }
        target.push(part);
        if is_link(&target) {
            return false;
        }
    }
    true
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|md| md.file_attributes() & 0x0400 != 0)
}

pub enum Offer {
    Install(Plan),
    Remove(Manifest),
    Page(String),
}

pub fn find(root: &Path, game_name: &str, program: &Path) -> Result<Offer, String> {
    let folder = program
        .parent()
        .ok_or("The game’s folder is unavailable.")?;
    let game = GameId::new(Store::Manual, &folder.to_string_lossy());
    if let Some(manifest) = Manifest::load(&mods::manifest_path(root, &game)) {
        if Path::new(&manifest.folder) != folder {
            return Err("The installed mod’s folder has changed.".into());
        }
        return Ok(Offer::Remove(manifest));
    }
    if let Some(found) = mods::find_in(&[folder.to_owned()]) {
        return Err(format!(
            "Found an existing {} mod in this game.",
            found.source.label()
        ));
    }
    refresh_lists(root);
    let catalog = load_lists(root);
    let entry =
        mods::find(&catalog, game_name).ok_or("No RenoDX or Luma mod matched this game.")?;
    if !entry.installable() {
        // The project’s catalog page is the stable link for entries with external instructions.
        return Ok(Offer::Page(entry.source.list_page().into()));
    }
    if let Some(info) = wiki(game_name, game.clone())
        && let Some(name) = info.anticheat_name()
    {
        return Err(format!(
            "PCGamingWiki lists {name} anti-cheat for this game."
        ));
    }
    plan(&game, entry, program).map(Offer::Install)
}

fn wiki(name: &str, id: GameId) -> Option<gameinfo::GameInfo> {
    let get = |path: &str| {
        let response = http::get(
            gameinfo::HOST,
            path,
            &user_agent(),
            gameinfo::MAX_RESPONSE_BYTES,
        )
        .ok()?;
        (response.status == 200).then_some(response.body)
    };
    let body = get(&gameinfo::search_path(name))?;
    let page = gameinfo::search_result(&String::from_utf8_lossy(&body))?;
    let body = get(&gameinfo::wikitext_path(&page))?;
    gameinfo::parse_wikitext(&String::from_utf8_lossy(&body), id, page, 0)
}

pub fn apply(root: &Path, offer: Offer) -> Result<String, String> {
    if let Offer::Page(url) = offer {
        return hdr_win::shell::open_web_page(&url)
            .then(|| "Opened the mod catalog.".into())
            .ok_or_else(|| "Could not open the mod catalog.".into());
    }
    fs::create_dir_all(root).map_err(|error| error.to_string())?;
    let _lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(0)
        .open(root.join("operation.lock"))
        .map_err(|error| format!("Could not start the mod operation. {error}"))?;
    match offer {
        Offer::Page(_) => unreachable!(),
        Offer::Install(plan) => {
            if mods::manifest_path(root, &plan.game).exists() {
                return Err(
                    "A mod record already exists. Check the game again before installing.".into(),
                );
            }
            let result = run_install(&plan, root, &AtomicBool::new(false), &|_, _| {});
            let work = mods::work_folder(root, &plan.game);
            let _ = fs::remove_dir_all(work.join("download"));
            let _ = fs::remove_dir_all(work.join("staged"));
            result.map(|_| format!("Installed {}.", plan.entry.source.label()))
        }
        Offer::Remove(manifest) => {
            let manifest = Manifest::load(&mods::manifest_path(root, &manifest.game))
                .filter(|current| {
                    current.folder == manifest.folder && current.installed == manifest.installed
                })
                .ok_or("The mod record changed. Check the game again before removing.")?;
            if running_in(Path::new(&manifest.folder)) {
                return Err("Close the game first, then remove the mod.".into());
            }
            let folder = Path::new(&manifest.folder);
            if manifest
                .files
                .iter()
                .any(|file| !local_mod_path(folder, &file.path))
                || manifest
                    .dirs
                    .iter()
                    .chain(&manifest.absent)
                    .any(|path| !local_mod_path(folder, path))
            {
                return Err("The mod’s files now point through a link or unsupported path.".into());
            }
            let kept = mods::remove(root, &manifest, &hash::sha256_hex)
                .map_err(|error| error.to_string())?;
            Ok(if kept.is_empty() {
                "Removed the HDR mod and restored its backups.".into()
            } else {
                format!(
                    "Removed the HDR mod. Kept {} files that changed after installation.",
                    kept.len()
                )
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_manifest_restores_backups_and_rejects_windows_escape_paths() {
        let temp = tempfile::tempdir().unwrap();
        let game_folder = temp.path().join("game");
        let staged = temp.path().join("staging");
        let records = temp.path().join("mods");
        fs::create_dir(&game_folder).unwrap();
        fs::create_dir(&staged).unwrap();
        fs::write(game_folder.join("dxgi.dll"), b"original").unwrap();
        fs::write(staged.join("replacement.dll"), b"mod").unwrap();
        let game = GameId::new(Store::Manual, "fixture");
        let mut manifest = Manifest {
            game,
            name: "Fixture".into(),
            source: Source::RenoDx,
            author: String::new(),
            url: String::new(),
            folder: game_folder.to_str().unwrap().into(),
            installed: 1,
            complete: false,
            files: Vec::new(),
            dirs: Vec::new(),
            absent: Vec::new(),
        };
        let files = [("replacement.dll".into(), "dxgi.dll".into())];
        for name in [
            "../outside",
            "mods/NUL.dll",
            "mods/a. ",
            "mods/a.dll:stream",
        ] {
            assert!(!local_mod_path(&game_folder, name));
        }
        assert!(local_mod_path(&game_folder, "dxgi.dll"));
        mods::place(
            &records,
            &mut manifest,
            &staged,
            &files,
            &hash::sha256_hex,
            &|| false,
        )
        .unwrap();
        assert_eq!(fs::read(game_folder.join("dxgi.dll")).unwrap(), b"mod");
        apply(&records, Offer::Remove(manifest)).unwrap();
        assert_eq!(fs::read(game_folder.join("dxgi.dll")).unwrap(), b"original");
    }
}
