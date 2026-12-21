//! Programs view: real running/installed app discovery with native `.exe` icons and Smart App Filter rules.

use aether_core::OverlayState;
use aether_ui_kit::{
    MONO_FONT, PaletteTokens, btn_primary_state, btn_secondary, card, divider, inter_weight,
    matte_input, pill_tab, rounded_dropdown, section_kicker, status_pill, styled_scrollable,
};
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::{column, container, image, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::state::{AetherApp, Message, ProgramFilterTab};

pub(crate) fn view<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let total = app.config.programs.len();
    let allowed = app
        .config
        .programs
        .iter()
        .filter(|p| p.overlay_state == OverlayState::Active)
        .count();
    let excluded = total.saturating_sub(allowed);

    let header = row![
        column![
            text(format!("{total} Programs"))
                .size(24)
                .font(inter_weight(Weight::Semibold))
                .color(t.text_primary),
            text(
                "Manage running apps and installed games. Excluded apps never receive the overlay."
            )
            .size(13)
            .color(t.text_secondary),
        ]
        .spacing(4)
        .width(Length::Fill),
        btn_secondary("Scan GPU apps", Message::RefreshPrograms, t),
        btn_secondary("Auto-exclude non-games", Message::AutoExcludeNonGames, t),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let add_bar = card(
        row![
            container(matte_input(
                "Executable (e.g. game.exe)",
                &app.new_program_exe,
                Message::NewProgramExeChanged,
                t
            ))
            .width(Length::FillPortion(4)),
            container(matte_input(
                "Display name (optional)",
                &app.new_program_name,
                Message::NewProgramNameChanged,
                t
            ))
            .width(Length::FillPortion(4)),
            btn_primary_state(
                "+ Add executable",
                (!app.new_program_exe.trim().is_empty()).then_some(Message::AddCustomProgram),
                t,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
        t,
    )
    .width(Length::Fill);

    let tabs = row![
        pill_tab(
            format!("All apps {total}"),
            app.prog_filter == ProgramFilterTab::All,
            Message::SetProgramFilter(ProgramFilterTab::All),
            t,
        ),
        pill_tab(
            format!("OSD active {allowed}"),
            app.prog_filter == ProgramFilterTab::Allowed,
            Message::SetProgramFilter(ProgramFilterTab::Allowed),
            t,
        ),
        pill_tab(
            format!("Excluded {excluded}"),
            app.prog_filter == ProgramFilterTab::Excluded,
            Message::SetProgramFilter(ProgramFilterTab::Excluded),
            t,
        ),
    ]
    .spacing(8);

    let categories = ["All categories", "Game", "App", "GPU App", "System"];
    let filters = row![
        matte_input(
            "Filter by app name or executable...",
            &app.prog_search,
            Message::SetProgramSearch,
            t
        ),
        rounded_dropdown(
            categories,
            Some(app.prog_category_filter.as_str()),
            |c| Message::SetProgramCategoryFilter(c.to_string()),
            t,
        ),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let q = app.prog_search.to_ascii_lowercase();
    let rows: Vec<Element<'a, Message>> = app
        .config
        .programs
        .iter()
        .enumerate()
        .filter(|(_, p)| match app.prog_filter {
            ProgramFilterTab::All => true,
            ProgramFilterTab::Allowed => p.overlay_state == OverlayState::Active,
            ProgramFilterTab::Excluded => p.overlay_state == OverlayState::Excluded,
        })
        .filter(|(_, p)| {
            app.prog_category_filter == "All categories" || p.category == app.prog_category_filter
        })
        .filter(|(_, p)| {
            q.is_empty()
                || p.display_name.to_ascii_lowercase().contains(&q)
                || p.exe_name.to_ascii_lowercase().contains(&q)
        })
        .map(|(idx, p)| {
            let is_excl = p.overlay_state == OverlayState::Excluded;
            let icon_key = p.exe_name.to_ascii_lowercase();
            let icon: Element<'a, Message> = if let Some(handle) = app.app_icons.get(&icon_key) {
                container(
                    image(handle.clone())
                        .width(Length::Fixed(28.0))
                        .height(Length::Fixed(28.0)),
                )
                .width(Length::Fixed(36.0))
                .height(Length::Fixed(36.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(t.bg_hover)),
                    border: Border {
                        radius: Radius::from(9.0),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
            } else {
                let badge_char = p.display_name.chars().next().unwrap_or('A').to_string();
                container(text(badge_char).size(14).color(if is_excl {
                    t.text_primary
                } else {
                    t.accent_fg
                }))
                .width(Length::Fixed(36.0))
                .height(Length::Fixed(36.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(if is_excl {
                        t.bg_card_subtle
                    } else {
                        t.accent_solid
                    })),
                    border: Border {
                        color: if is_excl {
                            t.border_input
                        } else {
                            Color::TRANSPARENT
                        },
                        width: 1.0,
                        radius: Radius::from(9.0),
                    },
                    ..Default::default()
                })
                .into()
            };

            let fps_txt = p
                .fps_limit
                .map(|v| format!("{v} FPS cap"))
                .unwrap_or_else(|| "Global cap".into());

            row![
                icon,
                column![
                    row![
                        text(&p.display_name).size(13).color(t.text_primary),
                        text(&p.category).size(10).color(t.text_muted),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(&p.exe_name)
                        .size(11)
                        .font(MONO_FONT)
                        .color(t.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                container(
                    text(fps_txt)
                        .size(12)
                        .font(MONO_FONT)
                        .color(t.text_secondary),
                )
                .width(Length::Fixed(92.0)),
                container(status_pill(
                    if is_excl { "Excluded" } else { "OSD active" },
                    if is_excl {
                        t.danger_text
                    } else {
                        t.success_dot
                    },
                    if is_excl { t.danger_bg } else { t.success_bg },
                    if is_excl {
                        t.danger_text
                    } else {
                        t.success_text
                    },
                ))
                .width(Length::Fixed(108.0)),
                container(btn_secondary(
                    if is_excl { "Allow" } else { "Exclude" },
                    Message::ToggleProgramRule(idx),
                    t,
                ))
                .width(Length::Fixed(76.0))
                .align_x(Alignment::End),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into()
        })
        .collect();

    let list_body: Element<'a, Message> = if rows.is_empty() {
        container(
            column![
                text("No matching programs found")
                    .size(14)
                    .color(t.text_primary),
                text("Click \"Scan GPU apps\" to detect hardware-accelerated apps, or add an executable above.")
                    .size(12)
                    .color(t.text_muted),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([24, 16]))
        .align_x(Alignment::Center)
        .into()
    } else {
        let header_row: Element<'a, Message> = row![
            container(section_kicker("Application", t)).width(Length::Fill),
            container(section_kicker("FPS Cap", t)).width(Length::Fixed(92.0)),
            container(section_kicker("Status", t)).width(Length::Fixed(108.0)),
            container(section_kicker("Action", t))
                .width(Length::Fixed(76.0))
                .align_x(Alignment::End),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into();

        let mut list_items: Vec<Element<'a, Message>> = Vec::new();
        for (i, r) in rows.into_iter().enumerate() {
            if i > 0 {
                list_items.push(divider(t));
            }
            list_items.push(r);
        }
        column![
            header_row,
            divider(t),
            styled_scrollable(column(list_items).spacing(10).width(Length::Fill), t)
                .height(Length::Fill),
        ]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    column![
        header,
        add_bar,
        tabs,
        filters,
        card(list_body, t).width(Length::Fill).height(Length::Fill),
    ]
    .spacing(14)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
