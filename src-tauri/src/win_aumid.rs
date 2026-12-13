//! AppUserModelID registration and Start Menu shortcut creation.
//!
//! Windows 11 requires a Start Menu `.lnk` carrying `System.AppUserModel.ID`
//! for unpackaged/portable executables to show toasts under the app's own name.
//! The shortcut is (re)created when missing or when the executable path moved.

use std::path::{Path, PathBuf};

/// Bundle identifier == AppUserModelID.
pub const APP_ID: &str = "com.dayledge.app";
const SHORTCUT_NAME: &str = "DayLedge.lnk";
const TARGET_MARKER: &str = "shortcut-target.txt";

/// Registers the process AUMID and ensures the Start Menu shortcut exists.
pub fn init() {
    if let Err(error) = set_process_aumid() {
        eprintln!("[aumid] could not set process AppUserModelID: {error}");
    }
    match ensure_start_menu_shortcut() {
        Ok(true) => eprintln!("[aumid] Start Menu shortcut prepared for toast identity"),
        Ok(false) => {}
        Err(error) => eprintln!("[aumid] shortcut setup skipped: {error}"),
    }
}

/// Location of `%APPDATA%\Microsoft\Windows\Start Menu\Programs\DayLedge.lnk`.
pub fn shortcut_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|dirs| {
        dirs.data_dir()
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(SHORTCUT_NAME)
    })
}

fn target_marker_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|dirs| dirs.data_dir().join("DayLedge").join(TARGET_MARKER))
}

/// Ensures the shortcut exists and points at the current executable.
///
/// Returns `true` when the shortcut was written by this call.
pub fn ensure_start_menu_shortcut() -> Result<bool, String> {
    let shortcut = shortcut_path().ok_or_else(|| "APPDATA is unavailable".to_string())?;
    let exe = std::env::current_exe()
        .map_err(|error| format!("could not resolve current executable: {error}"))?;

    let existed = shortcut.exists();
    let marker = target_marker_path();
    let marker_matches = marker
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|value| {
            let mut lines = value.lines();
            lines.next() == Some(APP_ID) && lines.next().map(Path::new) == Some(exe.as_path())
        });
    if existed && marker_matches {
        return Ok(false);
    }

    if let Some(parent) = shortcut.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("could not create Start Menu folder: {error}"))?;
    }
    create_shortcut(&exe, &shortcut)?;

    if let Some(marker) = marker {
        if let Some(parent) = marker.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let content = format!("{APP_ID}\n{}", exe.display());
        if let Err(error) = std::fs::write(&marker, content) {
            eprintln!("[aumid] could not record shortcut target: {error}");
        }
    }

    Ok(!existed)
}

#[cfg(windows)]
fn set_process_aumid() -> Result<(), String> {
    use windows::core::PCWSTR;
    let app_id: Vec<u16> = APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(PCWSTR(app_id.as_ptr()))
    }
    .map_err(|error| format!("{error}"))
}

#[cfg(not(windows))]
fn set_process_aumid() -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn create_shortcut(exe: &Path, shortcut: &Path) -> Result<(), String> {
    let exe = exe.to_path_buf();
    let shortcut = shortcut.to_path_buf();
    // COM lives on a dedicated thread so we never fight the UI thread's apartment.
    std::thread::spawn(move || create_shortcut_inner(&exe, &shortcut))
        .join()
        .map_err(|_| "shortcut worker thread panicked".to_string())?
}

#[cfg(not(windows))]
fn create_shortcut(_exe: &Path, _shortcut: &Path) -> Result<(), String> {
    Err("shortcuts are only supported on Windows".to_string())
}

#[cfg(windows)]
fn create_shortcut_inner(exe: &Path, shortcut: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{Interface, GUID, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{PROPERTYKEY, RPC_E_CHANGED_MODE};
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0_0};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemAlloc, CoUninitialize, IPersistFile,
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::IShellLinkW;
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

    const CLSID_SHELL_LINK: GUID = GUID {
        data1: 0x0002_1401,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    // {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}, PID 5
    const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID {
            data1: 0x9F4C_2855,
            data2: 0x9F79,
            data3: 0x4B39,
            data4: [0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3],
        },
        pid: 5,
    };

    fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }

    let exe_wide = wide(exe.as_os_str());
    let shortcut_wide = wide(shortcut.as_os_str());
    let workdir_wide = exe
        .parent()
        .map(|dir| wide(dir.as_os_str()))
        .unwrap_or_else(|| wide(std::ffi::OsStr::new(".")));
    let description: Vec<u16> = "DayLedge — daily tasks"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let should_uninitialize = hr.is_ok();
    if hr.is_err() && hr != RPC_E_CHANGED_MODE {
        return Err(format!("CoInitializeEx failed: {hr}"));
    }

    let result = (|| -> Result<(), String> {
        let link: IShellLinkW = unsafe {
            CoCreateInstance(
                &CLSID_SHELL_LINK,
                None::<&windows::core::IUnknown>,
                CLSCTX_INPROC_SERVER,
            )
        }
        .map_err(|error| format!("CoCreateInstance(ShellLink) failed: {error}"))?;

        unsafe {
            link.SetPath(PCWSTR(exe_wide.as_ptr()))
                .map_err(|error| format!("IShellLink::SetPath failed: {error}"))?;
            link.SetWorkingDirectory(PCWSTR(workdir_wide.as_ptr()))
                .map_err(|error| format!("IShellLink::SetWorkingDirectory failed: {error}"))?;
            link.SetDescription(PCWSTR(description.as_ptr()))
                .map_err(|error| format!("IShellLink::SetDescription failed: {error}"))?;
            link.SetIconLocation(PCWSTR(exe_wide.as_ptr()), 0)
                .map_err(|error| format!("IShellLink::SetIconLocation failed: {error}"))?;
        }

        // The ShellLink object also implements IPropertyStore, which is how the AUMID is attached.
        // The string must live on the COM heap: the shell releases the property value when the
        // shortcut is serialized, and freeing a Rust-owned buffer there corrupts the heap.
        let store: IPropertyStore = link
            .cast()
            .map_err(|error| format!("ShellLink -> IPropertyStore failed: {error}"))?;
        let aumid: Vec<u16> = APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
        let aumid_ptr =
            unsafe { CoTaskMemAlloc(aumid.len() * std::mem::size_of::<u16>()) } as *mut u16;
        if aumid_ptr.is_null() {
            return Err("CoTaskMemAlloc failed for the AUMID".into());
        }
        unsafe {
            std::ptr::copy_nonoverlapping(aumid.as_ptr(), aumid_ptr, aumid.len());
        }

        let mut value = PROPVARIANT::default();
        unsafe {
            let inner: &mut PROPVARIANT_0_0 = &mut value.Anonymous.Anonymous;
            inner.vt = VT_LPWSTR;
            inner.Anonymous.pwszVal = PWSTR(aumid_ptr);
            store
                .SetValue(&PKEY_APP_USER_MODEL_ID, &value)
                .map_err(|error| format!("IPropertyStore::SetValue(AUMID) failed: {error}"))?;
        }

        let persist: IPersistFile = link
            .cast()
            .map_err(|error| format!("ShellLink -> IPersistFile failed: {error}"))?;
        unsafe { persist.Save(PCWSTR(shortcut_wide.as_ptr()), true) }
            .map_err(|error| format!("IPersistFile::Save failed: {error}"))
    })();

    if should_uninitialize {
        unsafe { CoUninitialize() };
    }
    result
}
