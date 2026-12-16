//! Per-user Windows autostart entry (HKCU Run with `--autostart`).

pub const AUTOSTART_NAME: &str = "DayLedge";
pub const AUTOSTART_ARG: &str = "--autostart";

pub fn command_line(exe: &str) -> Result<String, String> {
    if exe.is_empty() || exe.contains(['"', '\0']) {
        return Err("invalid executable path".to_string());
    }
    Ok(format!("\"{exe}\" {AUTOSTART_ARG}"))
}

pub fn sync(enabled: bool) -> Result<(), String> {
    if enabled { enable() } else { disable() }
}

#[cfg(windows)]
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn reg_error(action: &str, status: windows::Win32::Foundation::WIN32_ERROR) -> String {
    format!(
        "could not {action} autostart: {}",
        std::io::Error::from_raw_os_error(status.0 as i32)
    )
}

#[cfg(windows)]
fn enable() -> Result<(), String> {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
        RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows::core::PCWSTR;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED_KEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const APPROVED_ENABLED: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

    let exe =
        std::env::current_exe().map_err(|error| format!("could not enable autostart: {error}"))?;
    let exe_text = exe.to_string_lossy().into_owned();
    let command =
        command_line(&exe_text).map_err(|error| format!("could not enable autostart: {error}"))?;

    let subkey = wide(RUN_KEY);
    let value_name = wide(AUTOSTART_NAME);
    let mut key = windows::Win32::System::Registry::HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(reg_error("enable", status));
    }

    let data = wide(&command);
    let bytes: Vec<u8> = data.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    let status =
        unsafe { RegSetValueExW(key, PCWSTR(value_name.as_ptr()), None, REG_SZ, Some(&bytes)) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if status != ERROR_SUCCESS {
        return Err(reg_error("enable", status));
    }

    // Mark a brand-new entry as enabled in Task Manager's StartupApproved
    // list, but never override an existing user choice (disabled entries are
    // intentionally preserved across startup sync).
    let approved_subkey = wide(APPROVED_KEY);
    let mut approved_key = windows::Win32::System::Registry::HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(approved_subkey.as_ptr()),
            None,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut approved_key,
        )
    };
    if status == ERROR_SUCCESS {
        let mut kind = windows::Win32::System::Registry::REG_VALUE_TYPE(0);
        let mut size = 0u32;
        let query = unsafe {
            RegQueryValueExW(
                approved_key,
                PCWSTR(value_name.as_ptr()),
                None,
                Some(&mut kind),
                None,
                Some(&mut size),
            )
        };
        if query == ERROR_FILE_NOT_FOUND {
            let _ = unsafe {
                RegSetValueExW(
                    approved_key,
                    PCWSTR(value_name.as_ptr()),
                    None,
                    windows::Win32::System::Registry::REG_BINARY,
                    Some(&APPROVED_ENABLED),
                )
            };
        }
        unsafe {
            let _ = RegCloseKey(approved_key);
        }
    }
    Ok(())
}

#[cfg(windows)]
fn disable() -> Result<(), String> {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    };
    use windows::core::PCWSTR;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    let subkey = wide(RUN_KEY);
    let value_name = wide(AUTOSTART_NAME);
    let mut key = windows::Win32::System::Registry::HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            None,
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if status != ERROR_SUCCESS {
        return Err(reg_error("disable", status));
    }
    let status = unsafe { RegDeleteValueW(key, PCWSTR(value_name.as_ptr())) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(reg_error("disable", status))
    }
}

#[cfg(not(windows))]
fn enable() -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
fn disable() -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_executable_and_appends_arg() {
        assert_eq!(
            command_line(r"C:\Program Files\DayLedge\DayLedge.exe").unwrap(),
            r#""C:\Program Files\DayLedge\DayLedge.exe" --autostart"#
        );
    }

    #[test]
    fn rejects_unrepresentable_paths() {
        assert!(command_line("").is_err());
        assert!(command_line("bad\"path.exe").is_err());
        assert!(command_line("bad\0path.exe").is_err());
    }
}
