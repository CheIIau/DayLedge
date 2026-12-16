//! Windows system tray icon and global hotkey helpers.

use crate::domain::models::WindowMode;
use crate::i18n::{Lang, strings};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
};

pub const TRAY_ID: &str = "dayledge-tray";

pub struct TrayController {
    tray: TrayIcon,
    pin_item: CheckMenuItem,
    autostart_item: CheckMenuItem,
}

struct TrayMenu {
    menu: Menu,
    pin_item: CheckMenuItem,
    autostart_item: CheckMenuItem,
}

impl TrayController {
    pub fn setup(
        lang: Lang,
        pinned: bool,
        autostart: bool,
        mode: WindowMode,
    ) -> Result<Self, String> {
        let built = build_menu(lang, pinned, autostart, mode)?;
        let mut builder = TrayIconBuilder::new()
            .with_id(TRAY_ID)
            .with_menu(Box::new(built.menu))
            .with_menu_on_left_click(false)
            .with_tooltip("DayLedge");
        if let Some(icon) = tray_icon()? {
            builder = builder.with_icon(icon);
        }
        let tray = builder
            .build()
            .map_err(|error| format!("could not create tray icon: {error}"))?;
        Ok(Self {
            tray,
            pin_item: built.pin_item,
            autostart_item: built.autostart_item,
        })
    }

    pub fn refresh_menu(
        &mut self,
        lang: Lang,
        pinned: bool,
        autostart: bool,
        mode: WindowMode,
    ) -> Result<(), String> {
        let built = build_menu(lang, pinned, autostart, mode)?;
        self.tray.set_menu(Some(Box::new(built.menu)));
        self.pin_item = built.pin_item;
        self.autostart_item = built.autostart_item;
        Ok(())
    }

    pub fn set_pinned(&self, pinned: bool) {
        self.pin_item.set_checked(pinned);
    }

    pub fn set_autostart(&self, autostart: bool) {
        self.autostart_item.set_checked(autostart);
    }
}

fn build_menu(
    lang: Lang,
    pinned: bool,
    autostart: bool,
    mode: WindowMode,
) -> Result<TrayMenu, String> {
    let s = strings(lang);
    let show_hide = MenuItem::with_id("toggle_window", s.tray_show_hide, true, None);
    let sep1 = PredefinedMenuItem::separator();
    let pin = CheckMenuItem::with_id("toggle_always_on_top", s.pin, true, pinned, None);
    let sep2 = PredefinedMenuItem::separator();
    let mode_widget = CheckMenuItem::with_id(
        "mode_widget",
        s.tray_mode_widget,
        true,
        mode == WindowMode::Widget,
        None,
    );
    let mode_window = CheckMenuItem::with_id(
        "mode_window",
        s.tray_mode_window,
        true,
        mode == WindowMode::Standard,
        None,
    );
    let sep3 = PredefinedMenuItem::separator();
    let autostart_item =
        CheckMenuItem::with_id("toggle_autostart", s.tray_autostart, true, autostart, None);
    let sep4 = PredefinedMenuItem::separator();
    let exit = MenuItem::with_id("exit", s.tray_exit, true, None);
    let menu = Menu::with_items(&[
        &show_hide,
        &sep1,
        &pin,
        &sep2,
        &mode_widget,
        &mode_window,
        &sep3,
        &autostart_item,
        &sep4,
        &exit,
    ])
    .map_err(|error| format!("tray menu: {error}"))?;
    Ok(TrayMenu {
        menu,
        pin_item: pin,
        autostart_item,
    })
}

fn tray_icon() -> Result<Option<Icon>, String> {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            if (dx * dx + dy * dy).sqrt() > 14.0 {
                continue;
            }
            let (r, g, b) = if check_pixel(x as f32, y as f32) {
                (255, 255, 255)
            } else {
                (0x60, 0xcd, 0xff)
            };
            let index = (y * SIZE + x) * 4;
            rgba[index] = r;
            rgba[index + 1] = g;
            rgba[index + 2] = b;
            rgba[index + 3] = 255;
        }
    }
    Icon::from_rgba(rgba, SIZE as u32, SIZE as u32)
        .map(Some)
        .map_err(|error| format!("tray icon: {error}"))
}

fn check_pixel(x: f32, y: f32) -> bool {
    segment_distance(x, y, 8.0, 16.0, 14.0, 22.0) < 1.8
        || segment_distance(x, y, 14.0, 22.0, 24.0, 11.0) < 1.8
}

fn segment_distance(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let length = vx * vx + vy * vy;
    let t = if length <= f32::EPSILON {
        0.0
    } else {
        ((wx * vx + wy * vy) / length).clamp(0.0, 1.0)
    };
    let cx = ax + t * vx;
    let cy = ay + t * vy;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

pub fn parse_hotkey(value: &str) -> Option<HotKey> {
    let mut modifiers = Modifiers::empty();
    let mut key = None;
    for raw in value.split('+') {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "alt" => modifiers |= Modifiers::ALT,
            "shift" => modifiers |= Modifiers::SHIFT,
            "win" | "super" | "meta" | "cmd" => modifiers |= Modifiers::SUPER,
            _ => {
                if key.is_some() {
                    return None;
                }
                key = Some(parse_code(token)?);
            }
        }
    }
    let key = key?;
    if modifiers.is_empty() && !is_function_key(key) {
        return None;
    }
    Some(HotKey::new(Some(modifiers), key))
}

fn is_function_key(code: Code) -> bool {
    matches!(
        code,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
            | Code::F13
            | Code::F14
            | Code::F15
            | Code::F16
            | Code::F17
            | Code::F18
            | Code::F19
            | Code::F20
            | Code::F21
            | Code::F22
            | Code::F23
            | Code::F24
    )
}

fn parse_code(token: &str) -> Option<Code> {
    let upper = token.to_ascii_uppercase();
    let code = match upper.as_str() {
        "A" => Code::KeyA,
        "B" => Code::KeyB,
        "C" => Code::KeyC,
        "D" => Code::KeyD,
        "E" => Code::KeyE,
        "F" => Code::KeyF,
        "G" => Code::KeyG,
        "H" => Code::KeyH,
        "I" => Code::KeyI,
        "J" => Code::KeyJ,
        "K" => Code::KeyK,
        "L" => Code::KeyL,
        "M" => Code::KeyM,
        "N" => Code::KeyN,
        "O" => Code::KeyO,
        "P" => Code::KeyP,
        "Q" => Code::KeyQ,
        "R" => Code::KeyR,
        "S" => Code::KeyS,
        "T" => Code::KeyT,
        "U" => Code::KeyU,
        "V" => Code::KeyV,
        "W" => Code::KeyW,
        "X" => Code::KeyX,
        "Y" => Code::KeyY,
        "Z" => Code::KeyZ,
        "0" => Code::Digit0,
        "1" => Code::Digit1,
        "2" => Code::Digit2,
        "3" => Code::Digit3,
        "4" => Code::Digit4,
        "5" => Code::Digit5,
        "6" => Code::Digit6,
        "7" => Code::Digit7,
        "8" => Code::Digit8,
        "9" => Code::Digit9,
        "F1" => Code::F1,
        "F2" => Code::F2,
        "F3" => Code::F3,
        "F4" => Code::F4,
        "F5" => Code::F5,
        "F6" => Code::F6,
        "F7" => Code::F7,
        "F8" => Code::F8,
        "F9" => Code::F9,
        "F10" => Code::F10,
        "F11" => Code::F11,
        "F12" => Code::F12,
        "F13" => Code::F13,
        "F14" => Code::F14,
        "F15" => Code::F15,
        "F16" => Code::F16,
        "F17" => Code::F17,
        "F18" => Code::F18,
        "F19" => Code::F19,
        "F20" => Code::F20,
        "F21" => Code::F21,
        "F22" => Code::F22,
        "F23" => Code::F23,
        "F24" => Code::F24,
        "SPACE" => Code::Space,
        "ENTER" | "RETURN" => Code::Enter,
        "TAB" => Code::Tab,
        "ESC" | "ESCAPE" => Code::Escape,
        "BACKSPACE" | "BACK" => Code::Backspace,
        "DEL" | "DELETE" => Code::Delete,
        "INS" | "INSERT" => Code::Insert,
        "HOME" => Code::Home,
        "END" => Code::End,
        "PAGEUP" | "PGUP" => Code::PageUp,
        "PAGEDOWN" | "PGDN" => Code::PageDown,
        "UP" | "ARROWUP" => Code::ArrowUp,
        "DOWN" | "ARROWDOWN" => Code::ArrowDown,
        "LEFT" | "ARROWLEFT" => Code::ArrowLeft,
        "RIGHT" | "ARROWRIGHT" => Code::ArrowRight,
        _ => return None,
    };
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_shortcut() {
        let hotkey = parse_hotkey("Ctrl+Alt+T").expect("hotkey");
        let expected = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyT);
        assert_eq!(hotkey.id(), expected.id());
    }

    #[test]
    fn rejects_unknown_key() {
        assert!(parse_hotkey("Ctrl+Alt+Unknown").is_none());
        assert!(parse_hotkey("Ctrl+Alt+T+U").is_none());
        assert!(parse_hotkey("").is_none());
        assert!(parse_hotkey("Ctrl+Alt").is_none());
    }

    #[test]
    fn parses_case_insensitively() {
        let lower = parse_hotkey("ctrl+alt+t").expect("hotkey");
        let upper = parse_hotkey("Ctrl+Alt+T").expect("hotkey");
        assert_eq!(lower.id(), upper.id());
    }

    fn assert_hotkey(actual: Option<HotKey>, modifiers: Modifiers, code: Code) {
        let actual = actual.expect("hotkey should parse");
        let expected = HotKey::new(Some(modifiers), code);
        assert_eq!(
            actual.id(),
            expected.id(),
            "expected {modifiers:?}+{code:?}"
        );
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-5,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn parses_all_modifier_aliases() {
        let aliases = [
            ("ctrl", Modifiers::CONTROL),
            ("control", Modifiers::CONTROL),
            ("alt", Modifiers::ALT),
            ("shift", Modifiers::SHIFT),
            ("win", Modifiers::SUPER),
            ("super", Modifiers::SUPER),
            ("meta", Modifiers::SUPER),
            ("cmd", Modifiers::SUPER),
        ];
        for (alias, modifier) in aliases {
            assert_hotkey(parse_hotkey(&format!("{alias}+A")), modifier, Code::KeyA);
        }
        assert_hotkey(
            parse_hotkey("Ctrl+Alt+Shift+Win+A"),
            Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT | Modifiers::SUPER,
            Code::KeyA,
        );
    }

    #[test]
    fn parses_digits_function_keys_and_named_keys() {
        let digits = [
            ("0", Code::Digit0),
            ("1", Code::Digit1),
            ("2", Code::Digit2),
            ("3", Code::Digit3),
            ("4", Code::Digit4),
            ("5", Code::Digit5),
            ("6", Code::Digit6),
            ("7", Code::Digit7),
            ("8", Code::Digit8),
            ("9", Code::Digit9),
        ];
        for (token, code) in digits {
            assert_hotkey(
                parse_hotkey(&format!("Ctrl+{token}")),
                Modifiers::CONTROL,
                code,
            );
        }
        let function_keys = [
            "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
        ];
        for token in function_keys {
            let expected = match token {
                "F1" => Code::F1,
                "F2" => Code::F2,
                "F3" => Code::F3,
                "F4" => Code::F4,
                "F5" => Code::F5,
                "F6" => Code::F6,
                "F7" => Code::F7,
                "F8" => Code::F8,
                "F9" => Code::F9,
                "F10" => Code::F10,
                "F11" => Code::F11,
                "F12" => Code::F12,
                _ => unreachable!(),
            };
            assert_hotkey(
                parse_hotkey(&format!("Ctrl+{token}")),
                Modifiers::CONTROL,
                expected,
            );
        }
        let named = [
            ("Space", Code::Space),
            ("Enter", Code::Enter),
            ("Return", Code::Enter),
            ("Tab", Code::Tab),
        ];
        for (token, code) in named {
            assert_hotkey(parse_hotkey(&format!("Alt+{token}")), Modifiers::ALT, code);
        }
        assert_hotkey(parse_hotkey("F12"), Modifiers::empty(), Code::F12);
    }

    #[test]
    fn parses_navigation_keys_and_extended_function_keys() {
        assert_hotkey(
            parse_hotkey("Ctrl+ArrowUp"),
            Modifiers::CONTROL,
            Code::ArrowUp,
        );
        assert_hotkey(parse_hotkey("Alt+Delete"), Modifiers::ALT, Code::Delete);
        assert_hotkey(
            parse_hotkey("Ctrl+Escape"),
            Modifiers::CONTROL,
            Code::Escape,
        );
        assert_hotkey(parse_hotkey("F24"), Modifiers::empty(), Code::F24);
        assert_hotkey(
            parse_hotkey("Ctrl+PageDown"),
            Modifiers::CONTROL,
            Code::PageDown,
        );
    }

    #[test]
    fn modifiers_and_codes_are_case_insensitive() {
        assert_hotkey(
            parse_hotkey("CONTROL+aLt+T"),
            Modifiers::CONTROL | Modifiers::ALT,
            Code::KeyT,
        );
        assert_hotkey(parse_hotkey("sHiFt+f12"), Modifiers::SHIFT, Code::F12);
        assert_hotkey(parse_hotkey("SUPER+space"), Modifiers::SUPER, Code::Space);
        assert_hotkey(parse_hotkey("Win+return"), Modifiers::SUPER, Code::Enter);
        assert_hotkey(parse_hotkey("CMD+tab"), Modifiers::SUPER, Code::Tab);
    }

    #[test]
    fn allows_key_before_modifiers_and_repeated_modifiers() {
        assert_hotkey(
            parse_hotkey("T+Ctrl+Alt"),
            Modifiers::CONTROL | Modifiers::ALT,
            Code::KeyT,
        );
        assert_hotkey(
            parse_hotkey("Alt+t+Ctrl"),
            Modifiers::CONTROL | Modifiers::ALT,
            Code::KeyT,
        );
        assert_hotkey(
            parse_hotkey("Ctrl+Ctrl+Alt+T"),
            Modifiers::CONTROL | Modifiers::ALT,
            Code::KeyT,
        );
    }

    #[test]
    fn ignores_whitespace_and_empty_segments() {
        assert_hotkey(
            parse_hotkey("  Ctrl + Alt + T  "),
            Modifiers::CONTROL | Modifiers::ALT,
            Code::KeyT,
        );
        assert_hotkey(
            parse_hotkey("+Ctrl++Alt++T+"),
            Modifiers::CONTROL | Modifiers::ALT,
            Code::KeyT,
        );
        assert_hotkey(
            parse_hotkey("\tCtrl +\t Alt + T\n"),
            Modifiers::CONTROL | Modifiers::ALT,
            Code::KeyT,
        );
        assert!(parse_hotkey("   ").is_none());
        assert!(parse_hotkey("+").is_none());
        assert!(parse_hotkey("+++").is_none());
    }

    #[test]
    fn rejects_duplicate_or_extra_key_tokens() {
        assert!(parse_hotkey("Ctrl+T+T").is_none());
        assert!(parse_hotkey("T+Ctrl+T").is_none());
        assert!(parse_hotkey("Ctrl+1+2").is_none());
        assert!(parse_hotkey("Ctrl+Alt+T+Unknown").is_none());
    }

    #[test]
    fn rejects_unknown_tokens_anywhere() {
        assert!(parse_hotkey("Bogus").is_none());
        assert!(parse_hotkey("Bogus+Ctrl").is_none());
        assert!(parse_hotkey("Ctrl+Alt+Unknown").is_none());
        assert!(parse_hotkey("Ctrl+Unknown+T").is_none());
        assert!(parse_hotkey("Unknown+Ctrl+Alt+T").is_none());
        assert!(parse_hotkey("Ctrl+T+Unknown").is_none());
    }

    #[test]
    fn bare_letters_digits_and_named_keys_are_rejected() {
        for bare in ["T", "0", "Space", "Enter", "Tab"] {
            assert!(parse_hotkey(bare).is_none(), "bare {bare} should fail");
        }
        assert_hotkey(parse_hotkey("F1"), Modifiers::empty(), Code::F1);
        assert_hotkey(parse_hotkey("F12"), Modifiers::empty(), Code::F12);
    }

    #[test]
    fn segment_distance_handles_endpoints_and_projection() {
        // Horizontal segment (0,0)-(10,0).
        assert_close(segment_distance(9.0, 0.0, 0.0, 0.0, 10.0, 0.0), 0.0);
        assert_close(segment_distance(0.0, 0.0, 0.0, 0.0, 10.0, 0.0), 0.0);
        assert_close(segment_distance(10.0, 0.0, 0.0, 0.0, 10.0, 0.0), 0.0);
        assert_close(segment_distance(5.0, 0.0, 0.0, 0.0, 10.0, 0.0), 0.0);
        assert_close(segment_distance(2.5, 0.0, 0.0, 0.0, 10.0, 0.0), 0.0);
        assert_close(segment_distance(5.0, 3.0, 0.0, 0.0, 10.0, 0.0), 3.0);
        assert_close(segment_distance(5.0, -4.0, 0.0, 0.0, 10.0, 0.0), 4.0);
        // Points beyond endpoints use the nearest endpoint.
        assert_close(segment_distance(-3.0, 4.0, 0.0, 0.0, 10.0, 0.0), 5.0);
        assert_close(segment_distance(13.0, 4.0, 0.0, 0.0, 10.0, 0.0), 5.0);
        assert_close(segment_distance(0.0, 3.0, 0.0, 0.0, 10.0, 0.0), 3.0);
        assert_close(segment_distance(10.0, -4.0, 0.0, 0.0, 10.0, 0.0), 4.0);
    }

    #[test]
    fn segment_distance_handles_diagonal_and_zero_length_segments() {
        // Diagonal segment (0,0)-(3,4), length 5.
        assert_close(segment_distance(1.5, 2.0, 0.0, 0.0, 3.0, 4.0), 0.0);
        assert_close(segment_distance(6.0, 8.0, 0.0, 0.0, 3.0, 4.0), 5.0);
        assert_close(segment_distance(-3.0, -4.0, 0.0, 0.0, 3.0, 4.0), 5.0);
        // Zero-length segment behaves like a point.
        assert_close(segment_distance(5.0, 5.0, 5.0, 5.0, 5.0, 5.0), 0.0);
        assert_close(segment_distance(8.0, 9.0, 5.0, 5.0, 5.0, 5.0), 5.0);
        assert_close(segment_distance(2.0, 5.0, 5.0, 5.0, 5.0, 5.0), 3.0);
        // Near-zero-length segments are treated as points too.
        assert_close(segment_distance(3.0, 4.0, 0.0, 0.0, 0.000001, 0.0), 5.0);
    }

    #[test]
    fn check_pixel_matches_icon_strokes() {
        assert!(check_pixel(8.0, 16.0));
        assert!(check_pixel(11.0, 19.0));
        assert!(check_pixel(14.0, 22.0));
        assert!(check_pixel(19.0, 16.5));
        assert!(check_pixel(24.0, 11.0));
        assert!(check_pixel(9.0, 17.0));
        assert!(!check_pixel(0.0, 0.0));
        assert!(!check_pixel(10.0, 10.0));
        assert!(!check_pixel(3.0, 16.0));
        assert!(!check_pixel(31.0, 31.0));
    }
}
