use crate::domain::models::{Backdrop, Settings, ThemePreset};
use gpui::{Hsla, WindowBackgroundAppearance, rgb, rgba};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    #[allow(dead_code)]
    pub mica: bool,
    pub app_bg: Hsla,
    pub card: Hsla,
    pub card_hover: Hsla,
    pub card_active: Hsla,
    pub elevated: Hsla,
    #[allow(dead_code)]
    pub input: Hsla,
    pub border_subtle: Hsla,
    pub border_strong: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_tertiary: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_text: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
    pub scrollbar_thumb: Hsla,
}

/// Native window background appearance for the selected backdrop and opacity.
pub fn window_background_appearance(backdrop: Backdrop, opacity: u8) -> WindowBackgroundAppearance {
    match backdrop {
        Backdrop::Mica => WindowBackgroundAppearance::MicaBackdrop,
        Backdrop::Acrylic => WindowBackgroundAppearance::Blurred,
        Backdrop::Solid if opacity < 100 => WindowBackgroundAppearance::Transparent,
        Backdrop::Solid => WindowBackgroundAppearance::Opaque,
    }
}

impl Palette {
    #[cfg(test)]
    pub fn new(dark: bool, mica: bool, accent_setting: &str) -> Self {
        Self::custom(dark, mica, accent_setting, ThemePreset::Default, 100)
    }

    pub fn from_settings(dark: bool, settings: &Settings) -> Self {
        Self::custom(
            dark,
            settings.backdrop != Backdrop::Solid,
            settings.accent_for(dark),
            settings.theme_preset,
            settings.background_opacity,
        )
    }

    pub fn custom(
        dark: bool,
        translucent: bool,
        accent_setting: &str,
        preset: ThemePreset,
        opacity: u8,
    ) -> Self {
        let (accent, accent_hover, accent_text) = accent_colors(dark, accent_setting);
        let factor = opacity.clamp(50, 100) as f32 / 100.0;
        let mut palette = if preset == ThemePreset::Default {
            match (dark, translucent) {
                (true, true) => Self {
                    dark,
                    mica: translucent,
                    app_bg: rgba(0x202020b8).into(),
                    card: rgba(0xffffff0d).into(),
                    card_hover: rgba(0xffffff15).into(),
                    card_active: rgba(0xffffff08).into(),
                    elevated: rgb(0x2c2c2c).into(),
                    input: rgba(0xffffff0d).into(),
                    border_subtle: rgba(0xffffff14).into(),
                    border_strong: rgba(0xffffff29).into(),
                    text_primary: rgb(0xffffff).into(),
                    text_secondary: rgba(0xffffffc2).into(),
                    text_tertiary: rgba(0xffffff8c).into(),
                    accent,
                    accent_hover,
                    accent_text,
                    danger: rgb(0xff99a4).into(),
                    danger_bg: rgba(0xff99a424).into(),
                    scrollbar_thumb: rgba(0xffffff47).into(),
                },
                (true, false) => Self {
                    dark,
                    mica: translucent,
                    app_bg: rgb(0x202020).into(),
                    card: rgb(0x2b2b2b).into(),
                    card_hover: rgb(0x323232).into(),
                    card_active: rgb(0x272727).into(),
                    elevated: rgb(0x2c2c2c).into(),
                    input: rgb(0x2b2b2b).into(),
                    border_subtle: rgba(0xffffff13).into(),
                    border_strong: rgba(0xffffff24).into(),
                    text_primary: rgb(0xffffff).into(),
                    text_secondary: rgb(0xcfcfcf).into(),
                    text_tertiary: rgb(0x8a8a8a).into(),
                    accent,
                    accent_hover,
                    accent_text,
                    danger: rgb(0xff99a4).into(),
                    danger_bg: rgba(0xff99a424).into(),
                    scrollbar_thumb: rgba(0xffffff38).into(),
                },
                (false, true) => Self {
                    dark,
                    mica: translucent,
                    app_bg: rgba(0xf3f3f3c7).into(),
                    card: rgba(0xffffffb3).into(),
                    card_hover: rgba(0xffffffe6).into(),
                    card_active: rgba(0xffffff80).into(),
                    elevated: rgb(0xffffff).into(),
                    input: rgba(0xffffffb3).into(),
                    border_subtle: rgba(0x00000012).into(),
                    border_strong: rgba(0x00000026).into(),
                    text_primary: rgb(0x1a1a1a).into(),
                    text_secondary: rgba(0x0000009e).into(),
                    text_tertiary: rgba(0x0000008c).into(),
                    accent,
                    accent_hover,
                    accent_text,
                    danger: rgb(0xc42b1c).into(),
                    danger_bg: rgba(0xc42b1c1a).into(),
                    scrollbar_thumb: rgba(0x00000047).into(),
                },
                (false, false) => Self {
                    dark,
                    mica: translucent,
                    app_bg: rgb(0xf3f3f3).into(),
                    card: rgb(0xfbfbfb).into(),
                    card_hover: rgb(0xf5f5f5).into(),
                    card_active: rgb(0xefefef).into(),
                    elevated: rgb(0xffffff).into(),
                    input: rgb(0xfbfbfb).into(),
                    border_subtle: rgba(0x0000000f).into(),
                    border_strong: rgba(0x00000024).into(),
                    text_primary: rgb(0x1a1a1a).into(),
                    text_secondary: rgb(0x5c5c5c).into(),
                    text_tertiary: rgb(0x6b6b6b).into(),
                    accent,
                    accent_hover,
                    accent_text,
                    danger: rgb(0xc42b1c).into(),
                    danger_bg: rgba(0xc42b1c1a).into(),
                    scrollbar_thumb: rgba(0x0000003d).into(),
                },
            }
        } else {
            let (
                app_bg_rgb,
                card_rgb,
                card_hover_rgb,
                card_active_rgb,
                elevated_rgb,
                text_primary_rgb,
                text_secondary_rgb,
                text_tertiary_rgb,
            ) = match (preset, dark) {
                (ThemePreset::Nord, true) => (
                    0x242a33, 0x2e3642, 0x363f4d, 0x2a313c, 0x333c4a, 0xffffff, 0xc8d0dc, 0x8e9aab,
                ),
                (ThemePreset::Nord, false) => (
                    0xe9edf2, 0xf7f9fb, 0xeef2f7, 0xe4e9f0, 0xffffff, 0x1c2430, 0x4f5b6b, 0x667384,
                ),
                (ThemePreset::Warm, true) => (
                    0x241f1c, 0x302923, 0x3a322b, 0x2b2520, 0x39302a, 0xfaf3ec, 0xd3c6b9, 0x9c8d7f,
                ),
                (ThemePreset::Warm, false) => (
                    0xf4efe7, 0xfffbf4, 0xf5eee3, 0xece4d9, 0xfffdf9, 0x2a221b, 0x62564b, 0x7b6d60,
                ),
                (ThemePreset::Contrast, true) => (
                    0x000000, 0x111111, 0x1c1c1c, 0x0a0a0a, 0x161616, 0xffffff, 0xe6e6e6, 0xb8b8b8,
                ),
                (ThemePreset::Contrast, false) => (
                    0xffffff, 0xffffff, 0xf0f0f0, 0xe6e6e6, 0xffffff, 0x000000, 0x262626, 0x404040,
                ),
                _ => (
                    0x202020, 0x2b2b2b, 0x323232, 0x272727, 0x2c2c2c, 0xffffff, 0xcfcfcf, 0x8a8a8a,
                ),
            };
            let (
                app_bg,
                card,
                card_hover,
                card_active,
                elevated,
                input,
                border_subtle,
                border_strong,
                text_primary,
                text_secondary,
                text_tertiary,
                danger,
                danger_bg,
                scrollbar_thumb,
            ) = if translucent {
                if dark {
                    (
                        rgba((app_bg_rgb << 8) | 0xb8).into(),
                        rgba(0xffffff0d).into(),
                        rgba(0xffffff15).into(),
                        rgba(0xffffff08).into(),
                        rgb(elevated_rgb).into(),
                        rgba(0xffffff0d).into(),
                        rgba(0xffffff14).into(),
                        rgba(0xffffff29).into(),
                        rgb(text_primary_rgb).into(),
                        rgba(0xffffffc2).into(),
                        rgba(0xffffff8c).into(),
                        rgb(0xff99a4).into(),
                        rgba(0xff99a424).into(),
                        rgba(0xffffff47).into(),
                    )
                } else {
                    (
                        rgba((app_bg_rgb << 8) | 0xc7).into(),
                        rgba(0xffffffb3).into(),
                        rgba(0xffffffe6).into(),
                        rgba(0xffffff80).into(),
                        rgb(elevated_rgb).into(),
                        rgba(0xffffffb3).into(),
                        rgba(0x00000012).into(),
                        rgba(0x00000026).into(),
                        rgb(text_primary_rgb).into(),
                        rgba(0x0000009e).into(),
                        rgba(0x0000008c).into(),
                        rgb(0xc42b1c).into(),
                        rgba(0xc42b1c1a).into(),
                        rgba(0x00000047).into(),
                    )
                }
            } else if dark {
                (
                    rgb(app_bg_rgb).into(),
                    rgb(card_rgb).into(),
                    rgb(card_hover_rgb).into(),
                    rgb(card_active_rgb).into(),
                    rgb(elevated_rgb).into(),
                    rgb(card_rgb).into(),
                    rgba(0xffffff13).into(),
                    rgba(0xffffff24).into(),
                    rgb(text_primary_rgb).into(),
                    rgb(text_secondary_rgb).into(),
                    rgb(text_tertiary_rgb).into(),
                    rgb(0xff99a4).into(),
                    rgba(0xff99a424).into(),
                    rgba(0xffffff38).into(),
                )
            } else {
                (
                    rgb(app_bg_rgb).into(),
                    rgb(card_rgb).into(),
                    rgb(card_hover_rgb).into(),
                    rgb(card_active_rgb).into(),
                    rgb(elevated_rgb).into(),
                    rgb(card_rgb).into(),
                    rgba(0x0000000f).into(),
                    rgba(0x00000024).into(),
                    rgb(text_primary_rgb).into(),
                    rgb(text_secondary_rgb).into(),
                    rgb(text_tertiary_rgb).into(),
                    rgb(0xc42b1c).into(),
                    rgba(0xc42b1c1a).into(),
                    rgba(0x0000003d).into(),
                )
            };
            Self {
                dark,
                mica: translucent,
                app_bg,
                card,
                card_hover,
                card_active,
                elevated,
                input,
                border_subtle,
                border_strong,
                text_primary,
                text_secondary,
                text_tertiary,
                accent,
                accent_hover,
                accent_text,
                danger,
                danger_bg,
                scrollbar_thumb,
            }
        };
        if factor < 0.999 {
            for color in [
                &mut palette.app_bg,
                &mut palette.card,
                &mut palette.card_hover,
                &mut palette.card_active,
                &mut palette.input,
            ] {
                color.a = (color.a * factor).clamp(0.0, 1.0);
            }
        }
        palette
    }

    pub fn tag_color(&self, name: &str) -> Hsla {
        if self.dark {
            match name {
                "blue" => rgb(0x60cdff).into(),
                "green" => rgb(0x6ccb5f).into(),
                "amber" => rgb(0xf7d64a).into(),
                "rose" => rgb(0xff99a4).into(),
                "violet" => rgb(0xb99cff).into(),
                "teal" => rgb(0x4dd6c1).into(),
                "orange" => rgb(0xffb86b).into(),
                "gray" => rgb(0xa0a0a0).into(),
                _ => rgb(0x60cdff).into(),
            }
        } else {
            match name {
                "blue" => rgb(0x0067c0).into(),
                "green" => rgb(0x107c10).into(),
                "amber" => rgb(0x9d5d00).into(),
                "rose" => rgb(0xc42b1c).into(),
                "violet" => rgb(0x6b4eaa).into(),
                "teal" => rgb(0x00786a).into(),
                "orange" => rgb(0xc05600).into(),
                "gray" => rgb(0x5c5c5c).into(),
                _ => rgb(0x0067c0).into(),
            }
        }
    }
}

/// Effective accent color after readability correction for the current theme.
pub fn effective_accent_rgb(dark: bool, setting: &str) -> u32 {
    let fallback = if dark { 0x60cdff } else { 0x0067c0 };
    let raw = parse_hex(setting).unwrap_or(fallback);
    if dark {
        ensure_dark_accent_contrast(raw)
    } else {
        ensure_light_accent_contrast(raw)
    }
}

fn accent_colors(dark: bool, setting: &str) -> (Hsla, Hsla, Hsla) {
    let value = effective_accent_rgb(dark, setting);
    let hover = lighten(value, 0.12);
    (
        rgb(value).into(),
        rgb(hover).into(),
        accent_foreground(value),
    )
}

fn srgb_luminance(value: u32) -> f32 {
    let (r, g, b) = split(value);
    let channel = |c: u8| {
        let normalized = c as f32 / 255.0;
        if normalized <= 0.04045 {
            normalized / 12.92
        } else {
            ((normalized + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

fn contrast_on_white(value: u32) -> f32 {
    1.05 / (srgb_luminance(value) + 0.05)
}

fn scale_rgb(value: u32, factor: f32) -> u32 {
    let (r, g, b) = split(value);
    let channel = |c: u8| ((c as f32 * factor).round().clamp(0.0, 255.0)) as u32;
    (channel(r) << 16) | (channel(g) << 8) | channel(b)
}

/// Light-theme accent colors are also used as text, lines and focus borders, so
/// bright presets are darkened until they reach readable contrast on white.
fn ensure_light_accent_contrast(value: u32) -> u32 {
    const TARGET: f32 = 4.6;
    if contrast_on_white(value) >= TARGET {
        return value;
    }
    let mut low = 0.0f32;
    let mut high = 1.0f32;
    let mut best = scale_rgb(value, 0.0);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        let candidate = scale_rgb(value, mid);
        if contrast_on_white(candidate) >= TARGET {
            best = candidate;
            low = mid;
        } else {
            high = mid;
        }
    }
    best
}

fn contrast_on_dark_surface(value: u32) -> f32 {
    const DARK_SURFACE: u32 = 0x202020;
    (srgb_luminance(value) + 0.05) / (srgb_luminance(DARK_SURFACE) + 0.05)
}

/// Dark-theme accents are used as text and lines too; lighten very dark custom
/// colors until they stay readable on the dark surface.
fn ensure_dark_accent_contrast(value: u32) -> u32 {
    const TARGET: f32 = 4.6;
    if contrast_on_dark_surface(value) >= TARGET {
        return value;
    }
    let mut low = 0.0f32;
    let mut high = 1.0f32;
    let mut best = lighten(value, 1.0);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        let candidate = lighten(value, mid);
        if contrast_on_dark_surface(candidate) >= TARGET {
            best = candidate;
            high = mid;
        } else {
            low = mid;
        }
    }
    best
}

/// Black or white, whichever reads better on the supplied accent, using
/// the sRGB luminance threshold (0.179).
pub fn accent_foreground(value: u32) -> Hsla {
    let (r, g, b) = split(value);
    let channel = |c: u8| {
        let normalized = c as f32 / 255.0;
        if normalized <= 0.04045 {
            normalized / 12.92
        } else {
            ((normalized + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
    if luminance > 0.179 {
        rgb(0x000000).into()
    } else {
        rgb(0xffffff).into()
    }
}

fn parse_hex(value: &str) -> Option<u32> {
    let value = value.trim().strip_prefix('#')?;
    if value.len() != 6 {
        return None;
    }
    u32::from_str_radix(value, 16).ok()
}

fn split(value: u32) -> (u8, u8, u8) {
    (
        ((value >> 16) & 0xff) as u8,
        ((value >> 8) & 0xff) as u8,
        (value & 0xff) as u8,
    )
}

fn lighten(value: u32, amount: f32) -> u32 {
    let (r, g, b) = split(value);
    let channel = |c: u8| (c as f32 + (255.0 - c as f32) * amount).round() as u32;
    (channel(r) << 16) | (channel(g) << 8) | channel(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(value: u32) -> Hsla {
        rgb(value).into()
    }

    fn color_rgba(value: u32) -> Hsla {
        rgba(value).into()
    }

    #[test]
    fn palette_defaults_accent_and_accent_text_by_theme() {
        for mica in [true, false] {
            let dark = Palette::new(true, mica, "");
            assert!(dark.dark);
            assert_eq!(dark.mica, mica);
            assert_eq!(dark.accent, color(0x60cdff));
            assert_eq!(dark.accent_hover, color(0x73d3ff));
            assert_eq!(dark.accent_text, color(0x000000));

            let light = Palette::new(false, mica, "");
            assert!(!light.dark);
            assert_eq!(light.mica, mica);
            assert_eq!(light.accent, color(0x0067c0));
            assert_eq!(light.accent_hover, color(0x1f79c8));
            assert_eq!(light.accent_text, color(0xffffff));
        }
    }

    #[test]
    fn palette_material_variants_set_expected_backgrounds_and_colors() {
        let dark_mica = Palette::new(true, true, "");
        let dark_solid = Palette::new(true, false, "");
        let light_mica = Palette::new(false, true, "");
        let light_solid = Palette::new(false, false, "");

        assert_eq!(dark_mica.app_bg, color_rgba(0x202020b8));
        assert_eq!(dark_mica.card, color_rgba(0xffffff0d));
        assert_eq!(dark_mica.text_primary, color(0xffffff));
        assert_eq!(dark_mica.text_secondary, color_rgba(0xffffffc2));
        assert_eq!(dark_mica.danger, color(0xff99a4));
        assert_eq!(dark_mica.danger_bg, color_rgba(0xff99a424));

        assert_eq!(dark_solid.app_bg, color(0x202020));
        assert_eq!(dark_solid.card, color(0x2b2b2b));
        assert_eq!(dark_solid.text_primary, color(0xffffff));
        assert_eq!(dark_solid.text_secondary, color(0xcfcfcf));
        assert_eq!(dark_solid.danger, color(0xff99a4));

        assert_eq!(light_mica.app_bg, color_rgba(0xf3f3f3c7));
        assert_eq!(light_mica.card, color_rgba(0xffffffb3));
        assert_eq!(light_mica.text_primary, color(0x1a1a1a));
        assert_eq!(light_mica.danger, color(0xc42b1c));

        assert_eq!(light_solid.app_bg, color(0xf3f3f3));
        assert_eq!(light_solid.card, color(0xfbfbfb));
        assert_eq!(light_solid.text_primary, color(0x1a1a1a));
        assert_eq!(light_solid.text_secondary, color(0x5c5c5c));
        assert_eq!(light_solid.danger, color(0xc42b1c));

        assert_ne!(dark_mica.app_bg, dark_solid.app_bg);
        assert_ne!(light_mica.app_bg, light_solid.app_bg);
        assert_ne!(dark_solid.app_bg, light_solid.app_bg);
        assert_ne!(dark_solid.text_primary, light_solid.text_primary);
    }

    #[test]
    fn custom_accent_is_parsed_case_insensitively_and_lightened() {
        let dark = Palette::new(true, false, " #4cC2fF ");
        assert_eq!(dark.accent, color(0x4cc2ff));
        assert_eq!(dark.accent_hover, color(0x61c9ff));
        assert_eq!(dark.accent_text, color(0x000000));

        let light = Palette::new(false, true, "#00FF80");
        let adjusted = ensure_light_accent_contrast(0x00ff80);
        assert_ne!(adjusted, 0x00ff80);
        assert!(contrast_on_white(adjusted) >= 4.5);
        assert_eq!(light.accent, color(adjusted));
        assert_eq!(light.accent_hover, color(lighten(adjusted, 0.12)));
        assert_eq!(light.accent_text, accent_foreground(adjusted));
    }

    #[test]
    fn light_accent_presets_reach_readable_contrast() {
        for preset in [0x4cc2ff, 0x4dd6c1, 0x6ccb5f, 0xf7d64a, 0xff99a4, 0xb99cff] {
            let adjusted = ensure_light_accent_contrast(preset);
            assert!(
                contrast_on_white(adjusted) >= 4.5,
                "preset {preset:#08x} adjusted to {adjusted:#08x} has contrast {}",
                contrast_on_white(adjusted)
            );
            let palette = Palette::new(false, false, format!("#{preset:06x}").as_str());
            assert_eq!(palette.accent, color(adjusted));
            assert_eq!(palette.accent_text, accent_foreground(adjusted));
        }
        assert_eq!(ensure_light_accent_contrast(0x0067c0), 0x0067c0);
    }

    #[test]
    fn accent_text_uses_luminance_threshold() {
        assert_eq!(accent_foreground(0xffffff), color(0x000000));
        assert_eq!(accent_foreground(0x000000), color(0xffffff));
        assert_eq!(accent_foreground(0xff0000), color(0x000000));
        assert_eq!(accent_foreground(0x0000ff), color(0xffffff));
        assert_eq!(accent_foreground(0x00ff80), color(0x000000));
        assert_eq!(accent_foreground(0x0067c0), color(0xffffff));
        assert_eq!(accent_foreground(0x60cdff), color(0x000000));
    }

    #[test]
    fn invalid_or_missing_accent_falls_back_to_theme_default() {
        for setting in [
            "", "   ", "4cc2ff", "#fff", "#GGGGGG", "#1234567", "blue", "#12 345", "0x4cc2ff",
        ] {
            assert_eq!(
                Palette::new(true, false, setting).accent,
                color(0x60cdff),
                "dark fallback for {setting:?}"
            );
            assert_eq!(
                Palette::new(false, true, setting).accent,
                color(0x0067c0),
                "light fallback for {setting:?}"
            );
        }
        assert_eq!(
            Palette::new(true, false, "\t#00ff80\n").accent,
            color(0x00ff80)
        );
    }

    #[test]
    fn theme_presets_change_surfaces_and_opacity_scales_background_alpha() {
        let default_dark = Palette::custom(true, false, "", ThemePreset::Default, 100);
        for preset in [ThemePreset::Nord, ThemePreset::Warm, ThemePreset::Contrast] {
            let palette = Palette::custom(true, false, "", preset, 100);
            assert_ne!(
                palette.app_bg, default_dark.app_bg,
                "{preset:?} dark app_bg"
            );
            assert_ne!(palette.card, default_dark.card, "{preset:?} dark card");
            let light = Palette::custom(false, false, "", preset, 100);
            let default_light = Palette::custom(false, false, "", ThemePreset::Default, 100);
            assert_ne!(
                light.app_bg, default_light.app_bg,
                "{preset:?} light app_bg"
            );
        }
        let opaque = Palette::custom(true, false, "", ThemePreset::Default, 100);
        let translucent = Palette::custom(true, false, "", ThemePreset::Default, 50);
        assert!((opaque.app_bg.a - 1.0).abs() < 1e-4);
        assert!((translucent.app_bg.a - 0.5).abs() < 0.02);
        assert!((translucent.card.a - 0.5).abs() < 0.02);
        assert_eq!(translucent.elevated, opaque.elevated);
    }

    #[test]
    fn window_background_appearance_matches_backdrop_and_opacity() {
        use gpui::WindowBackgroundAppearance;
        assert_eq!(
            window_background_appearance(Backdrop::Mica, 100),
            WindowBackgroundAppearance::MicaBackdrop
        );
        assert_eq!(
            window_background_appearance(Backdrop::Acrylic, 100),
            WindowBackgroundAppearance::Blurred
        );
        assert_eq!(
            window_background_appearance(Backdrop::Solid, 100),
            WindowBackgroundAppearance::Opaque
        );
        assert_eq!(
            window_background_appearance(Backdrop::Solid, 80),
            WindowBackgroundAppearance::Transparent
        );
    }

    #[test]
    fn separate_accent_setting_selects_light_override_only_when_enabled() {
        let mut settings = Settings {
            accent_color: "#112233".to_string(),
            accent_color_light: "#445566".to_string(),
            ..Settings::default()
        };
        assert_eq!(settings.accent_for(true), "#112233");
        assert_eq!(settings.accent_for(false), "#112233");
        settings.separate_accents = true;
        assert_eq!(settings.accent_for(true), "#112233");
        assert_eq!(settings.accent_for(false), "#445566");
    }

    #[test]
    fn tag_colors_match_palette_and_fall_back_for_unknown_names() {
        let dark = Palette::new(true, false, "");
        let light = Palette::new(false, false, "");
        let names = [
            ("blue", 0x60cdff, 0x0067c0),
            ("green", 0x6ccb5f, 0x107c10),
            ("amber", 0xf7d64a, 0x9d5d00),
            ("rose", 0xff99a4, 0xc42b1c),
            ("violet", 0xb99cff, 0x6b4eaa),
            ("teal", 0x4dd6c1, 0x00786a),
            ("orange", 0xffb86b, 0xc05600),
            ("gray", 0xa0a0a0, 0x5c5c5c),
        ];
        for (name, dark_hex, light_hex) in names {
            assert_eq!(dark.tag_color(name), color(dark_hex), "dark tag {name}");
            assert_eq!(light.tag_color(name), color(light_hex), "light tag {name}");
            assert_ne!(
                dark.tag_color(name),
                light.tag_color(name),
                "tag {name} should differ between themes"
            );
        }
        for unknown in ["", "unknown", "Green", "GREEN"] {
            assert_eq!(dark.tag_color(unknown), color(0x60cdff));
            assert_eq!(light.tag_color(unknown), color(0x0067c0));
            assert_ne!(dark.tag_color(unknown), light.tag_color(unknown));
        }
    }

    #[test]
    fn parse_hex_accepts_only_six_digit_prefixed_hex() {
        assert_eq!(parse_hex("#000000"), Some(0x000000));
        assert_eq!(parse_hex("#ffffff"), Some(0xffffff));
        assert_eq!(parse_hex("#FFFFFF"), Some(0xffffff));
        assert_eq!(parse_hex("#aBcDeF"), Some(0xabcdef));
        assert_eq!(parse_hex("  #4CC2FF\t"), Some(0x4cc2ff));
        for invalid in [
            "", "   ", "#", "#fff", "#1234567", "4cc2ff", "##ffffff", "#gggggg", "#12345g",
            "0x4cc2ff", "#12 345",
        ] {
            assert_eq!(parse_hex(invalid), None, "should reject {invalid:?}");
        }
    }

    #[test]
    fn split_extracts_rgb_channels() {
        assert_eq!(split(0x000000), (0, 0, 0));
        assert_eq!(split(0xffffff), (255, 255, 255));
        assert_eq!(split(0x123456), (0x12, 0x34, 0x56));
        assert_eq!(split(0xff00ff), (255, 0, 255));
        assert_eq!(split(0x00ff00), (0, 255, 0));
        assert_eq!(split(0x01123456), (0x12, 0x34, 0x56));
    }

    #[test]
    fn lighten_moves_channels_toward_white_with_rounding() {
        assert_eq!(lighten(0x123456, 0.0), 0x123456);
        assert_eq!(lighten(0x000000, 0.0), 0x000000);
        assert_eq!(lighten(0xffffff, 0.5), 0xffffff);
        assert_eq!(lighten(0x000000, 1.0), 0xffffff);
        assert_eq!(lighten(0x000000, 0.5), 0x808080);
        assert_eq!(lighten(0x000000, 0.12), 0x1f1f1f);
        assert_eq!(lighten(0x60cdff, 0.12), 0x73d3ff);
        assert_eq!(lighten(0x0067c0, 0.12), 0x1f79c8);
        assert_eq!(lighten(0x0000ff, 0.5), 0x8080ff);
    }
}
