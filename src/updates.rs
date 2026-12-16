//! Optional GitHub Releases update check (reads the latest public release).

use serde::Deserialize;

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/CheIIau/DayLedge/releases/latest";
const LATEST_RELEASE_PAGE: &str = "https://github.com/CheIIau/DayLedge/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    UpToDate,
    Available { version: String, url: String },
}

#[derive(Debug, Deserialize)]
struct LatestRelease {
    tag_name: String,
    html_url: String,
}

/// Fetches the latest release and compares its tag with `current_version`.
///
/// Uses the GitHub API first; when the unauthenticated API is rate-limited it
/// falls back to the public `/releases/latest` redirect, which has no quota.
pub fn check_for_update(current_version: &str) -> Result<UpdateStatus, String> {
    match http_get(LATEST_RELEASE_URL).and_then(|body| parse_latest_release(&body, current_version))
    {
        Ok(status) => Ok(status),
        Err(api_error) => {
            let final_url = http_get_final_url(LATEST_RELEASE_PAGE)?;
            parse_release_redirect(&final_url, current_version)
                .map_err(|redirect_error| format!("{api_error}; {redirect_error}"))
        }
    }
}

/// Parses the resolved `/releases/tag/<tag>` URL from the latest-release redirect.
pub fn parse_release_redirect(url: &str, current_version: &str) -> Result<UpdateStatus, String> {
    let tag = url
        .split("/releases/tag/")
        .nth(1)
        .and_then(|rest| rest.split(['?', '#', '/']).next())
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| format!("unexpected release redirect '{url}'"))?
        .to_string();
    let latest = parse_version(&tag).ok_or_else(|| format!("invalid release version '{tag}'"))?;
    let current = parse_version(current_version)
        .ok_or_else(|| format!("invalid current version '{current_version}'"))?;
    if tag.trim_start_matches(['v', 'V']).contains('-') {
        return Ok(UpdateStatus::UpToDate);
    }
    if latest > current {
        Ok(UpdateStatus::Available {
            version: tag.clone(),
            url: format!("https://github.com/CheIIau/DayLedge/releases/tag/{tag}"),
        })
    } else {
        Ok(UpdateStatus::UpToDate)
    }
}

/// Parses the GitHub release JSON body and compares versions.
pub fn parse_latest_release(body: &str, current_version: &str) -> Result<UpdateStatus, String> {
    let release: LatestRelease = serde_json::from_str(body)
        .map_err(|error| format!("could not parse update response: {error}"))?;
    let latest = parse_version(&release.tag_name)
        .ok_or_else(|| format!("invalid release version '{}'", release.tag_name))?;
    let current = parse_version(current_version)
        .ok_or_else(|| format!("invalid current version '{current_version}'"))?;
    if release
        .tag_name
        .trim_start_matches(['v', 'V'])
        .contains('-')
    {
        return Ok(UpdateStatus::UpToDate);
    }
    if latest > current {
        if !release
            .html_url
            .starts_with("https://github.com/CheIIau/DayLedge/")
        {
            return Err("unexpected release URL".to_string());
        }
        Ok(UpdateStatus::Available {
            version: release.tag_name,
            url: release.html_url,
        })
    } else {
        Ok(UpdateStatus::UpToDate)
    }
}

/// Parses `vX.Y.Z` / `X.Y` style versions into a comparable tuple.
pub fn parse_version(value: &str) -> Option<(u32, u32, u32)> {
    let trimmed = value.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Opens an external URL in the default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://github.com/CheIIau/DayLedge/") {
        return Err("unsupported update URL".to_string());
    }
    open_url_impl(url)
}

#[cfg(windows)]
fn open_url_impl(url: &str) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    let operation: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            Some(HWND(std::ptr::null_mut())),
            PCWSTR(operation.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(format!(
            "could not open URL (ShellExecuteW returned {})",
            result.0 as usize
        ))
    }
}

#[cfg(not(windows))]
fn open_url_impl(_url: &str) -> Result<(), String> {
    Err("opening URLs is only supported on Windows".to_string())
}

#[cfg(windows)]
fn http_get(url: &str) -> Result<String, String> {
    use std::ffi::c_void;
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts,
    };
    use windows::core::PCWSTR;

    if !url.starts_with("https://api.github.com/") {
        return Err("unsupported update URL".to_string());
    }
    let path = &url["https://api.github.com".len()..];

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let agent = wide("DayLedge");
    let session = unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if session.is_null() {
        return Err("could not initialize WinHTTP".to_string());
    }
    let session = Handle(session);
    unsafe {
        let _ = WinHttpSetTimeouts(session.0, 5_000, 5_000, 10_000, 15_000);
    }

    let host = wide("api.github.com");
    let connect = unsafe { WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0) };
    if connect.is_null() {
        return Err("could not connect to GitHub".to_string());
    }
    let connect = Handle(connect);
    let verb = wide("GET");
    let path = wide(path);
    let request = unsafe {
        WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request.is_null() {
        return Err("could not create update request".to_string());
    }
    let request = Handle(request);
    let headers: Vec<u16> = "Accept: application/vnd.github+json\r\n"
        .encode_utf16()
        .collect();
    unsafe {
        WinHttpSendRequest(request.0, Some(&headers), None, 0, 0, 0)
            .map_err(|error| format!("update request failed: {error}"))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|error| format!("update response failed: {error}"))?;
    }
    let mut status: u32 = 0;
    let mut length = std::mem::size_of::<u32>() as u32;
    let mut index: u32 = 0;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut length,
            &mut index,
        )
        .map_err(|error| format!("update status failed: {error}"))?;
    }
    if status != 200 {
        return Err(format!("update check failed with HTTP {status}"));
    }
    let mut body = Vec::new();
    loop {
        let mut buffer = [0u8; 4096];
        let mut read: u32 = 0;
        unsafe {
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr() as *mut c_void,
                buffer.len() as u32,
                &mut read,
            )
            .map_err(|error| format!("update read failed: {error}"))?;
        }
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read as usize]);
        if body.len() > 1_000_000 {
            return Err("update response is too large".to_string());
        }
    }
    String::from_utf8(body).map_err(|error| format!("update response is not UTF-8: {error}"))
}

#[cfg(not(windows))]
fn http_get(_url: &str) -> Result<String, String> {
    Err("update checks are only supported on Windows".to_string())
}

#[cfg(windows)]
fn http_get_final_url(url: &str) -> Result<String, String> {
    use std::ffi::c_void;
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_URL,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpQueryOption,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    };
    use windows::core::PCWSTR;

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "unsupported update URL".to_string())?;
    let (host, path) = rest
        .split_once('/')
        .ok_or_else(|| "unsupported update URL".to_string())?;
    let agent = wide("DayLedge");
    let session = unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if session.is_null() {
        return Err("could not initialize WinHTTP".to_string());
    }
    let session = Handle(session);
    unsafe {
        let _ = WinHttpSetTimeouts(session.0, 5_000, 5_000, 10_000, 15_000);
    }
    let host = wide(host);
    let connect = unsafe { WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0) };
    if connect.is_null() {
        return Err("could not connect to GitHub".to_string());
    }
    let connect = Handle(connect);
    let verb = wide("GET");
    let path = wide(&format!("/{path}"));
    let request = unsafe {
        WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request.is_null() {
        return Err("could not create update request".to_string());
    }
    let request = Handle(request);
    unsafe {
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|error| format!("update request failed: {error}"))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|error| format!("update response failed: {error}"))?;
    }
    let mut status: u32 = 0;
    let mut length = std::mem::size_of::<u32>() as u32;
    let mut index: u32 = 0;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut length,
            &mut index,
        )
        .map_err(|error| format!("update status failed: {error}"))?;
    }
    if status != 200 {
        return Err(format!("update page request failed with HTTP {status}"));
    }
    let mut buffer = [0u16; 1024];
    let mut length = (buffer.len() * std::mem::size_of::<u16>()) as u32;
    unsafe {
        WinHttpQueryOption(
            request.0,
            WINHTTP_OPTION_URL,
            Some(buffer.as_mut_ptr() as *mut c_void),
            &mut length,
        )
        .map_err(|error| format!("could not resolve release URL: {error}"))?;
    }
    let chars = (length as usize / std::mem::size_of::<u16>()).min(buffer.len());
    let end = buffer[..chars]
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(chars);
    Ok(String::from_utf16_lossy(&buffer[..end]))
}

#[cfg(not(windows))]
fn http_get_final_url(_url: &str) -> Result<String, String> {
    Err("update checks are only supported on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions_with_prefixes_and_suffixes() {
        assert_eq!(parse_version("0.3.0"), Some((0, 3, 0)));
        assert_eq!(parse_version("v0.10.2"), Some((0, 10, 2)));
        assert_eq!(parse_version(" V1.2 "), Some((1, 2, 0)));
        assert_eq!(parse_version("1.2.3-beta.1"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(parse_version("nightly"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn parses_latest_release_and_detects_newer_versions() {
        let newer = r#"{"tag_name":"v0.4.0","html_url":"https://github.com/CheIIau/DayLedge/releases/tag/v0.4.0"}"#;
        assert_eq!(
            parse_latest_release(newer, "0.3.0"),
            Ok(UpdateStatus::Available {
                version: "v0.4.0".to_string(),
                url: "https://github.com/CheIIau/DayLedge/releases/tag/v0.4.0".to_string(),
            })
        );
        let same = r#"{"tag_name":"v0.3.0","html_url":"https://example.invalid"}"#;
        assert_eq!(
            parse_latest_release(same, "0.3.0"),
            Ok(UpdateStatus::UpToDate)
        );
        let older = r#"{"tag_name":"v0.2.0","html_url":"https://example.invalid"}"#;
        assert_eq!(
            parse_latest_release(older, "0.3.0"),
            Ok(UpdateStatus::UpToDate)
        );
        assert!(parse_latest_release("not json", "0.3.0").is_err());
        assert!(parse_latest_release(r#"{"tag_name":"nightly","html_url":"x"}"#, "0.3.0").is_err());
        let prerelease = r#"{"tag_name":"v0.4.0-beta.1","html_url":"https://github.com/CheIIau/DayLedge/releases/tag/v0.4.0-beta.1"}"#;
        assert_eq!(
            parse_latest_release(prerelease, "0.3.0"),
            Ok(UpdateStatus::UpToDate)
        );
        let bad_url = r#"{"tag_name":"v0.4.0","html_url":"file:///evil.exe"}"#;
        assert!(parse_latest_release(bad_url, "0.3.0").is_err());
        assert!(open_url("https://example.com/release").is_err());
        assert!(open_url("file:///evil.exe").is_err());
    }

    #[test]
    fn rejects_non_github_update_urls() {
        assert!(http_get("https://example.com/latest").is_err());
    }

    #[test]
    fn parses_release_redirect_urls() {
        assert_eq!(
            parse_release_redirect(
                "https://github.com/CheIIau/DayLedge/releases/tag/v0.4.0",
                "0.3.0"
            ),
            Ok(UpdateStatus::Available {
                version: "v0.4.0".to_string(),
                url: "https://github.com/CheIIau/DayLedge/releases/tag/v0.4.0".to_string(),
            })
        );
        assert_eq!(
            parse_release_redirect(
                "https://github.com/CheIIau/DayLedge/releases/tag/v0.3.0?foo=1",
                "0.3.0"
            ),
            Ok(UpdateStatus::UpToDate)
        );
        assert!(
            parse_release_redirect("https://github.com/CheIIau/DayLedge/releases", "0.3.0")
                .is_err()
        );
    }
}
