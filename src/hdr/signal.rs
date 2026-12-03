use super::signal_suffix;
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr::{null, null_mut},
    thread::{self, JoinHandle},
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, HWND,
        INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    },
    Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile,
    },
    System::{
        IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
            PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
        },
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{
            CreateEventW, GetCurrentProcessId, INFINITE, ResetEvent, SetEvent,
            WaitForMultipleObjects, WaitForSingleObject,
        },
    },
    UI::WindowsAndMessaging::PostMessageW,
};

pub struct Listener {
    stop: OwnedHandle,
    worker: Option<JoinHandle<()>>,
}

impl Listener {
    pub fn start(pref_path: &Path, receiver: HWND, message: u32) -> io::Result<Self> {
        let name: Vec<u16> = format!(
            "\\\\.\\pipe\\RockyKit.HdrSignal.v1.{}",
            signal_suffix(pref_path)
        )
        .encode_utf16()
        .chain([0])
        .collect();
        let pipe = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                1,
                1,
                250,
                null(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let pipe = unsafe { OwnedHandle::from_raw_handle(pipe) };
        let stop = event()?;
        let operation = event()?;
        let stop_copy = stop.try_clone()?;
        let mut session = 0;
        if unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let receiver = receiver as usize;
        let worker = thread::Builder::new()
            .name("hdr-signal".into())
            .stack_size(64 * 1024)
            .spawn(move || {
                receive(
                    pipe.as_raw_handle(),
                    stop_copy.as_raw_handle(),
                    operation.as_raw_handle(),
                    receiver as HWND,
                    message,
                    session,
                );
            })?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        unsafe { SetEvent(self.stop.as_raw_handle()) };
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn event() -> io::Result<OwnedHandle> {
    let handle = unsafe { CreateEventW(null(), 1, 0, null()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn receive(
    pipe: HANDLE,
    stop: HANDLE,
    io_event: HANDLE,
    receiver: HWND,
    message: u32,
    session: u32,
) {
    while unsafe { WaitForSingleObject(stop, 0) } != WAIT_OBJECT_0 {
        unsafe { ResetEvent(io_event) };
        let mut operation = OVERLAPPED {
            hEvent: io_event,
            ..Default::default()
        };
        if unsafe { ConnectNamedPipe(pipe, &mut operation) } == 0 {
            match unsafe { GetLastError() } {
                ERROR_PIPE_CONNECTED => {}
                ERROR_NO_DATA => {
                    unsafe { DisconnectNamedPipe(pipe) };
                    continue;
                }
                ERROR_IO_PENDING => {
                    if complete(pipe, stop, &operation, INFINITE).is_none() {
                        break;
                    }
                }
                _ => break,
            }
        }
        let mut pid = 0;
        let mut sender_session = 0;
        if unsafe { GetNamedPipeClientProcessId(pipe, &mut pid) } != 0
            && unsafe { ProcessIdToSessionId(pid, &mut sender_session) } != 0
            && sender_session == session
        {
            unsafe { ResetEvent(io_event) };
            let mut byte = 0;
            let mut read = OVERLAPPED {
                hEvent: io_event,
                ..Default::default()
            };
            let immediate = unsafe { ReadFile(pipe, &mut byte, 1, null_mut(), &mut read) } != 0;
            if (immediate || unsafe { GetLastError() } == ERROR_IO_PENDING)
                && complete(pipe, stop, &read, 250) == Some(1)
                && matches!(byte, b'1' | b'2')
            {
                unsafe { PostMessageW(receiver, message, pid as usize, (byte - b'0') as isize) };
            }
        }
        unsafe { DisconnectNamedPipe(pipe) };
    }
}

// Keep the overlapped packet and its caller's buffer alive until cancellation completes.
fn complete(pipe: HANDLE, stop: HANDLE, operation: &OVERLAPPED, timeout: u32) -> Option<u32> {
    let waits = [stop, operation.hEvent];
    let wake = unsafe { WaitForMultipleObjects(2, waits.as_ptr(), 0, timeout) };
    let mut bytes = 0;
    if wake != WAIT_OBJECT_0 + 1 {
        unsafe {
            CancelIoEx(pipe, operation);
            GetOverlappedResult(pipe, operation, &mut bytes, 1);
        }
        return None;
    }
    (unsafe { GetOverlappedResult(pipe, operation, &mut bytes, 0) } != 0).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::OpenOptions,
        io::Write,
        time::{Duration, Instant},
    };
    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_MESSAGE, MSG, PM_REMOVE, PeekMessageW, WM_APP,
        },
        core::w,
    };

    #[test]
    fn a_local_player_signal_delivers_its_process_id_and_format() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hdr-v1.json");
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            )
        };
        assert!(!hwnd.is_null());
        let message = WM_APP + 51;
        let listener = Listener::start(&path, hwnd, message).unwrap();
        let name = format!(
            "\\\\.\\pipe\\RockyKit.HdrSignal.v1.{}",
            signal_suffix(&path)
        );
        // Keep the client alive until the receiver reads its process identity.
        let mut client = OpenOptions::new()
            .read(true)
            .write(true)
            .open(name)
            .unwrap();
        client.write_all(b"1").unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut notice = MSG::default();
        let mut received = false;
        while Instant::now() < deadline {
            if unsafe { PeekMessageW(&mut notice, hwnd, message, message, PM_REMOVE) } != 0 {
                received = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        drop(listener);
        drop(client);
        unsafe { DestroyWindow(hwnd) };
        assert!(received);
        assert_eq!(notice.wParam, std::process::id() as usize);
        assert_eq!(notice.lParam, 1);
    }
}
