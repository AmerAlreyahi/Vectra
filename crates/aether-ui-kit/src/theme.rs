//! Six solid matte themes matching the locked v9 prototype (zero glassmorphism).

use iced::{Color, Font};

/// Built-in matte theme presets (domain-agnostic).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatteThemeKind {
    #[default]
    Obsidian,
    CaLight,
    Graphite,
    Nordic,
    Emerald,
    Amber,
}

impl MatteThemeKind {
    pub const ALL: [Self; 6] = [
        Self::Obsidian,
        Self::CaLight,
        Self::Graphite,
        Self::Nordic,
        Self::Emerald,
        Self::Amber,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Obsidian => "Obsidian Dark",
            Self::CaLight => "Studio Light",
            Self::Graphite => "Graphite Neutral",
            Self::Nordic => "Nordic Slate",
            Self::Emerald => "Midnight Emerald",
            Self::Amber => "Amber Studio",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Obsidian => "Deep matte slate + Cobalt Blue",
            Self::CaLight => "Crisp studio light + Royal Blue",
            Self::Graphite => "Pure carbon zinc + Sky Cyan",
            Self::Nordic => "Arctic blue-gray + Frost Blue",
            Self::Emerald => "Deep forest charcoal + Emerald",
            Self::Amber => "Warm dark graphite + Pro Amber",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Obsidian => Self::CaLight,
            Self::CaLight => Self::Graphite,
            Self::Graphite => Self::Nordic,
            Self::Nordic => Self::Emerald,
            Self::Emerald => Self::Amber,
            Self::Amber => Self::Obsidian,
        }
    }

    pub const fn tokens(self) -> PaletteTokens {
        match self {
            Self::Obsidian => PaletteTokens {
                bg_frame: rgb(0x0D, 0x10, 0x15),
                bg_canvas: rgb(0x12, 0x16, 0x1E),
                bg_card: rgb(0x17, 0x1C, 0x26),
                bg_card_subtle: rgb(0x1B, 0x21, 0x2D),
                bg_input: rgb(0x10, 0x14, 0x1C),
                bg_hover: rgba(0xFF, 0xFF, 0xFF, 0.055),
                bg_active_nav: rgba(0xFF, 0xFF, 0xFF, 0.08),
                bg_active_row: rgba(0x3B, 0x82, 0xF6, 0.14),
                border_canvas: rgba(0xFF, 0xFF, 0xFF, 0.065),
                border_card: rgba(0xFF, 0xFF, 0xFF, 0.075),
                border_subtle: rgba(0xFF, 0xFF, 0xFF, 0.055),
                border_input: rgba(0xFF, 0xFF, 0xFF, 0.10),
                text_primary: rgb(0xF1, 0xF5, 0xF9),
                text_secondary: rgb(0x94, 0xA3, 0xB8),
                text_muted: rgb(0x8E, 0x9D, 0xB5),
                accent: rgb(0x3B, 0x82, 0xF6),
                accent_solid: rgb(0x25, 0x63, 0xEB),
                accent_hover: rgb(0x1D, 0x4E, 0xD8),
                accent_fg: Color::WHITE,
                accent_soft: rgba(0x3B, 0x82, 0xF6, 0.16),
                accent_text: rgb(0x60, 0xA5, 0xFA),
                close_hover_bg: rgb(0xC4, 0x2B, 0x1C),
                success_bg: rgba(0x22, 0xC5, 0x5E, 0.14),
                success_text: rgb(0x4A, 0xDE, 0x80),
                success_dot: rgb(0x22, 0xC5, 0x5E),
                danger_bg: rgba(0xEF, 0x44, 0x44, 0.13),
                danger_text: rgb(0xF8, 0x71, 0x71),
                warn_text: rgb(0xFB, 0xBF, 0x24),
                pill_bg: rgba(0xFF, 0xFF, 0xFF, 0.075),
                is_dark: true,
            },
            Self::CaLight => PaletteTokens {
                bg_frame: rgb(0xF3, 0xF5, 0xF8),
                bg_canvas: rgb(0xFA, 0xFB, 0xFC),
                bg_card: rgb(0xFF, 0xFF, 0xFF),
                bg_card_subtle: rgb(0xF8, 0xFA, 0xFC),
                bg_input: rgb(0xFF, 0xFF, 0xFF),
                bg_hover: rgba(0x0F, 0x17, 0x2A, 0.045),
                bg_active_nav: rgb(0xE8, 0xEC, 0xF2),
                bg_active_row: rgb(0xEF, 0xF6, 0xFF),
                border_canvas: rgb(0xE2, 0xE7, 0xEE),
                border_card: rgb(0xD5, 0xDC, 0xE6),
                border_subtle: rgb(0xE8, 0xED, 0xF4),
                border_input: rgb(0xCB, 0xD5, 0xE1),
                text_primary: rgb(0x0F, 0x17, 0x2A),
                text_secondary: rgb(0x47, 0x55, 0x69),
                text_muted: rgb(0x47, 0x55, 0x69),
                accent: rgb(0x25, 0x63, 0xEB),
                accent_solid: rgb(0x25, 0x63, 0xEB),
                accent_hover: rgb(0x1D, 0x4E, 0xD8),
                accent_fg: Color::WHITE,
                accent_soft: rgb(0xDB, 0xEA, 0xFE),
                accent_text: rgb(0x1D, 0x4E, 0xD8),
                close_hover_bg: rgb(0xC4, 0x2B, 0x1C),
                success_bg: rgb(0xDC, 0xFC, 0xE7),
                success_text: rgb(0x15, 0x80, 0x3D),
                success_dot: rgb(0x16, 0xA3, 0x4A),
                danger_bg: rgb(0xFE, 0xE2, 0xE2),
                danger_text: rgb(0xB9, 0x1C, 0x1C),
                warn_text: rgb(0xB4, 0x53, 0x09),
                pill_bg: rgb(0xE6, 0xEB, 0xF2),
                is_dark: false,
            },
            Self::Graphite => PaletteTokens {
                bg_frame: rgb(0x11, 0x11, 0x13),
                bg_canvas: rgb(0x16, 0x16, 0x18),
                bg_card: rgb(0x1C, 0x1C, 0x1F),
                bg_card_subtle: rgb(0x22, 0x22, 0x26),
                bg_input: rgb(0x13, 0x13, 0x15),
                bg_hover: rgba(0xFF, 0xFF, 0xFF, 0.055),
                bg_active_nav: rgba(0xFF, 0xFF, 0xFF, 0.08),
                bg_active_row: rgba(0x38, 0xBD, 0xF8, 0.13),
                border_canvas: rgba(0xFF, 0xFF, 0xFF, 0.07),
                border_card: rgba(0xFF, 0xFF, 0xFF, 0.08),
                border_subtle: rgba(0xFF, 0xFF, 0xFF, 0.055),
                border_input: rgba(0xFF, 0xFF, 0xFF, 0.11),
                text_primary: rgb(0xFA, 0xFA, 0xFA),
                text_secondary: rgb(0xA1, 0xA1, 0xAA),
                text_muted: rgb(0x96, 0x96, 0xA0),
                accent: rgb(0x38, 0xBD, 0xF8),
                accent_solid: rgb(0x03, 0x69, 0xA1),
                accent_hover: rgb(0x07, 0x59, 0x85),
                accent_fg: Color::WHITE,
                accent_soft: rgba(0x38, 0xBD, 0xF8, 0.15),
                accent_text: rgb(0x38, 0xBD, 0xF8),
                close_hover_bg: rgb(0xC4, 0x2B, 0x1C),
                success_bg: rgba(0x22, 0xC5, 0x5E, 0.14),
                success_text: rgb(0x4A, 0xDE, 0x80),
                success_dot: rgb(0x22, 0xC5, 0x5E),
                danger_bg: rgba(0xEF, 0x44, 0x44, 0.14),
                danger_text: rgb(0xF8, 0x71, 0x71),
                warn_text: rgb(0xFB, 0xBF, 0x24),
                pill_bg: rgba(0xFF, 0xFF, 0xFF, 0.08),
                is_dark: true,
            },
            Self::Nordic => PaletteTokens {
                bg_frame: rgb(0x1A, 0x1F, 0x29),
                bg_canvas: rgb(0x20, 0x26, 0x32),
                bg_card: rgb(0x26, 0x2D, 0x3B),
                bg_card_subtle: rgb(0x2C, 0x34, 0x44),
                bg_input: rgb(0x1B, 0x20, 0x2B),
                bg_hover: rgba(0xEC, 0xEF, 0xF4, 0.06),
                bg_active_nav: rgba(0x88, 0xC0, 0xD0, 0.12),
                bg_active_row: rgba(0x88, 0xC0, 0xD0, 0.15),
                border_canvas: rgba(0xEC, 0xEF, 0xF4, 0.08),
                border_card: rgba(0xEC, 0xEF, 0xF4, 0.085),
                border_subtle: rgba(0xEC, 0xEF, 0xF4, 0.06),
                border_input: rgba(0xEC, 0xEF, 0xF4, 0.12),
                text_primary: rgb(0xEC, 0xEF, 0xF4),
                text_secondary: rgb(0xAA, 0xB4, 0xC5),
                text_muted: rgb(0xA8, 0xB4, 0xC8),
                accent: rgb(0x88, 0xC0, 0xD0),
                accent_solid: rgb(0x88, 0xC0, 0xD0),
                accent_hover: rgb(0x9E, 0xCE, 0xDC),
                accent_fg: rgb(0x0E, 0x14, 0x1B),
                accent_soft: rgba(0x88, 0xC0, 0xD0, 0.16),
                accent_text: rgb(0x88, 0xC0, 0xD0),
                close_hover_bg: rgb(0xC4, 0x2B, 0x1C),
                success_bg: rgba(0xA3, 0xBE, 0x8C, 0.18),
                success_text: rgb(0xA3, 0xBE, 0x8C),
                success_dot: rgb(0xA3, 0xBE, 0x8C),
                danger_bg: rgba(0xBF, 0x61, 0x6A, 0.20),
                danger_text: rgb(0xF0, 0x9B, 0xA2),
                warn_text: rgb(0xEB, 0xCB, 0x8B),
                pill_bg: rgba(0xEC, 0xEF, 0xF4, 0.09),
                is_dark: true,
            },
            Self::Emerald => PaletteTokens {
                bg_frame: rgb(0x0B, 0x11, 0x10),
                bg_canvas: rgb(0x10, 0x17, 0x15),
                bg_card: rgb(0x15, 0x1F, 0x1C),
                bg_card_subtle: rgb(0x1A, 0x26, 0x23),
                bg_input: rgb(0x0D, 0x13, 0x12),
                bg_hover: rgba(0xFF, 0xFF, 0xFF, 0.055),
                bg_active_nav: rgba(0x10, 0xB9, 0x81, 0.12),
                bg_active_row: rgba(0x10, 0xB9, 0x81, 0.14),
                border_canvas: rgba(0xFF, 0xFF, 0xFF, 0.065),
                border_card: rgba(0xFF, 0xFF, 0xFF, 0.075),
                border_subtle: rgba(0xFF, 0xFF, 0xFF, 0.05),
                border_input: rgba(0xFF, 0xFF, 0xFF, 0.10),
                text_primary: rgb(0xEC, 0xFD, 0xF5),
                text_secondary: rgb(0x94, 0xA8, 0xA1),
                text_muted: rgb(0x88, 0xA3, 0x9A),
                accent: rgb(0x10, 0xB9, 0x81),
                accent_solid: rgb(0x04, 0x78, 0x57),
                accent_hover: rgb(0x06, 0x5F, 0x46),
                accent_fg: Color::WHITE,
                accent_soft: rgba(0x10, 0xB9, 0x81, 0.16),
                accent_text: rgb(0x34, 0xD3, 0x99),
                close_hover_bg: rgb(0xC4, 0x2B, 0x1C),
                success_bg: rgba(0x10, 0xB9, 0x81, 0.16),
                success_text: rgb(0x34, 0xD3, 0x99),
                success_dot: rgb(0x10, 0xB9, 0x81),
                danger_bg: rgba(0xEF, 0x44, 0x44, 0.15),
                danger_text: rgb(0xF8, 0x71, 0x71),
                warn_text: rgb(0xFB, 0xBF, 0x24),
                pill_bg: rgba(0xFF, 0xFF, 0xFF, 0.075),
                is_dark: true,
            },
            Self::Amber => PaletteTokens {
                bg_frame: rgb(0x12, 0x10, 0x0E),
                bg_canvas: rgb(0x18, 0x15, 0x12),
                bg_card: rgb(0x20, 0x1C, 0x18),
                bg_card_subtle: rgb(0x26, 0x21, 0x1C),
                bg_input: rgb(0x14, 0x11, 0x0F),
                bg_hover: rgba(0xFF, 0xFF, 0xFF, 0.055),
                bg_active_nav: rgba(0xF5, 0x9E, 0x0B, 0.12),
                bg_active_row: rgba(0xF5, 0x9E, 0x0B, 0.14),
                border_canvas: rgba(0xFF, 0xFF, 0xFF, 0.065),
                border_card: rgba(0xFF, 0xFF, 0xFF, 0.08),
                border_subtle: rgba(0xFF, 0xFF, 0xFF, 0.055),
                border_input: rgba(0xFF, 0xFF, 0xFF, 0.11),
                text_primary: rgb(0xFA, 0xF6, 0xF0),
                text_secondary: rgb(0xB2, 0xA7, 0x99),
                text_muted: rgb(0xA8, 0x9C, 0x8E),
                accent: rgb(0xF5, 0x9E, 0x0B),
                accent_solid: rgb(0xF5, 0x9E, 0x0B),
                accent_hover: rgb(0xFB, 0xBF, 0x24),
                accent_fg: rgb(0x12, 0x0F, 0x0A),
                accent_soft: rgba(0xF5, 0x9E, 0x0B, 0.16),
                accent_text: rgb(0xFB, 0xBF, 0x24),
                close_hover_bg: rgb(0xC4, 0x2B, 0x1C),
                success_bg: rgba(0x22, 0xC5, 0x5E, 0.14),
                success_text: rgb(0x4A, 0xDE, 0x80),
                success_dot: rgb(0x22, 0xC5, 0x5E),
                danger_bg: rgba(0xEF, 0x44, 0x44, 0.15),
                danger_text: rgb(0xF8, 0x71, 0x71),
                warn_text: rgb(0xFB, 0xBF, 0x24),
                pill_bg: rgba(0xFF, 0xFF, 0xFF, 0.08),
                is_dark: true,
            },
        }
    }
}

/// Complete design token palette for a matte theme.
#[derive(Debug, Clone, Copy)]
pub struct PaletteTokens {
    pub bg_frame: Color,
    pub bg_canvas: Color,
    pub bg_card: Color,
    pub bg_card_subtle: Color,
    pub bg_input: Color,
    pub bg_hover: Color,
    pub bg_active_nav: Color,
    pub bg_active_row: Color,
    pub border_canvas: Color,
    pub border_card: Color,
    pub border_subtle: Color,
    pub border_input: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_solid: Color,
    pub accent_hover: Color,
    pub accent_fg: Color,
    pub accent_soft: Color,
    pub accent_text: Color,
    pub close_hover_bg: Color,
    pub success_bg: Color,
    pub success_text: Color,
    pub success_dot: Color,
    pub danger_bg: Color,
    pub danger_text: Color,
    pub warn_text: Color,
    pub pill_bg: Color,
    pub is_dark: bool,
}

impl PaletteTokens {
    pub fn to_iced_theme(self) -> iced::Theme {
        iced::Theme::custom(
            "AetherMatte".to_string(),
            iced::theme::Palette {
                background: self.bg_frame,
                text: self.text_primary,
                primary: self.accent_solid,
                success: self.success_dot,
                warning: self.warn_text,
                danger: self.danger_text,
            },
        )
    }
}

pub const MONO_FONT: Font = Font::with_name("JetBrains Mono");

pub fn inter_weight(weight: iced::font::Weight) -> Font {
    Font {
        weight,
        ..Font::with_name("Inter")
    }
}

pub fn mono_weight(weight: iced::font::Weight) -> Font {
    Font {
        weight,
        ..MONO_FONT
    }
}

pub const RADIUS_CARD: f32 = 12.0;
pub const RADIUS_CONTROL: f32 = 8.0;
pub const RADIUS_PILL: f32 = 999.0;
pub const RADIUS_CANVAS_TOP_LEFT: f32 = 16.0;

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: (r as f32) / 255.0,
        g: (g as f32) / 255.0,
        b: (b as f32) / 255.0,
        a: 1.0,
    }
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: (r as f32) / 255.0,
        g: (g as f32) / 255.0,
        b: (b as f32) / 255.0,
        a,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(c: Color) -> f32 {
        let lin = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn blend(fg: Color, bg: Color) -> Color {
        let a = fg.a;
        Color {
            r: fg.r * a + bg.r * (1.0 - a),
            g: fg.g * a + bg.g * (1.0 - a),
            b: fg.b * a + bg.b * (1.0 - a),
            a: 1.0,
        }
    }

    #[test]
    fn all_themes_meet_wcag_aa_button_and_close_contrast() {
        for kind in MatteThemeKind::ALL {
            let t = kind.tokens();
            assert!(
                contrast(t.accent_fg, t.accent_solid) >= 4.5,
                "{:?} primary resting failed AA",
                kind
            );
            assert!(
                contrast(t.accent_fg, t.accent_hover) >= 4.5,
                "{:?} primary hover failed AA",
                kind
            );
            assert!(
                contrast(Color::WHITE, t.close_hover_bg) >= 4.5,
                "{:?} close hover failed AA",
                kind
            );
            let danger_bg = blend(t.danger_bg, t.bg_card);
            assert!(
                contrast(t.danger_text, danger_bg) >= 4.5,
                "{:?} danger_text on danger_bg failed AA",
                kind
            );
            let pill_on_card = blend(t.pill_bg, t.bg_card);
            assert!(
                contrast(t.text_muted, pill_on_card) >= 4.5,
                "{:?} text_muted on pill_bg@card failed AA",
                kind
            );
        }
        let light = MatteThemeKind::CaLight.tokens();
        assert!(contrast(light.text_muted, light.bg_frame) >= 4.5);
        assert!(contrast(light.text_muted, blend(light.pill_bg, light.bg_card)) >= 4.5);
    }
}
