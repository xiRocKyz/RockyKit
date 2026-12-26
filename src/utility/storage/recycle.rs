//! Shell recycling of one verified duplicate. Never fall back to file deletion.
use super::{SKIP, ordinary};
use crate::utility::audio;
use std::{
    fs::{self, File},
    os::windows::{fs::MetadataExt, io::AsRawHandle},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::{
    Win32::{Foundation::E_ABORT, System::Com::*, UI::Shell::*},
    core::{HRESULT, HSTRING, PCWSTR, Ref, Result, implement},
};
use windows_sys::Win32::{Storage::FileSystem::*, System::WindowsProgramming::DRIVE_FIXED};

pub(in crate::utility) fn local_file(path: &Path) -> bool {
    let Some(s) = path.to_str() else { return false };
    let [letter, b':', b'\\', rest @ ..] = s.as_bytes() else {
        return false;
    };
    if !letter.is_ascii_alphabetic()
        || rest.is_empty()
        || rest.contains(&b':')
        || rest.contains(&b'/')
        || s[3..].split('\\').any(|part| {
            part.is_empty()
                || part.ends_with(['.', ' '])
                || part.eq_ignore_ascii_case("$Recycle.Bin")
        })
    {
        return false;
    }
    let root = [*letter as u16, 58, 92, 0];
    if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
        return false;
    }
    for entry in path.ancestors() {
        let Ok(meta) = fs::symlink_metadata(entry) else {
            return false;
        };
        let attr = meta.file_attributes();
        if attr & SKIP != 0
            || entry == path
                && (!meta.is_file()
                    || attr
                        & (FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_HIDDEN)
                        != 0)
        {
            return false;
        }
    }
    true
}

fn identity(file: &File) -> Option<(u32, u32, u32)> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || (info.nFileIndexHigh == 0 && info.nFileIndexLow == 0)
        || info.nNumberOfLinks != 1
    {
        return None;
    }
    Some((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

pub(in crate::utility) fn one(path: &Path, selected: &File, stop: &AtomicBool) -> Result<()> {
    let _com = audio::Apartment::open();
    let done = Arc::new(AtomicBool::new(false));
    let sink: IFileOperationProgressSink = RecycleOnly {
        target: path.to_owned(),
        id: identity(selected).ok_or(E_ABORT)?,
        done: done.clone(),
    }
    .into();
    unsafe {
        let operation: IFileOperation =
            CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        operation.SetOperationFlags(
            FOFX_RECYCLEONDELETE
                | FOF_ALLOWUNDO
                | FOF_NO_UI
                | FOFX_EARLYFAILURE
                | FOF_NORECURSION
                | FOF_NO_CONNECTED_ELEMENTS,
        )?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        operation.DeleteItem(&item, &sink)?;
        if stop.load(Ordering::Acquire) {
            return Err(E_ABORT.into());
        }
        operation.PerformOperations()?;
        if operation.GetAnyOperationsAborted()?.as_bool() || !done.load(Ordering::Acquire) {
            return Err(E_ABORT.into());
        }
    }
    Ok(())
}

// Even with FOFX_RECYCLEONDELETE the shell can offer permanent deletion
// where recycling is unavailable. Veto those operations before any change.
#[implement(IFileOperationProgressSink)]
struct RecycleOnly {
    target: PathBuf,
    id: (u32, u32, u32),
    done: Arc<AtomicBool>,
}
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for RecycleOnly_Impl {
    fn PreDeleteItem(&self, flags: u32, item: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(E_ABORT.into());
        }
        let path = audio::string(unsafe { item.ok()?.GetDisplayName(SIGDN_FILESYSPATH)? })
            .ok_or(E_ABORT)?;
        if Path::new(&path) != self.target
            || !local_file(&self.target)
            || ordinary(&self.target, FILE_SHARE_READ | FILE_SHARE_DELETE)
                .as_ref()
                .and_then(identity)
                != Some(self.id)
        {
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        result: HRESULT,
        created: Ref<IShellItem>,
    ) -> Result<()> {
        if result.is_ok() && !created.is_null() {
            self.done.store(true, Ordering::Release)
        }
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_remote_paths_relative_components_and_streams() {
        for name in [
            r"\\server\share\file",
            r"C:\test\..\file",
            r"C:\test:stream",
            r"C:\$Recycle.Bin\x",
            r"C:/Windows/file",
        ] {
            assert!(!local_file(Path::new(name)));
        }
    }
}
