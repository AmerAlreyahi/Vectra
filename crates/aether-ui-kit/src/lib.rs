#![forbid(unsafe_code)]
//! Domain-agnostic solid matte Iced design system and reusable widgets.

pub mod drag_list;
pub mod icons;
pub mod shell;
pub mod theme;
pub mod widgets;

pub use drag_list::{DragReorderList, compute_drop_index, compute_drop_target, move_item};
pub use icons::{
    INTER_FONT, INTER_FONT_BYTES, Icon, JETBRAINS_MONO_BYTES, LUCIDE_FONT, LUCIDE_FONT_BYTES, icon,
};
pub use shell::{CanvasScroll, NavItem, caption_button, resizable_frame, shell};
pub use theme::{
    MONO_FONT, MatteThemeKind, PaletteTokens, RADIUS_CARD, RADIUS_CONTROL, RADIUS_PILL,
    inter_weight, mono_weight,
};
pub use widgets::{
    btn_danger, btn_primary, btn_primary_state, btn_secondary, card, color_pill, color_pill_state,
    divider, kpi_card, matte_input, matte_slider, matte_slider_state, modal_overlay, pill_tab,
    rounded_dropdown, rounded_switch, rounded_switch_state, section_kicker, seg_btn, seg_btn_state,
    segmented_bar, status_pill, styled_scrollable, subtle_card,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_matte_themes_cycle_cleanly() {
        let mut cur = MatteThemeKind::Obsidian;
        for _ in 0..6 {
            let tok = cur.tokens();
            assert!(!cur.name().is_empty());
            assert!(tok.bg_card != tok.text_primary);
            cur = cur.next();
        }
        assert_eq!(cur, MatteThemeKind::Obsidian);
    }
}
