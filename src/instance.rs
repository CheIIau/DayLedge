//! Single-instance guard and wake-up signal.
//!
//! The primary instance owns a named mutex and an auto-reset event. A second
//! launch opens the event, signals it and exits; the primary waits on the event
//! from its platform thread and brings its window to the foreground.

pub struct SingleInstance {
    event: isize,
    #[cfg(windows)]
    mutex: isize,
    /// Exclusive handle on `dayledge.lock` in the data directory. Prevents two
    /// Windows sessions of the same user from writing the same `data.json`.
    #[cfg(windows)]
    _lock_file: Option<std::fs::File>,
}

impl SingleInstance {
    pub fn event_handle(&self) -> isize {
        self.event
    }
}

#[cfg(windows)]
impl Drop for SingleInstance {
    fn drop(&mut self) {
        use windows::Win32::Foundation::{CloseHandle, HANDLE};

        unsafe {
            if self.event != 0 {
                let _ = CloseHandle(HANDLE(self.event as *mut core::ffi::c_void));
            }
            if self.mutex != 0 {
                let _ = CloseHandle(HANDLE(self.mutex as *mut core::ffi::c_void));
            }
        }
    }
}

#[cfg(windows)]
fn acquire_data_lock() -> Result<Option<std::fs::File>, std::io::Error> {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = crate::storage::StoragePaths::discover().data_dir;
    std::fs::create_dir_all(&dir)?;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("dayledge.lock"))?;
    Ok(Some(file))
}

#[cfg(windows)]
fn signal_primary_and_close(event: isize) {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Threading::SetEvent;
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

    if event == 0 {
        return;
    }
    unsafe {
        // Allow the primary instance to bring its window to the foreground.
        let _ = AllowSetForegroundWindow(u32::MAX);
        let _ = SetEvent(HANDLE(event as *mut core::ffi::c_void));
        let _ = CloseHandle(HANDLE(event as *mut core::ffi::c_void));
    }
}

#[cfg(windows)]
pub fn acquire_single_instance() -> Option<SingleInstance> {
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, SetLastError, WIN32_ERROR,
    };
    use windows::Win32::System::Threading::{CreateEventW, CreateMutexW};
    use windows::core::PCWSTR;

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let mutex_name = wide(r"Local\DayLedge-Instance");
    let event_name = wide(r"Local\DayLedge-Show");

    // Create/open the wake-up event before the mutex so a second launch always
    // has a signal handle ready as soon as the mutex signals an owner exists.
    let event = match unsafe { CreateEventW(None, false, false, PCWSTR(event_name.as_ptr())) } {
        Ok(handle) => handle.0 as isize,
        Err(error) => {
            eprintln!("[instance] could not create wake-up event: {error}");
            0
        }
    };

    // Exclusive lock in the shared data directory covers different Windows
    // sessions of the same user, where the session-local mutex cannot help.
    let lock_file = match acquire_data_lock() {
        Ok(lock) => lock,
        Err(error) if error.raw_os_error() == Some(32) => {
            signal_primary_and_close(event);
            return None;
        }
        Err(error) => {
            eprintln!("[instance] could not lock data folder: {error}");
            None
        }
    };

    // The Win32 contract does not guarantee that a successful CreateMutexW
    // resets the thread's last-error value; clear it before checking.
    unsafe { SetLastError(WIN32_ERROR(0)) };
    let mutex = match unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) } {
        Ok(handle) => handle,
        Err(error) => {
            // Fail closed: running without the single-instance guard risks
            // concurrent writes to data.json.
            eprintln!("[instance] could not create single-instance mutex: {error}");
            if event != 0 {
                unsafe {
                    let _ = CloseHandle(windows::Win32::Foundation::HANDLE(
                        event as *mut core::ffi::c_void,
                    ));
                }
            }
            return None;
        }
    };
    let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_running {
        unsafe {
            let _ = CloseHandle(mutex);
        }
        signal_primary_and_close(event);
        return None;
    }

    Some(SingleInstance {
        event,
        mutex: mutex.0 as isize,
        _lock_file: lock_file,
    })
}

#[cfg(not(windows))]
pub fn acquire_single_instance() -> Option<SingleInstance> {
    Some(SingleInstance { event: 0 })
}

/// Waits up to `timeout_ms` for the wake-up event; returns true when signaled.
#[cfg(windows)]
pub fn wait_event(event: isize, timeout_ms: u32) -> bool {
    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::WaitForSingleObject;

    if event == 0 {
        std::thread::sleep(std::time::Duration::from_millis(timeout_ms as u64));
        return false;
    }
    let result =
        unsafe { WaitForSingleObject(HANDLE(event as *mut core::ffi::c_void), timeout_ms) };
    result == WAIT_OBJECT_0
}

#[cfg(not(windows))]
pub fn wait_event(_event: isize, timeout_ms: u32) -> bool {
    std::thread::sleep(std::time::Duration::from_millis(timeout_ms as u64));
    false
}
