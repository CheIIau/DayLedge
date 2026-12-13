//! Localized Windows system tray menu and events.

use crate::commands;
use crate::domain::models::{Language, Settings, WindowMode};
use crate::win_dwm;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;
pub const TRAY_ID: &str = "main-tray";

struct Labels {
    show_hide: &'static str,
    always_on_top: &'static str,
    widget: &'static str,
    standard: &'static str,
    autostart: &'static str,
    exit: &'static str,
}

fn labels(language: Language) -> Labels {
    match language {
        Language::En => Labels {
            show_hide: "Show / Hide Window",
            always_on_top: "Always on Top",
            widget: "Widget Mode",
            standard: "Standard Window",
            autostart: "Launch at Windows Startup",
            exit: "Exit",
        },
        Language::Ru => Labels {
            show_hide: "Показать / скрыть окно",
            always_on_top: "Поверх всех окон",
            widget: "Режим виджета",
            standard: "Стандартное окно",
            autostart: "Запускать при старте Windows",
            exit: "Выход",
        },
    }
}

fn build_menu(app: &AppHandle, settings: &Settings) -> tauri::Result<Menu<tauri::Wry>> {
    let text = labels(settings.language);
    let always_on_top = CheckMenuItem::with_id(
        app,
        "toggle_always_on_top",
        text.always_on_top,
        true,
        settings.always_on_top,
        None::<&str>,
    )?;
    let widget = CheckMenuItem::with_id(
        app,
        "mode_widget",
        text.widget,
        true,
        settings.window_mode == WindowMode::Widget,
        None::<&str>,
    )?;
    let standard = CheckMenuItem::with_id(
        app,
        "mode_standard",
        text.standard,
        true,
        settings.window_mode == WindowMode::Standard,
        None::<&str>,
    )?;
    let autostart = CheckMenuItem::with_id(
        app,
        "toggle_autostart",
        text.autostart,
        true,
        settings.autostart,
        None::<&str>,
    )?;
    let show_hide = MenuItem::with_id(app, "toggle_window", text.show_hide, true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "exit", text.exit, true, None::<&str>)?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let sep4 = PredefinedMenuItem::separator(app)?;

    Menu::with_items(
        app,
        &[
            &show_hide,
            &sep1,
            &always_on_top,
            &sep2,
            &widget,
            &standard,
            &sep3,
            &autostart,
            &sep4,
            &exit,
        ],
    )
}

fn on_menu_event(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref();
    match id {
        "toggle_window" => win_dwm::toggle_window(app),
        "toggle_always_on_top" => {
            if let Err(error) = commands::toggle_always_on_top(app) {
                eprintln!("[tray] {error}");
            }
        }
        "mode_widget" => {
            if let Err(error) = commands::set_window_mode_value(app, WindowMode::Widget) {
                eprintln!("[tray] {error}");
            }
        }
        "mode_standard" => {
            if let Err(error) = commands::set_window_mode_value(app, WindowMode::Standard) {
                eprintln!("[tray] {error}");
            }
        }
        "toggle_autostart" => {
            if let Err(error) = commands::toggle_autostart(app) {
                eprintln!("[tray] {error}");
            }
        }
        "exit" => {
            let _ = commands::persist_bounds(app);
            app.exit(0);
        }
        other => eprintln!("[tray] unknown menu id: {other}"),
    }
}

fn on_tray_icon_event(app: &AppHandle, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        win_dwm::toggle_window(app);
    }
}

/// Creates the tray icon. Must be called after the app handle is available.
pub fn setup(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let menu = build_menu(app, settings).map_err(|error| format!("tray menu: {error}"))?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("DayLedge")
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(|tray, event| on_tray_icon_event(tray.app_handle(), event));
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder
        .build(app)
        .map(|_| ())
        .map_err(|error| format!("tray icon: {error}"))
}

/// Rebuilds the tray menu (language, checked states) without recreating the icon.
pub fn refresh(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return setup(app, settings);
    };
    let menu = build_menu(app, settings).map_err(|error| format!("tray menu: {error}"))?;
    tray.set_menu(Some(menu))
        .map_err(|error| format!("tray set_menu: {error}"))?;
    tray.set_tooltip(Some("DayLedge"))
        .map_err(|error| format!("tray tooltip: {error}"))?;
    Ok(())
}
