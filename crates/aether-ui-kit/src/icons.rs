//! Bundled fonts (Inter, JetBrains Mono, Lucide icon subset) and typed icon helper.

use iced::Font;
use iced::widget::{Text, text};

pub const INTER_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/Inter.ttf");
pub const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono.ttf");
pub const LUCIDE_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/lucide-subset.ttf");

pub const INTER_FONT: Font = Font::with_name("Inter");
pub const LUCIDE_FONT: Font = Font::with_name("lucide");

/// Standard Lucide glyphs bundled inside `assets/fonts/lucide-subset.ttf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Zap,
    Target,
    Screen,
    Puzzle,
    Settings,
    Flag,
    PanelLeft,
    Minimise,
    Maximise,
    Restore,
    Close,
    ChevronDown,
    ChevronUp,
    Grip,
    Code,
    FileText,
    Heart,
    Refresh,
    Plus,
    External,
}

impl Icon {
    pub const fn glyph(self) -> char {
        match self {
            Self::Zap => '\u{e1b3}',
            Self::Target => '\u{e183}',
            Self::Screen => '\u{e152}',
            Self::Puzzle => '\u{e29b}',
            Self::Settings => '\u{e157}',
            Self::Flag => '\u{e0d6}',
            Self::PanelLeft => '\u{e12d}',
            Self::Minimise => '\u{e11f}',
            Self::Maximise => '\u{e16a}',
            Self::Restore => '\u{e0a2}',
            Self::Close => '\u{e1b1}',
            Self::ChevronDown => '\u{e071}',
            Self::ChevronUp => '\u{e074}',
            Self::Grip => '\u{e0ee}',
            Self::Code => '\u{e097}',
            Self::FileText => '\u{e0d0}',
            Self::Heart => '\u{e0f5}',
            Self::Refresh => '\u{e148}',
            Self::Plus => '\u{e140}',
            Self::External => '\u{e0bd}',
        }
    }
}

/// Render a crisp Lucide glyph at logical pixel size `px`.
pub fn icon<'a>(kind: Icon, px: f32) -> Text<'a> {
    text(kind.glyph()).font(LUCIDE_FONT).size(px)
}
