//! Small pure helper functions factored out of `state.rs` to keep modules concise.

use aether_core::ConsoleThemeId;
use aether_ui_kit::MatteThemeKind;

pub(crate) fn theme_to_id(t: MatteThemeKind) -> ConsoleThemeId {
    match t {
        MatteThemeKind::Obsidian => ConsoleThemeId::Obsidian,
        MatteThemeKind::CaLight => ConsoleThemeId::CaLight,
        MatteThemeKind::Graphite => ConsoleThemeId::Graphite,
        MatteThemeKind::Nordic => ConsoleThemeId::Nordic,
        MatteThemeKind::Emerald => ConsoleThemeId::Emerald,
        MatteThemeKind::Amber => ConsoleThemeId::Amber,
    }
}

pub(crate) fn id_to_theme(id: ConsoleThemeId) -> MatteThemeKind {
    match id {
        ConsoleThemeId::Obsidian => MatteThemeKind::Obsidian,
        ConsoleThemeId::CaLight => MatteThemeKind::CaLight,
        ConsoleThemeId::Graphite => MatteThemeKind::Graphite,
        ConsoleThemeId::Nordic => MatteThemeKind::Nordic,
        ConsoleThemeId::Emerald => MatteThemeKind::Emerald,
        ConsoleThemeId::Amber => MatteThemeKind::Amber,
    }
}

pub(crate) fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
