//! Small Windows-only helpers for the parts GPUI exposes only at the HWND level.

#[cfg(windows)]
fn hwnd(window: &gpui::Window) -> Option<windows::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;

    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return None;
    };
    Some(HWND(handle.hwnd.get() as *mut core::ffi::c_void))
}

#[cfg(windows)]
pub fn set_dark_mode(window: &gpui::Window, dark: bool) {
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};

    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let value: i32 = i32::from(dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &value as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

#[cfg(windows)]
pub fn window_hwnd(window: &gpui::Window) -> Option<isize> {
    hwnd(window).map(|hwnd| hwnd.0 as isize)
}

const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
const WS_EX_APPWINDOW: isize = 0x0004_0000;

fn tool_window_ex_style(style: isize) -> isize {
    (style | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW
}

/// Removes the window button from the Windows taskbar while keeping the
/// window visible and reachable through the tray icon and global hotkey.
#[cfg(windows)]
pub fn hide_from_taskbar_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    };

    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, tool_window_ex_style(style));
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(not(windows))]
pub fn hide_from_taskbar_hwnd(_hwnd: isize) {}

fn app_window_ex_style(style: isize) -> isize {
    (style & !WS_EX_TOOLWINDOW) | WS_EX_APPWINDOW
}

/// Shows the window's button in the taskbar and Alt+Tab again.
#[cfg(windows)]
pub fn show_in_taskbar_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    };

    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, app_window_ex_style(style));
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(not(windows))]
pub fn show_in_taskbar_hwnd(_hwnd: isize) {}

/// Requests the standard Windows 11 rounded corners and refreshes the frame
/// so DWM also applies the normal window shadow from the very first frame.
#[cfg(windows)]
pub fn ensure_round_corners_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::{
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    };

    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let round: i32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(not(windows))]
pub fn ensure_round_corners_hwnd(_hwnd: isize) {}

/// DPI scale factor of the monitor nearest to a physical desktop point.
#[cfg(windows)]
fn scale_at_point(x: i32, y: i32) -> f64 {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let mut dpi_x = 0u32;
    let mut dpi_y = 0u32;
    if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_ok()
        && dpi_x >= 48
    {
        dpi_x as f64 / 96.0
    } else {
        1.0
    }
}

#[cfg(windows)]
pub fn is_window_zoomed(window: &gpui::Window) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::IsZoomed;

    hwnd(window).is_some_and(|hwnd| unsafe { IsZoomed(hwnd).as_bool() })
}

#[cfg(not(windows))]
pub fn is_window_zoomed(_window: &gpui::Window) -> bool {
    false
}

/// Restores a maximized window to its normal size without changing visibility.
#[cfg(windows)]
pub fn restore_if_maximized_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{IsZoomed, SW_RESTORE, ShowWindow};

    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }
}

#[cfg(not(windows))]
pub fn restore_if_maximized_hwnd(_hwnd: isize) {}

const WM_ENTERSIZEMOVE_MSG: u32 = 0x0231;
const WM_EXITSIZEMOVE_MSG: u32 = 0x0232;
const WM_GETMINMAXINFO_MSG: u32 = 0x0024;
const WM_NCHITTEST_MSG: u32 = 0x0084;
const WM_NCLBUTTONDBLCLK_MSG: u32 = 0x00A3;
const WM_SYSCOMMAND_MSG: u32 = 0x0112;
const SC_MAXIMIZE_CMD: usize = 0xF030;
const SC_COMMAND_MASK: usize = 0xFFF0;
const CAPTION_GUARD_SUBCLASS_ID: usize = 0x444C_4347;

#[cfg(windows)]
static COMPACT_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(windows)]
static COMPACT_WIDTH_PX: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(crate::domain::models::PillSize::Small.width());

#[cfg(windows)]
pub fn set_compact_mode(compact: bool) {
    COMPACT_MODE.store(compact, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(not(windows))]
pub fn set_compact_mode(_compact: bool) {}

#[cfg(windows)]
pub fn set_compact_width(width: u32) {
    COMPACT_WIDTH_PX.store(
        width.max(crate::domain::models::PillSize::Small.width()),
        std::sync::atomic::Ordering::Relaxed,
    );
}

#[cfg(not(windows))]
pub fn set_compact_width(_width: u32) {}

/// Maps the size/move loop boundary messages to whether the native caption
/// buttons should be hidden (`Some(true)`) or restored (`Some(false)`).
fn caption_guard_action(msg: u32) -> Option<bool> {
    match msg {
        WM_ENTERSIZEMOVE_MSG => Some(true),
        WM_EXITSIZEMOVE_MSG => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
unsafe extern "system" fn caption_resize_subclass_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _id: usize,
    _data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::{LRESULT, RECT};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClientRect, GetWindowLongPtrW, GetWindowRect, MINMAXINFO, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
        WS_SYSMENU,
    };

    let compact = COMPACT_MODE.load(Ordering::Relaxed);

    if compact && msg == WM_NCLBUTTONDBLCLK_MSG {
        return LRESULT(0);
    }
    if compact && msg == WM_SYSCOMMAND_MSG && (wparam.0 & SC_COMMAND_MASK) == SC_MAXIMIZE_CMD {
        return LRESULT(0);
    }

    if msg == WM_GETMINMAXINFO_MSG {
        let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
        let scale = unsafe { GetDpiForWindow(hwnd) } as f64 / 96.0;
        let mut outer = RECT::default();
        let mut client = RECT::default();
        let (border_w, border_h) = if unsafe { GetWindowRect(hwnd, &mut outer) }.is_ok()
            && unsafe { GetClientRect(hwnd, &mut client) }.is_ok()
        {
            (
                (outer.right - outer.left) - (client.right - client.left),
                (outer.bottom - outer.top) - (client.bottom - client.top),
            )
        } else {
            (0, 0)
        };
        let (client_w, client_h) = if compact {
            (
                COMPACT_WIDTH_PX.load(Ordering::Relaxed) as f64,
                crate::app::COMPACT_HEIGHT as f64,
            )
        } else {
            (290.0, 300.0)
        };
        let min_w = ((client_w * scale).round() as i32 + border_w).max(1);
        let min_h = ((client_h * scale).round() as i32 + border_h).max(1);
        if lparam.0 != 0 {
            let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            info.ptMinTrackSize.x = min_w;
            info.ptMinTrackSize.y = min_h;
            if compact {
                info.ptMaxTrackSize.x = min_w;
                info.ptMaxTrackSize.y = min_h;
            }
        }
        return result;
    }

    if let Some(hiding) = caption_guard_action(msg) {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let sysmenu = WS_SYSMENU.0 as isize;
            let new_style = if hiding {
                style & !sysmenu
            } else {
                style | sysmenu
            };
            SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if compact && msg == WM_NCHITTEST_MSG && (10..=18).contains(&result.0) {
        // HTCLIENT: the compact pill must not expose resize borders.
        return LRESULT(1);
    }
    result
}

/// Installs the window subclass that hides the native caption buttons during
/// live size/move loops (so the hidden DWM close button cannot peek through
/// while GPUI catches up) and enforces compact-pill sizing/hit-testing.
#[cfg(windows)]
pub fn install_caption_resize_guard(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::SetWindowSubclass;

    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let _ = SetWindowSubclass(
            hwnd,
            Some(caption_resize_subclass_proc),
            CAPTION_GUARD_SUBCLASS_ID,
            0,
        );
    }
}

#[cfg(not(windows))]
pub fn install_caption_resize_guard(_hwnd: isize) {}

#[cfg(windows)]
pub fn set_always_on_top(window: &gpui::Window, enabled: bool) {
    if let Some(hwnd) = window_hwnd(window) {
        set_always_on_top_hwnd(hwnd, enabled);
    }
}

#[cfg(windows)]
pub fn set_always_on_top_hwnd(hwnd: isize, enabled: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };

    let insert_after = if enabled {
        Some(HWND_TOPMOST)
    } else {
        Some(HWND_NOTOPMOST)
    };
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as *mut core::ffi::c_void),
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(windows)]
pub fn hide_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};

    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut core::ffi::c_void), SW_HIDE);
    }
}

#[cfg(windows)]
pub fn toggle_visible_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, IsWindowVisible, SW_HIDE, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow,
        ShowWindow,
    };

    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_HIDE);
        } else {
            let _ = ShowWindow(
                hwnd,
                if IsIconic(hwnd).as_bool() {
                    SW_RESTORE
                } else {
                    SW_SHOWNORMAL
                },
            );
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(windows)]
pub fn focus_visible_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, IsWindowVisible, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
    };

    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

#[cfg(windows)]
pub fn close_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

    unsafe {
        let _ = PostMessageW(
            Some(HWND(hwnd as *mut core::ffi::c_void)),
            WM_CLOSE,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

#[cfg(windows)]
pub fn client_size(window: &gpui::Window) -> Option<(f32, f32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

    let hwnd = hwnd(window)?;
    let mut rect = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rect).ok()? };
    Some((
        (rect.right - rect.left) as f32,
        (rect.bottom - rect.top) as f32,
    ))
}

/// Logical work area rectangle used for window anchoring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

/// Top-left position of a rectangle anchored inside a work area.
pub fn anchor_position(
    anchor: crate::domain::models::WindowAnchor,
    area: WorkArea,
    width: u32,
    height: u32,
    margin: i32,
) -> (i32, i32) {
    use crate::domain::models::WindowAnchor;

    let width = width as i32;
    let height = height as i32;
    let x = match anchor {
        WindowAnchor::TopLeft | WindowAnchor::BottomLeft => area.left + margin,
        WindowAnchor::TopRight | WindowAnchor::BottomRight => {
            area.left + area.width as i32 - width - margin
        }
    };
    let y = match anchor {
        WindowAnchor::TopLeft | WindowAnchor::TopRight => area.top + margin,
        WindowAnchor::BottomLeft | WindowAnchor::BottomRight => {
            area.top + area.height as i32 - height - margin
        }
    };
    let max_x = (area.left + area.width as i32 - width).max(area.left);
    let max_y = (area.top + area.height as i32 - height).max(area.top);
    (x.clamp(area.left, max_x), y.clamp(area.top, max_y))
}

#[cfg(windows)]
pub fn is_window_iconic(window: &gpui::Window) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::IsIconic;

    hwnd(window).is_some_and(|hwnd| unsafe { IsIconic(hwnd).as_bool() })
}

#[cfg(windows)]
pub fn is_window_visible(window: &gpui::Window) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;

    hwnd(window).is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd).as_bool() })
}

/// Current outer top-left position in physical desktop pixels and client size
/// in logical pixels.
#[cfg(windows)]
pub fn window_geometry(window: &gpui::Window) -> Option<(i32, i32, u32, u32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, IsIconic, IsWindowVisible,
    };

    let hwnd = hwnd(window)?;
    if unsafe { IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() } {
        return None;
    }
    let mut outer = RECT::default();
    let mut client = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut outer) }.is_err()
        || unsafe { GetClientRect(hwnd, &mut client) }.is_err()
    {
        return None;
    }
    let scale = window.scale_factor() as f64;
    Some((
        outer.left,
        outer.top,
        (((client.right - client.left) as f64) / scale)
            .round()
            .max(1.0) as u32,
        (((client.bottom - client.top) as f64) / scale)
            .round()
            .max(1.0) as u32,
    ))
}

/// Moves the window to a work-area corner without resizing it.
#[cfg(windows)]
pub fn move_to_anchor(
    window: &gpui::Window,
    anchor: crate::domain::models::WindowAnchor,
    width: i32,
    height: i32,
    margin: i32,
) -> Option<(i32, i32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetWindowPos, SystemParametersInfoW,
    };

    let _ = (width, height);
    let hwnd = hwnd(window)?;
    restore_if_maximized_hwnd(hwnd.0 as isize);
    let mut area = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut area as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()?;

    let mut outer = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut outer) }.is_err() {
        return None;
    }
    // Use the real outer rectangle (physical pixels) so mixed-DPI setups do
    // not compute a mismatched size from logical dimensions and window scale.
    let outer_width = ((outer.right - outer.left).max(1)) as u32;
    let outer_height = ((outer.bottom - outer.top).max(1)) as u32;
    let physical_area = WorkArea {
        left: area.left,
        top: area.top,
        width: (area.right - area.left).max(1) as u32,
        height: (area.bottom - area.top).max(1) as u32,
    };
    let center_x = area.left + (area.right - area.left) / 2;
    let center_y = area.top + (area.bottom - area.top) / 2;
    let target_scale = scale_at_point(center_x, center_y);
    let (x, y) = anchor_position(
        anchor,
        physical_area,
        outer_width,
        outer_height,
        (margin as f64 * target_scale).round() as i32,
    );
    if unsafe {
        SetWindowPos(
            hwnd,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .is_err()
    {
        return None;
    }
    // Callers persist these coordinates directly; they are physical desktop pixels.
    Some((x, y))
}

#[cfg(windows)]
fn monitor_rects() -> Vec<windows::Win32::Foundation::RECT> {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    use windows::core::BOOL;

    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _hdc: HDC,
        _clip: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let monitors = unsafe { &mut *(data.0 as *mut Vec<RECT>) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            monitors.push(info.rcMonitor);
        }
        BOOL(1)
    }

    let mut monitors = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut monitors as *mut _ as isize),
        );
    }
    monitors
}

/// True when at least a 64x32 strip of the rectangle is visible on a monitor.
fn rect_visible_on_monitors(
    left: i64,
    top: i64,
    width: i64,
    height: i64,
    monitors: &[windows::Win32::Foundation::RECT],
) -> bool {
    monitors.iter().any(|monitor| {
        let overlap_x = (left + width).min(monitor.right as i64) - left.max(monitor.left as i64);
        let overlap_y = (top + height).min(monitor.bottom as i64) - top.max(monitor.top as i64);
        overlap_x >= 64 && overlap_y >= 32
    })
}

/// Restores a saved outer position, falling back to bottom-right when off-screen.
#[cfg(windows)]
pub fn restore_window_position(
    window: &gpui::Window,
    x: Option<i32>,
    y: Option<i32>,
    width: i32,
    height: i32,
    margin: i32,
) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    };

    let (Some(x), Some(y)) = (x, y) else {
        place_bottom_right(window, width, height, margin);
        return;
    };
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let mut outer = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut outer) }.is_err() {
        return;
    }
    let outer_width = (outer.right as i64 - outer.left as i64).max(1);
    let outer_height = (outer.bottom as i64 - outer.top as i64).max(1);
    let px = x as i64;
    let py = y as i64;
    let monitors = monitor_rects();
    if !rect_visible_on_monitors(px, py, outer_width, outer_height, &monitors) {
        place_bottom_right(window, width, height, margin);
        return;
    }
    let px = px.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    let py = py.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            px,
            py,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Resizes the client area to logical `width` x `height` and moves the window
/// to saved outer physical `(x, y)`, falling back to the bottom-right corner of
/// the primary work area when no position is saved or it is off-screen.
#[cfg(windows)]
pub fn apply_window_rect_hwnd(
    hwnd: isize,
    x: Option<i32>,
    y: Option<i32>,
    width: u32,
    height: u32,
    margin: i32,
) {
    use crate::domain::models::WindowAnchor;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOZORDER,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetWindowPos, SystemParametersInfoW,
    };

    restore_if_maximized_hwnd(hwnd);
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    let mut outer = RECT::default();
    let mut client = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut outer) }.is_err()
        || unsafe { GetClientRect(hwnd, &mut client) }.is_err()
    {
        return;
    }
    let border_w = ((outer.right - outer.left) - (client.right - client.left)).max(0);
    let border_h = ((outer.bottom - outer.top) - (client.bottom - client.top)).max(0);
    let monitors = monitor_rects();

    let saved = x.zip(y).map(|(x, y)| {
        let target_scale = scale_at_point(x, y);
        let outer_w = ((width as f64 * target_scale).round() as i32 + border_w).max(1);
        let outer_h = ((height as f64 * target_scale).round() as i32 + border_h).max(1);
        ((x, y), outer_w, outer_h, target_scale)
    });

    let (px, py, outer_w, outer_h) = match saved {
        Some(((sx, sy), ow, oh, _scale))
            if rect_visible_on_monitors(sx as i64, sy as i64, ow as i64, oh as i64, &monitors) =>
        {
            (
                sx.clamp(i32::MIN, i32::MAX),
                sy.clamp(i32::MIN, i32::MAX),
                ow,
                oh,
            )
        }
        _ => {
            let mut area = RECT::default();
            let ok = unsafe {
                SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    Some(&mut area as *mut RECT as *mut core::ffi::c_void),
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                )
            };
            if ok.is_err() {
                return;
            }
            let center_x = area.left + (area.right - area.left) / 2;
            let center_y = area.top + (area.bottom - area.top) / 2;
            let target_scale = scale_at_point(center_x, center_y);
            let outer_w = ((width as f64 * target_scale).round() as i32 + border_w).max(1);
            let outer_h = ((height as f64 * target_scale).round() as i32 + border_h).max(1);
            let physical_area = WorkArea {
                left: area.left,
                top: area.top,
                width: (area.right - area.left).max(1) as u32,
                height: (area.bottom - area.top).max(1) as u32,
            };
            let (px, py) = anchor_position(
                WindowAnchor::BottomRight,
                physical_area,
                outer_w as u32,
                outer_h as u32,
                (margin as f64 * target_scale).round() as i32,
            );
            (px, py, outer_w, outer_h)
        }
    };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            px,
            py,
            outer_w,
            outer_h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(windows)]
pub fn place_bottom_right(window: &gpui::Window, width: i32, height: i32, margin: i32) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetWindowPos, SystemParametersInfoW,
    };

    let _ = (width, height);
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let mut area = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut area as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_err() {
        return;
    }

    let mut outer = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut outer) }.is_err() {
        return;
    }
    let outer_width = ((outer.right - outer.left).max(1)) as u32;
    let outer_height = ((outer.bottom - outer.top).max(1)) as u32;
    let physical_area = WorkArea {
        left: area.left,
        top: area.top,
        width: (area.right - area.left).max(1) as u32,
        height: (area.bottom - area.top).max(1) as u32,
    };
    let center_x = area.left + (area.right - area.left) / 2;
    let center_y = area.top + (area.bottom - area.top) / 2;
    let target_scale = scale_at_point(center_x, center_y);
    let (x, y) = anchor_position(
        crate::domain::models::WindowAnchor::BottomRight,
        physical_area,
        outer_width,
        outer_height,
        (margin as f64 * target_scale).round() as i32,
    );
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(windows)]
mod drag_cursor {
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetCursorPos, HCURSOR, HTCLIENT,
        IDC_SIZEALL, LoadCursorW, SetCursor, SetWindowLongPtrW, WM_SETCURSOR, WNDPROC,
    };

    static ORIGINAL_WNDPROC: AtomicIsize = AtomicIsize::new(0);
    static GRAB_CURSOR: AtomicIsize = AtomicIsize::new(0);
    static HOVERING: AtomicBool = AtomicBool::new(false);
    static DRAGGING: AtomicBool = AtomicBool::new(false);
    static HOVER_RECT_VALID: AtomicBool = AtomicBool::new(false);
    static HOVER_LEFT: AtomicI32 = AtomicI32::new(0);
    static HOVER_TOP: AtomicI32 = AtomicI32::new(0);
    static HOVER_RIGHT: AtomicI32 = AtomicI32::new(0);
    static HOVER_BOTTOM: AtomicI32 = AtomicI32::new(0);

    pub(super) fn install(hwnd: isize) {
        if GRAB_CURSOR.load(Ordering::Relaxed) == 0
            && let Some(cursor) = create_cursor()
        {
            GRAB_CURSOR.store(cursor.0 as isize, Ordering::Relaxed);
        }
        if ORIGINAL_WNDPROC.load(Ordering::Relaxed) == 0 {
            unsafe {
                let window = HWND(hwnd as *mut core::ffi::c_void);
                let original = SetWindowLongPtrW(
                    window,
                    GWLP_WNDPROC,
                    grab_cursor_wndproc as *const () as usize as isize,
                );
                if original != 0 {
                    ORIGINAL_WNDPROC.store(original, Ordering::Relaxed);
                }
            }
        }
    }

    pub(super) fn set_hover(active: bool) {
        HOVERING.store(active, Ordering::Relaxed);
        if !active {
            HOVER_RECT_VALID.store(false, Ordering::Relaxed);
        } else {
            apply_cursor();
        }
    }

    pub(super) fn set_hover_rect(hwnd: isize, scale: f32, x: f32, y: f32, width: f32, height: f32) {
        let window = HWND(hwnd as *mut core::ffi::c_void);
        let mut origin = POINT::default();
        if unsafe { ClientToScreen(window, &mut origin) }.as_bool() {
            let left = origin.x + (x * scale).round() as i32;
            let top = origin.y + (y * scale).round() as i32;
            let right = left + (width * scale).round().max(1.0) as i32;
            let bottom = top + (height * scale).round().max(1.0) as i32;
            HOVER_LEFT.store(left, Ordering::Relaxed);
            HOVER_TOP.store(top, Ordering::Relaxed);
            HOVER_RIGHT.store(right, Ordering::Relaxed);
            HOVER_BOTTOM.store(bottom, Ordering::Relaxed);
            HOVER_RECT_VALID.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn set_dragging(active: bool) {
        DRAGGING.store(active, Ordering::Relaxed);
        if active {
            apply_cursor();
        }
    }

    fn apply_cursor() {
        let cursor = GRAB_CURSOR.load(Ordering::Relaxed);
        if cursor != 0 {
            unsafe {
                SetCursor(Some(HCURSOR(cursor as *mut core::ffi::c_void)));
            }
        }
    }

    fn create_cursor() -> Option<HCURSOR> {
        // System four-way move cursor; GPUI's Windows backend has no Move style.
        unsafe { LoadCursorW(None, IDC_SIZEALL).ok() }
    }

    unsafe extern "system" fn grab_cursor_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_SETCURSOR
            && wparam.0 == hwnd.0 as usize
            && (lparam.0 & 0xffff) as u32 == HTCLIENT
        {
            let dragging = DRAGGING.load(Ordering::Relaxed);
            let mut hovering = HOVERING.load(Ordering::Relaxed);
            if hovering && !dragging {
                let inside = if HOVER_RECT_VALID.load(Ordering::Relaxed) {
                    let mut point = POINT::default();
                    unsafe { GetCursorPos(&mut point) }.is_ok()
                        && point.x >= HOVER_LEFT.load(Ordering::Relaxed)
                        && point.x < HOVER_RIGHT.load(Ordering::Relaxed)
                        && point.y >= HOVER_TOP.load(Ordering::Relaxed)
                        && point.y < HOVER_BOTTOM.load(Ordering::Relaxed)
                } else {
                    false
                };
                if !inside {
                    HOVERING.store(false, Ordering::Relaxed);
                    hovering = false;
                }
            }
            if hovering || dragging {
                let cursor = GRAB_CURSOR.load(Ordering::Relaxed);
                if cursor != 0 {
                    let _ = unsafe { SetCursor(Some(HCURSOR(cursor as *mut core::ffi::c_void))) };
                    return LRESULT(0);
                }
            }
        }
        let original = ORIGINAL_WNDPROC.load(Ordering::Relaxed);
        if original != 0 {
            let proc: WNDPROC = Some(unsafe {
                std::mem::transmute::<
                    isize,
                    unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
                >(original)
            });
            unsafe { CallWindowProcW(proc, hwnd, msg, wparam, lparam) }
        } else {
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

#[cfg(windows)]
pub fn install_grab_cursor(hwnd: isize) {
    drag_cursor::install(hwnd);
}

#[cfg(windows)]
pub fn set_grab_cursor_hover(active: bool) {
    drag_cursor::set_hover(active);
}

#[cfg(windows)]
pub fn set_grab_cursor_hover_at(hwnd: isize, scale: f32, x: f32, y: f32, width: f32, height: f32) {
    drag_cursor::set_hover_rect(hwnd, scale, x, y, width, height);
}

#[cfg(windows)]
pub fn set_grab_cursor_dragging(active: bool) {
    drag_cursor::set_dragging(active);
}

#[cfg(not(windows))]
pub fn install_grab_cursor(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn set_grab_cursor_hover(_active: bool) {}

#[cfg(not(windows))]
pub fn set_grab_cursor_hover_at(
    _hwnd: isize,
    _scale: f32,
    _x: f32,
    _y: f32,
    _width: f32,
    _height: f32,
) {
}

#[cfg(not(windows))]
pub fn set_grab_cursor_dragging(_active: bool) {}

/// Maps a Win32 LANGID to the first-launch UI language.
pub fn language_from_ui_language(lang: u32) -> crate::domain::models::Language {
    // Primary language id 0x19 == Russian.
    if lang & 0x03FF == 0x19 {
        crate::domain::models::Language::Ru
    } else {
        crate::domain::models::Language::En
    }
}

/// Detects Russian Windows installations for the first-launch language default.
#[cfg(windows)]
pub fn detect_language() -> crate::domain::models::Language {
    let lang = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    language_from_ui_language(lang as u32)
}

#[cfg(not(windows))]
pub fn detect_language() -> crate::domain::models::Language {
    crate::domain::models::Language::En
}

/// Extracts `#rrggbb` from the DWM `AccentColor` DWORD (`0xAABBGGRR`).
pub fn parse_dwm_accent_color(value: u32) -> String {
    let r = value & 0xff;
    let g = (value >> 8) & 0xff;
    let b = (value >> 16) & 0xff;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Current Windows accent color from the official WinRT `UISettings` API,
/// falling back to the DWM registry value when WinRT is unavailable.
#[cfg(windows)]
pub fn system_accent_color() -> Option<String> {
    if let Some(color) = ui_settings_accent_color() {
        return Some(color);
    }
    registry_accent_color()
}

#[cfg(windows)]
fn ui_settings_accent_color() -> Option<String> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};

    let settings = UISettings::new().ok()?;
    let color = settings.GetColorValue(UIColorType::Accent).ok()?;
    Some(format!("#{:02x}{:02x}{:02x}", color.R, color.G, color.B))
}

#[cfg(windows)]
fn registry_accent_color() -> Option<String> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW,
        RegQueryValueExW,
    };
    use windows::core::PCWSTR;

    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\DWM\0"
        .encode_utf16()
        .collect();
    let mut key = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut key,
        )
    };
    if status.0 != 0 {
        return None;
    }
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let mut kind = REG_VALUE_TYPE(0);
    let status = unsafe {
        RegQueryValueExW(
            key,
            windows::core::w!("AccentColor"),
            None,
            Some(&mut kind),
            Some(&mut value as *mut u32 as *mut u8),
            Some(&mut size),
        )
    };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if status.0 != 0 || kind != REG_DWORD || size != std::mem::size_of::<u32>() as u32 {
        return None;
    }
    Some(parse_dwm_accent_color(value))
}

#[cfg(not(windows))]
pub fn system_accent_color() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn set_dark_mode(_window: &gpui::Window, _dark: bool) {}

#[cfg(not(windows))]
pub fn window_hwnd(_window: &gpui::Window) -> Option<isize> {
    None
}

#[cfg(not(windows))]
pub fn set_always_on_top(_window: &gpui::Window, _enabled: bool) {}

#[cfg(not(windows))]
pub fn set_always_on_top_hwnd(_hwnd: isize, _enabled: bool) {}

#[cfg(not(windows))]
pub fn hide_hwnd(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn toggle_visible_hwnd(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn focus_visible_hwnd(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn close_hwnd(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn client_size(_window: &gpui::Window) -> Option<(f32, f32)> {
    None
}

#[cfg(not(windows))]
pub fn is_window_iconic(_window: &gpui::Window) -> bool {
    false
}

#[cfg(not(windows))]
pub fn is_window_visible(_window: &gpui::Window) -> bool {
    true
}

#[cfg(not(windows))]
pub fn window_geometry(_window: &gpui::Window) -> Option<(i32, i32, u32, u32)> {
    None
}

#[cfg(not(windows))]
pub fn move_to_anchor(
    _window: &gpui::Window,
    _anchor: crate::domain::models::WindowAnchor,
    _width: i32,
    _height: i32,
    _margin: i32,
) -> Option<(i32, i32)> {
    None
}

#[cfg(not(windows))]
pub fn restore_window_position(
    _window: &gpui::Window,
    _x: Option<i32>,
    _y: Option<i32>,
    _width: i32,
    _height: i32,
    _margin: i32,
) {
}

#[cfg(not(windows))]
pub fn apply_window_rect_hwnd(
    _hwnd: isize,
    _x: Option<i32>,
    _y: Option<i32>,
    _width: u32,
    _height: u32,
    _margin: i32,
) {
}

#[cfg(not(windows))]
pub fn place_bottom_right(_window: &gpui::Window, _width: i32, _height: i32, _margin: i32) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::WindowAnchor;

    #[test]
    fn tool_window_style_hides_from_taskbar_and_alt_tab() {
        assert_eq!(tool_window_ex_style(0), WS_EX_TOOLWINDOW);
        assert_eq!(tool_window_ex_style(WS_EX_APPWINDOW), WS_EX_TOOLWINDOW);
        assert_eq!(
            tool_window_ex_style(0x10 | WS_EX_APPWINDOW),
            0x10 | WS_EX_TOOLWINDOW
        );
        assert_eq!(tool_window_ex_style(WS_EX_TOOLWINDOW), WS_EX_TOOLWINDOW);
    }

    #[test]
    fn app_window_style_shows_in_taskbar_and_alt_tab() {
        assert_eq!(app_window_ex_style(0), WS_EX_APPWINDOW);
        assert_eq!(app_window_ex_style(WS_EX_TOOLWINDOW), WS_EX_APPWINDOW);
        assert_eq!(
            app_window_ex_style(0x10 | WS_EX_TOOLWINDOW | WS_EX_APPWINDOW),
            0x10 | WS_EX_APPWINDOW
        );
    }

    #[test]
    fn caption_guard_toggles_only_around_size_move_loops() {
        assert_eq!(caption_guard_action(WM_ENTERSIZEMOVE_MSG), Some(true));
        assert_eq!(caption_guard_action(WM_EXITSIZEMOVE_MSG), Some(false));
        assert_eq!(caption_guard_action(0x0005), None);
        assert_eq!(caption_guard_action(0x0083), None);
    }

    #[test]
    fn anchor_position_targets_each_corner() {
        let area = WorkArea {
            left: 0,
            top: 0,
            width: 1000,
            height: 800,
        };
        let margin = 16;
        assert_eq!(
            anchor_position(WindowAnchor::TopLeft, area, 300, 400, margin),
            (16, 16)
        );
        assert_eq!(
            anchor_position(WindowAnchor::TopRight, area, 300, 400, margin),
            (684, 16)
        );
        assert_eq!(
            anchor_position(WindowAnchor::BottomLeft, area, 300, 400, margin),
            (16, 384)
        );
        assert_eq!(
            anchor_position(WindowAnchor::BottomRight, area, 300, 400, margin),
            (684, 384)
        );
    }

    #[test]
    fn anchor_position_respects_work_area_origin() {
        let area = WorkArea {
            left: -1920,
            top: 40,
            width: 1920,
            height: 1000,
        };
        assert_eq!(
            anchor_position(WindowAnchor::TopLeft, area, 300, 400, 16),
            (-1904, 56)
        );
    }

    #[test]
    fn anchor_position_clamps_when_window_exceeds_work_area() {
        let origin = WorkArea {
            left: 0,
            top: 0,
            width: 800,
            height: 600,
        };
        for anchor in [
            WindowAnchor::TopLeft,
            WindowAnchor::TopRight,
            WindowAnchor::BottomLeft,
            WindowAnchor::BottomRight,
        ] {
            assert_eq!(anchor_position(anchor, origin, 1000, 900, 16), (0, 0));
        }

        let offset = WorkArea {
            left: 100,
            top: 50,
            width: 800,
            height: 600,
        };
        for anchor in [
            WindowAnchor::TopLeft,
            WindowAnchor::TopRight,
            WindowAnchor::BottomLeft,
            WindowAnchor::BottomRight,
        ] {
            assert_eq!(anchor_position(anchor, offset, 1000, 900, 16), (100, 50));
        }
    }

    #[test]
    fn anchor_position_clamps_when_window_matches_area_or_margins_are_oversized() {
        let exact = WorkArea {
            left: 10,
            top: 20,
            width: 800,
            height: 600,
        };
        for anchor in [
            WindowAnchor::TopLeft,
            WindowAnchor::TopRight,
            WindowAnchor::BottomLeft,
            WindowAnchor::BottomRight,
        ] {
            assert_eq!(anchor_position(anchor, exact, 800, 600, 16), (10, 20));
        }

        let area = WorkArea {
            left: 0,
            top: 0,
            width: 1000,
            height: 800,
        };
        assert_eq!(
            anchor_position(WindowAnchor::TopLeft, area, 300, 400, 500),
            (500, 400)
        );
        assert_eq!(
            anchor_position(WindowAnchor::TopRight, area, 300, 400, 500),
            (200, 400)
        );
        assert_eq!(
            anchor_position(WindowAnchor::BottomLeft, area, 300, 400, 500),
            (500, 0)
        );
        assert_eq!(
            anchor_position(WindowAnchor::BottomRight, area, 300, 400, 500),
            (200, 0)
        );
    }

    #[test]
    fn anchor_position_handles_zero_and_negative_margins() {
        let area = WorkArea {
            left: 0,
            top: 0,
            width: 1000,
            height: 800,
        };
        assert_eq!(
            anchor_position(WindowAnchor::TopLeft, area, 300, 400, 0),
            (0, 0)
        );
        assert_eq!(
            anchor_position(WindowAnchor::TopRight, area, 300, 400, 0),
            (700, 0)
        );
        assert_eq!(
            anchor_position(WindowAnchor::BottomLeft, area, 300, 400, 0),
            (0, 400)
        );
        assert_eq!(
            anchor_position(WindowAnchor::BottomRight, area, 300, 400, 0),
            (700, 400)
        );
        // Negative margins are still clamped inside the work area.
        assert_eq!(
            anchor_position(WindowAnchor::TopLeft, area, 300, 400, -10),
            (0, 0)
        );
        assert_eq!(
            anchor_position(WindowAnchor::TopRight, area, 300, 400, -10),
            (700, 0)
        );
        assert_eq!(
            anchor_position(WindowAnchor::BottomLeft, area, 300, 400, -10),
            (0, 400)
        );
        assert_eq!(
            anchor_position(WindowAnchor::BottomRight, area, 300, 400, -10),
            (700, 400)
        );
    }

    #[test]
    fn anchor_position_handles_negative_origin_bottom_right() {
        let area = WorkArea {
            left: -1920,
            top: -200,
            width: 1920,
            height: 1080,
        };
        assert_eq!(
            anchor_position(WindowAnchor::BottomRight, area, 300, 400, 16),
            (-316, 464)
        );
        // Oversized windows clamp to the negative work-area origin.
        assert_eq!(
            anchor_position(WindowAnchor::BottomRight, area, 3000, 2000, 16),
            (-1920, -200)
        );
    }

    #[test]
    fn parse_dwm_accent_color_extracts_rgb_channels() {
        assert_eq!(parse_dwm_accent_color(0xffd47800), "#0078d4");
        assert_eq!(parse_dwm_accent_color(0xff0000ff), "#ff0000");
        assert_eq!(parse_dwm_accent_color(0xff00ff00), "#00ff00");
        assert_eq!(parse_dwm_accent_color(0xffffffff), "#ffffff");
        assert_eq!(parse_dwm_accent_color(0x00000000), "#000000");
        assert_eq!(parse_dwm_accent_color(0xff123456), "#563412");
    }

    #[test]
    fn language_from_ui_language_detects_russian_primary_id() {
        use crate::domain::models::Language;
        assert_eq!(language_from_ui_language(0x0419), Language::Ru);
        assert_eq!(language_from_ui_language(0x0409), Language::En);
        assert_eq!(language_from_ui_language(0), Language::En);
    }

    #[test]
    fn rect_visibility_requires_64_by_32_overlap() {
        use windows::Win32::Foundation::RECT;
        let monitor = [RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        }];
        assert!(rect_visible_on_monitors(0, 0, 300, 400, &monitor));
        assert!(rect_visible_on_monitors(1856, 1048, 300, 400, &monitor)); // 64x32
        assert!(!rect_visible_on_monitors(1857, 1048, 300, 400, &monitor));
        assert!(!rect_visible_on_monitors(0, 1049, 300, 400, &monitor));
        assert!(!rect_visible_on_monitors(1920, 0, 300, 400, &monitor));
        assert!(!rect_visible_on_monitors(-300, 0, 300, 400, &monitor));
    }

    #[test]
    fn anchor_position_handles_zero_size_work_area() {
        let area = WorkArea {
            left: 100,
            top: 200,
            width: 0,
            height: 0,
        };
        for anchor in [
            WindowAnchor::TopLeft,
            WindowAnchor::TopRight,
            WindowAnchor::BottomLeft,
            WindowAnchor::BottomRight,
        ] {
            assert_eq!(anchor_position(anchor, area, 300, 400, 16), (100, 200));
        }

        let negative = WorkArea {
            left: -50,
            top: -75,
            width: 0,
            height: 0,
        };
        assert_eq!(
            anchor_position(WindowAnchor::BottomRight, negative, 300, 400, 16),
            (-50, -75)
        );
    }
}
