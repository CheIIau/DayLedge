#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod date_mask;
mod domain;
mod i18n;
mod instance;
mod notifications;
mod storage;
mod store;
mod theme;
mod tray;
mod win32;

use app::{COMPACT_HEIGHT, COMPACT_WIDTH, DayLedgeApp};
use gpui::{
    App, AppContext, Bounds, QuitMode, TaskExt, WindowBackgroundAppearance, WindowBounds,
    WindowOptions, px, size,
};
use gpui_component::Root;
use gpui_platform::application;
use store::Store;

fn main() {
    let launched_from_autostart = std::env::args_os()
        .skip(1)
        .any(|arg| arg == autostart::AUTOSTART_ARG);
    let Some(instance) = instance::acquire_single_instance() else {
        std::process::exit(0);
    };
    notifications::init_identity();
    application()
        .with_assets(gpui_kit_assets::AllAssets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            cx.set_app_identity("com.dayledge.app", "DayLedge");

            let mut store = Store::load();
            if !store.read_only
                && let Err(error) = autostart::sync(store.settings().autostart)
            {
                store.warnings.push(error);
            }
            let mica = matches!(
                store.data.settings.backdrop,
                crate::domain::models::Backdrop::Mica
            );

            let saved = &store.data.settings.window_bounds;
            let compact = saved.compact;
            let window_size = if compact {
                size(px(COMPACT_WIDTH as f32), px(COMPACT_HEIGHT as f32))
            } else {
                size(
                    px(saved.width.max(290) as f32),
                    px(saved.height.max(300) as f32),
                )
            };
            let min_size = if compact {
                size(px(COMPACT_WIDTH as f32), px(COMPACT_HEIGHT as f32))
            } else {
                size(px(290.), px(300.))
            };
            // The window starts centered, then moves itself to the saved
            // work-area anchor once it exists.
            let bounds = Bounds::centered(None, window_size, cx);

            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("DayLedge".into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    window_background: if mica {
                        WindowBackgroundAppearance::MicaBackdrop
                    } else {
                        WindowBackgroundAppearance::Opaque
                    },
                    window_min_size: Some(min_size),
                    ..Default::default()
                },
                move |window, cx| {
                    let app = cx.new(|cx| {
                        DayLedgeApp::new(window, cx, store, instance, launched_from_autostart)
                    });
                    cx.new(|cx| Root::new(app, window, cx))
                },
            )
            .detach_and_log_err(cx);

            if !launched_from_autostart {
                cx.activate(true);
            }
        });
}
