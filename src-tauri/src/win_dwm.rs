//! Windows 11 shell integration: DWM chrome, Mica backdrop, theme detection,
//! work-area placement and window modes.

use crate::domain::models::{
    Backdrop, Language, Settings, ThemeSetting, WindowAnchor, WindowBounds, WindowMode,
};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};
#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::RECT;
#[cfg(windows)]
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
#[cfg(windows)]
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

/// Margin from the screen edge used when anchoring the widget.
pub const SCREEN_MARGIN: i32 = 16;
/// Margin for the compact pill.
pub const COMPACT_MARGIN: i32 = 12;
/// Compact pill size.
pub const COMPACT_WIDTH: u32 = 164;
pub const COMPACT_HEIGHT: u32 = 38;

/// Monotonic generation used to debounce window-bounds persistence.
static BOUNDS_PENDING: AtomicBool = AtomicBool::new(false);

/// Resolves the effective palette for a theme setting.
pub fn resolved_dark(setting: ThemeSetting) -> bool {
    match setting {
        ThemeSetting::Dark => true,
        ThemeSetting::Light => false,
        ThemeSetting::System => system_theme_is_dark(),
    }
}

/// `"dark"` / `"light"` for the frontend.
pub fn theme_name(dark: bool) -> &'static str {
    if dark {
        "dark"
    } else {
        "light"
    }
}

/// Reads `AppsUseLightTheme`; falls back to dark (the primary target palette).
#[cfg(windows)]
pub fn system_theme_is_dark() -> bool {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value = wide("AppsUseLightTheme");
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if status.0 != 0 {
        // Missing/unreadable registry value: dark is the primary target palette.
        true
    } else {
        data == 0
    }
}

#[cfg(not(windows))]
pub fn system_theme_is_dark() -> bool {
    true
}

/// Detects Russian Windows installations for the first-launch language default.
#[cfg(windows)]
pub fn detect_language() -> Language {
    // Primary language id 0x19 == Russian.
    let lang = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    if lang & 0x03FF == 0x19 {
        Language::Ru
    } else {
        Language::En
    }
}

#[cfg(not(windows))]
pub fn detect_language() -> Language {
    Language::En
}

/// Applies rounded corners and immersive dark mode to the native frame.
#[cfg(windows)]
fn apply_dwm_attributes(window: &WebviewWindow, dark: bool) {
    let Ok(hwnd) = window.hwnd() else {
        eprintln!("[dwm] window handle unavailable");
        return;
    };

    unsafe {
        let corner: i32 = 2; // DWMWCP_ROUND
        if let Err(error) = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        ) {
            eprintln!("[dwm] rounded corners unavailable: {error}");
        }

        let immersive: i32 = i32::from(dark);
        if let Err(error) = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &immersive as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        ) {
            eprintln!("[dwm] immersive dark mode unavailable: {error}");
        }
    }
}

#[cfg(not(windows))]
fn apply_dwm_attributes(_window: &WebviewWindow, _dark: bool) {}

/// Applies DWM frame theme plus the selected backdrop material.
///
/// Returns `true` when Mica is actually active. Failures are non-fatal: the
/// frontend/tokens fall back to a solid Fluent surface.
pub fn apply_effects(window: &WebviewWindow, settings: &Settings) -> bool {
    let dark = resolved_dark(settings.theme);

    // DWM owns the native frame. We deliberately avoid `set_theme`, which would
    // pin the window theme and can echo `ThemeChanged` back into this handler.
    apply_dwm_attributes(window, dark);

    match settings.backdrop {
        Backdrop::Mica => match window_vibrancy::apply_mica(window, Some(dark)) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("[dwm] mica unavailable, using solid surface: {error}");
                let _ = window_vibrancy::clear_mica(window);
                false
            }
        },
        Backdrop::Solid => {
            if let Err(error) = window_vibrancy::clear_mica(window) {
                eprintln!("[dwm] clearing mica failed (likely not applied): {error}");
            }
            false
        }
    }
}

/// Re-applies effects after a Windows theme change and notifies the frontend.
pub fn refresh_theme(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Some(state) = app.try_state::<crate::AppState>() else {
        return;
    };
    let settings = state.lock_data().settings.clone();
    if settings.theme != ThemeSetting::System {
        return;
    }

    let dark = resolved_dark(settings.theme);
    let mica = apply_effects(&window, &settings);
    state.mica_active.store(mica, Ordering::SeqCst);
    let _ = app.emit("theme-changed", theme_name(dark));
}

/// Applies the widget / standard window mode and always-on-top state.
pub fn apply_window_mode(window: &WebviewWindow, settings: &Settings) -> Result<(), String> {
    let widget = settings.window_mode == WindowMode::Widget;
    window
        .set_decorations(!widget)
        .map_err(|error| format!("set_decorations failed: {error}"))?;
    window
        .set_skip_taskbar(settings.skip_taskbar_in_widget && widget)
        .map_err(|error| format!("set_skip_taskbar failed: {error}"))?;
    window
        .set_always_on_top(settings.always_on_top)
        .map_err(|error| format!("set_always_on_top failed: {error}"))?;
    window
        .set_resizable(!settings.window_bounds.compact)
        .map_err(|error| format!("set_resizable failed: {error}"))?;
    Ok(())
}

/// Applies saved geometry, resetting to the primary work area when it is off-screen.
pub fn apply_position(window: &WebviewWindow, settings: &Settings) -> Result<(), String> {
    let bounds = &settings.window_bounds;
    let width = bounds.width.max(120);
    let height = bounds.height.max(32);
    window
        .set_size(LogicalSize::new(width, height))
        .map_err(|error| format!("set_size failed: {error}"))?;

    let saved_is_visible = bounds_visible(window, bounds);
    match (bounds.x, bounds.y, saved_is_visible) {
        (Some(x), Some(y), true) => window
            .set_position(LogicalPosition::new(x, y))
            .map_err(|error| format!("set_position failed: {error}")),
        _ => place_bottom_right(window, width, height, SCREEN_MARGIN),
    }
}

/// Anchors the window to the bottom-right corner of the primary work area.
pub fn place_bottom_right(
    window: &WebviewWindow,
    width: u32,
    height: u32,
    margin: i32,
) -> Result<(), String> {
    let area = primary_work_area_logical(window)?;
    let x = area.left + area.width as i32 - width as i32 - margin;
    let y = area.top + area.height as i32 - height as i32 - margin;
    window
        .set_position(LogicalPosition::new(x, y))
        .map_err(|error| format!("set_position failed: {error}"))
}

/// Places the window in a corner of the primary monitor work area.
pub fn place_anchor(
    window: &WebviewWindow,
    anchor: WindowAnchor,
    width: u32,
    height: u32,
    margin: i32,
) -> Result<(), String> {
    move_to_anchor(window, anchor, width, height, margin).map(|_| ())
}

/// Moves the window to an anchor and returns the applied logical position.
pub fn move_to_anchor(
    window: &WebviewWindow,
    anchor: WindowAnchor,
    width: u32,
    height: u32,
    margin: i32,
) -> Result<(i32, i32), String> {
    let (x, y) = anchor_position_for_window(window, anchor, width, height, margin)?;
    window
        .set_position(LogicalPosition::new(x, y))
        .map_err(|error| format!("set_position failed: {error}"))?;
    Ok((x, y))
}

/// Logical primary monitor work area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

/// Logical top-left position of an anchored rectangle inside a work area.
pub fn anchor_position(
    anchor: WindowAnchor,
    area: WorkArea,
    width: u32,
    height: u32,
    margin: i32,
) -> (i32, i32) {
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

/// Resolves an anchored position against the primary monitor work area.
pub fn anchor_position_for_window(
    window: &WebviewWindow,
    anchor: WindowAnchor,
    width: u32,
    height: u32,
    margin: i32,
) -> Result<(i32, i32), String> {
    let area = primary_work_area_logical(window)?;
    Ok(anchor_position(anchor, area, width, height, margin))
}

/// Physical work area from `SPI_GETWORKAREA`, converted to logical pixels.
#[cfg(windows)]
fn primary_work_area_logical(window: &WebviewWindow) -> Result<WorkArea, String> {
    // SPI_GETWORKAREA is physical pixels of the primary monitor; divide by that monitor's
    // scale, not by the scale of whichever monitor the window currently sits on.
    let scale = window
        .primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| monitor.scale_factor())
        .or_else(|| window.scale_factor().ok())
        .unwrap_or(1.0);
    let mut rect = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .map_err(|error| format!("SPI_GETWORKAREA failed: {error}"))?;

    Ok(WorkArea {
        left: (rect.left as f64 / scale).round() as i32,
        top: (rect.top as f64 / scale).round() as i32,
        width: ((rect.right - rect.left) as f64 / scale).round().max(1.0) as u32,
        height: ((rect.bottom - rect.top) as f64 / scale).round().max(1.0) as u32,
    })
}

#[cfg(not(windows))]
fn primary_work_area_logical(window: &WebviewWindow) -> Result<WorkArea, String> {
    let monitor = window
        .primary_monitor()
        .map_err(|error| format!("primary_monitor failed: {error}"))?
        .ok_or_else(|| "no primary monitor".to_string())?;
    let scale = monitor.scale_factor();
    let size = monitor.size();
    let position = monitor.position();
    Ok(WorkArea {
        left: (position.x as f64 / scale) as i32,
        top: (position.y as f64 / scale) as i32,
        width: (size.width as f64 / scale) as u32,
        height: (size.height as f64 / scale) as u32,
    })
}

/// Ensures at least a usable strip of the saved rectangle is on a connected monitor.
fn bounds_visible(window: &WebviewWindow, bounds: &WindowBounds) -> bool {
    let (Some(x), Some(y)) = (bounds.x, bounds.y) else {
        return false;
    };
    let Ok(scale) = window.scale_factor() else {
        return false;
    };
    let Ok(monitors) = window.available_monitors() else {
        return false;
    };
    let width = (bounds.width as f64 * scale).round() as i32;
    let height = (bounds.height as f64 * scale).round() as i32;
    let window_left = (x as f64 * scale).round() as i32;
    let window_top = (y as f64 * scale).round() as i32;

    monitors.iter().any(|monitor| {
        let position = monitor.position();
        let size = monitor.size();
        let overlap_x =
            (window_left + width).min(position.x + size.width as i32) - window_left.max(position.x);
        let overlap_y =
            (window_top + height).min(position.y + size.height as i32) - window_top.max(position.y);
        overlap_x >= 64 && overlap_y >= 32
    })
}

/// Switches to/from the compact pill, keeping expanded dimensions for restoring.
pub fn apply_compact(window: &WebviewWindow, settings: &Settings) -> Result<(), String> {
    let compact = settings.window_bounds.compact;
    if compact {
        window
            .set_min_size(Some(LogicalSize::new(120, 32)))
            .map_err(|error| format!("set_min_size failed: {error}"))?;
        window
            .set_resizable(false)
            .map_err(|error| format!("set_resizable failed: {error}"))?;
        window
            .set_size(LogicalSize::new(COMPACT_WIDTH, COMPACT_HEIGHT))
            .map_err(|error| format!("set_size failed: {error}"))?;
        place_bottom_right(window, COMPACT_WIDTH, COMPACT_HEIGHT, COMPACT_MARGIN)?;
    } else {
        window
            .set_min_size(Some(LogicalSize::new(290, 300)))
            .map_err(|error| format!("set_min_size failed: {error}"))?;
        window
            .set_resizable(true)
            .map_err(|error| format!("set_resizable failed: {error}"))?;
        window
            .set_size(LogicalSize::new(
                settings.window_bounds.width,
                settings.window_bounds.height,
            ))
            .map_err(|error| format!("set_size failed: {error}"))?;
        if bounds_visible(window, &settings.window_bounds) {
            window
                .set_position(LogicalPosition::new(
                    settings.window_bounds.x.unwrap_or(0),
                    settings.window_bounds.y.unwrap_or(0),
                ))
                .map_err(|error| format!("set_position failed: {error}"))?;
        } else {
            place_bottom_right(
                window,
                settings.window_bounds.width,
                settings.window_bounds.height,
                SCREEN_MARGIN,
            )?;
        }
    }
    Ok(())
}

/// Shows/focuses the window, or hides it when it is already visible.
pub fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    if visible {
        let _ = window.hide();
    } else {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Brings the window to the foreground (notification click, second instance).
pub fn focus_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

/// Reads the current geometry without taking the app data lock (avoids event-loop deadlocks).
pub fn capture_bounds(app: &AppHandle) -> Option<WindowBounds> {
    let window = app.get_webview_window("main")?;
    if window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(false) {
        return None;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let mut bounds = WindowBounds::default();
    let mut captured = false;
    if let Ok(position) = window.outer_position() {
        bounds.x = Some((position.x as f64 / scale).round() as i32);
        bounds.y = Some((position.y as f64 / scale).round() as i32);
        captured = true;
    }
    if let Ok(size) = window.inner_size() {
        bounds.width = (size.width as f64 / scale).round().max(1.0) as u32;
        bounds.height = (size.height as f64 / scale).round().max(1.0) as u32;
        captured = true;
    }
    captured.then_some(bounds)
}

/// Debounces move/resize events (500 ms) into a single pending persist task.
pub fn schedule_bounds_persist(app: &AppHandle) {
    if BOUNDS_PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        BOUNDS_PENDING.store(false, Ordering::SeqCst);
        if let Err(error) = crate::commands::persist_bounds(&app) {
            eprintln!("[window] could not persist bounds: {error}");
        }
    });
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
