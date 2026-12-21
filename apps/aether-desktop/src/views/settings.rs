//! Settings view: grouped sub-nav, 6 matte console themes, Updates (ms_store-gated), About.

#[cfg(not(feature = "ms_store"))]
use aether_ui_kit::btn_primary;
use aether_ui_kit::{
    MONO_FONT, MatteThemeKind, PaletteTokens, RADIUS_CONTROL, btn_secondary, card, divider,
    inter_weight, matte_slider, rounded_dropdown, rounded_switch, section_kicker, subtle_card,
};
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::state::{AetherApp, Message, SettingsTab};

fn subnav_btn<'a>(
    label: &'a str,
    active: bool,
    tab: SettingsTab,
    t: PaletteTokens,
) -> Element<'a, Message> {
    button(text(label).size(13).color(if active {
        t.text_primary
    } else {
        t.text_secondary
    }))
    .width(Length::Fill)
    .padding(Padding::from([8, 10]))
    .on_press(Message::SetSettingsTab(tab))
    .style(move |_, status| button::Style {
        background: Some(Background::Color(if active {
            t.bg_active_row
        } else if matches!(status, button::Status::Hovered) {
            t.bg_hover
        } else {
            Color::TRANSPARENT
        })),
        border: Border {
            radius: Radius::from(RADIUS_CONTROL),
            ..Default::default()
        },
        text_color: t.text_primary,
        ..Default::default()
    })
    .into()
}

fn setting_row<'a>(
    title: &'a str,
    desc: &'a str,
    control: Element<'a, Message>,
    t: PaletteTokens,
) -> Element<'a, Message> {
    row![
        column![
            text(title).size(13).color(t.text_primary),
            text(desc).size(11).color(t.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
        control,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

pub(crate) fn view<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let breadcrumb = match app.settings_tab {
        SettingsTab::General => "General",
        SettingsTab::AutoProfiles => "Auto-profiles",
        SettingsTab::Safety => "GPU & Safety",
        SettingsTab::Fan => "Fan Control",
        SettingsTab::Capture => "Overlay & Capture",
        SettingsTab::Hotkeys => "Hotkeys",
        SettingsTab::Appearance => "Themes & Appearance",
        #[cfg(not(feature = "ms_store"))]
        SettingsTab::Updates => "Updates",
        SettingsTab::Backup => "Backup & Transfer",
        SettingsTab::About => "About Aether",
    };

    let header = column![
        text(format!("Settings  ›  {breadcrumb}"))
            .size(24)
            .font(inter_weight(Weight::Semibold))
            .color(t.text_primary),
        text("Startup behavior, hardware safety, overlay flags, console themes, and diagnostics.")
            .size(13)
            .color(t.text_secondary),
    ]
    .spacing(4);

    let mut console_items = vec![
        section_kicker("Console", t),
        subnav_btn(
            "Themes & Appearance",
            app.settings_tab == SettingsTab::Appearance,
            SettingsTab::Appearance,
            t,
        ),
    ];
    #[cfg(not(feature = "ms_store"))]
    console_items.push(subnav_btn(
        "Updates",
        app.settings_tab == SettingsTab::Updates,
        SettingsTab::Updates,
        t,
    ));
    console_items.push(subnav_btn(
        "Backup & Transfer",
        app.settings_tab == SettingsTab::Backup,
        SettingsTab::Backup,
        t,
    ));

    let subnav = card(
        column![
            section_kicker("System", t),
            subnav_btn(
                "General",
                app.settings_tab == SettingsTab::General,
                SettingsTab::General,
                t
            ),
            subnav_btn(
                "Auto-profiles (2D / 3D)",
                app.settings_tab == SettingsTab::AutoProfiles,
                SettingsTab::AutoProfiles,
                t
            ),
            section_kicker("Hardware", t),
            subnav_btn(
                "GPU & Safety",
                app.settings_tab == SettingsTab::Safety,
                SettingsTab::Safety,
                t
            ),
            subnav_btn(
                "Fan Control",
                app.settings_tab == SettingsTab::Fan,
                SettingsTab::Fan,
                t
            ),
            section_kicker("Overlay & Capture", t),
            subnav_btn(
                "Benchmark & Capture",
                app.settings_tab == SettingsTab::Capture,
                SettingsTab::Capture,
                t
            ),
            subnav_btn(
                "Hotkeys",
                app.settings_tab == SettingsTab::Hotkeys,
                SettingsTab::Hotkeys,
                t
            ),
            column(console_items).spacing(4).width(Length::Fill),
            section_kicker("Application", t),
            subnav_btn(
                "About Aether",
                app.settings_tab == SettingsTab::About,
                SettingsTab::About,
                t
            ),
        ]
        .spacing(6)
        .width(Length::Fill)
        .height(Length::Fill),
        t,
    )
    .width(Length::FillPortion(3))
    .height(Length::Fill);

    let content: Element<'a, Message> = match app.settings_tab {
        SettingsTab::General => card(
            column![
                setting_row(
                    "Close to system tray",
                    "Keep hardware polling and the overlay running when closing the window.",
                    rounded_switch(app.config.settings.close_to_tray, Message::ToggleCloseToTray, t),
                    t,
                ),
                divider(t),
                setting_row(
                    "Start minimized",
                    "Launch straight into the system tray without opening the desktop window.",
                    rounded_switch(app.config.settings.start_minimized, Message::ToggleStartMinimized, t),
                    t,
                ),
                divider(t),
                setting_row(
                    "Diagnostic log level",
                    "Controls verbosity of local diagnostic logs.",
                    rounded_dropdown(
                        ["error", "warn", "info", "debug"],
                        Some(app.config.settings.log_level.as_str()),
                        |l| Message::SetLogLevel(l.to_string()),
                        t,
                    ),
                    t,
                ),
                divider(t),
                setting_row(
                    "Factory Reset",
                    "Restore all profiles, OSD rules, and preferences to defaults.",
                    if app.factory_reset_confirm {
                        row![
                            btn_secondary("Cancel", Message::CancelFactoryReset, t),
                            btn_secondary("Confirm Reset", Message::FactoryReset, t),
                        ]
                        .spacing(8)
                        .into()
                    } else {
                        btn_secondary("Reset Defaults", Message::RequestFactoryReset, t)
                    },
                    t,
                ),
            ]
            .spacing(12),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SettingsTab::AutoProfiles => {
            let slot_labels = ["Slot 1", "Slot 2", "Slot 3", "Slot 4", "Slot 5"];
            let cur_2d = slot_labels
                .get(app.config.settings.profile_2d_slot.saturating_sub(1) as usize)
                .copied()
                .unwrap_or("Slot 1");
            let cur_3d = slot_labels
                .get(app.config.settings.profile_3d_slot.saturating_sub(1) as usize)
                .copied()
                .unwrap_or("Slot 3");
            let parse_slot = |s: &str| -> u8 {
                s.strip_prefix("Slot ")
                    .and_then(|n| n.parse::<u8>().ok())
                    .unwrap_or(1)
            };
            card(
                column![
                    setting_row(
                        "2D / 3D Auto-switch",
                        "Automatically toggle between desktop and gaming profiles when games launch.",
                        rounded_switch(
                            app.config.settings.auto_switch_2d_3d,
                            Message::ToggleAutoSwitch2d3d,
                            t
                        ),
                        t,
                    ),
                    divider(t),
                    setting_row(
                        "Desktop (2D) Profile",
                        "Applied when no allowed game is in the foreground.",
                        rounded_dropdown(
                            slot_labels,
                            Some(cur_2d),
                            move |s| Message::SetProfile2dSlot(parse_slot(s)),
                            t,
                        ),
                        t,
                    ),
                    divider(t),
                    setting_row(
                        "Gaming (3D) Profile",
                        "Applied automatically when an allowed game is active.",
                        rounded_dropdown(
                            slot_labels,
                            Some(cur_3d),
                            move |s| Message::SetProfile3dSlot(parse_slot(s)),
                            t,
                        ),
                        t,
                    ),
                ]
                .spacing(12),
                t,
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        }
        SettingsTab::Safety => card(
            column![
                setting_row(
                    "Unlock Core Voltage Offset",
                    "Keep locked unless you intentionally want voltage offset adjustment.",
                    rounded_switch(app.config.settings.voltage_unlocked, Message::ToggleVoltageUnlock, t),
                    t,
                ),
                subtle_card(
                    text("Two-phase OC watchdog is ALWAYS ON: pending_oc.lock flushes before every apply and clears after 10 healthy seconds.")
                        .size(12)
                        .color(t.text_secondary),
                    t,
                ),
            ]
            .spacing(14),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SettingsTab::Fan => card(
            column![
                column![
                    row![
                        text("Hysteresis Deadband").size(13).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(format!("{:.1} °C", app.config.settings.fan_hysteresis_c)).size(12).font(MONO_FONT).color(t.text_primary),
                    ],
                    matte_slider(
                        2..=16,
                        (app.config.settings.fan_hysteresis_c * 2.0).round() as i32,
                        1,
                        Message::SetFanHysteresis,
                        t,
                    ),
                    text("Default 2.5 °C prevents audible fan oscillation (0.5 °C steps).").size(11).color(t.text_muted),
                ]
                .spacing(6),
                column![
                    row![
                        text("Slew Rate Limit").size(13).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(format!("{:.0}% / s", app.config.settings.fan_slew_pct_per_sec)).size(12).font(MONO_FONT).color(t.text_primary),
                    ],
                    matte_slider(
                        1..=20,
                        app.config.settings.fan_slew_pct_per_sec.round() as i32,
                        1,
                        Message::SetFanSlewRate,
                        t,
                    ),
                    text("Caps fan ramp speed so fans never spike abruptly.").size(11).color(t.text_muted),
                ]
                .spacing(6),
            ]
            .spacing(16),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SettingsTab::Capture => card(
            column![
                setting_row(
                    "DirectComposition Click-Through",
                    "Zero DLL injection overlay surface on Windows 11.",
                    rounded_switch(app.config.settings.direct_composition, Message::ToggleDirectComposition, t),
                    t,
                ),
                divider(t),
                setting_row(
                    "Auto-hide OSD in screenshots",
                    "Exclude overlay frames from capture tools when supported.",
                    rounded_switch(app.config.settings.auto_hide_in_screenshots, Message::ToggleHideOsdInShots, t),
                    t,
                ),
            ]
            .spacing(12),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SettingsTab::Hotkeys => card(
            column![
                setting_row("Toggle On-Screen Display", "Show or hide overlay in-game", text("Ctrl + Shift + O").size(12).font(MONO_FONT).color(t.accent_text).into(), t),
                divider(t),
                setting_row("Start / Stop Benchmark", "Toggle frametime CSV capture", text("Ctrl + Shift + B").size(12).font(MONO_FONT).color(t.accent_text).into(), t),
                divider(t),
                setting_row("Capture Screenshot", "Save lossless PNG screenshot", text("Ctrl + Shift + S").size(12).font(MONO_FONT).color(t.accent_text).into(), t),
                divider(t),
                setting_row("Cycle Profile (1-5)", "Switch tuning profile in-game", text("Ctrl + Alt + P").size(12).font(MONO_FONT).color(t.accent_text).into(), t),
            ]
            .spacing(12),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SettingsTab::Appearance => {
            let cards: Vec<Element<'a, Message>> = MatteThemeKind::ALL
                .iter()
                .map(|&kind| {
                    let active = app.theme == kind;
                    let kt = kind.tokens();
                    let swatch = container(
                        row![
                            container(
                                column![
                                    container(text(""))
                                        .width(Length::FillPortion(3))
                                        .height(Length::Fixed(5.0))
                                        .style(move |_| container::Style {
                                            background: Some(Background::Color(kt.accent)),
                                            border: Border {
                                                radius: Radius::from(2.0),
                                                ..Default::default()
                                            },
                                            ..Default::default()
                                        }),
                                    container(text(""))
                                        .width(Length::FillPortion(2))
                                        .height(Length::Fixed(4.0))
                                        .style(|_| container::Style {
                                            background: Some(Background::Color(Color::from_rgba(
                                                0.58, 0.64, 0.72, 0.35,
                                            ))),
                                            border: Border {
                                                radius: Radius::from(2.0),
                                                ..Default::default()
                                            },
                                            ..Default::default()
                                        }),
                                ]
                                .spacing(4)
                                .width(Length::Fill),
                            )
                            .width(Length::FillPortion(3))
                            .height(Length::Fill)
                            .padding(Padding::from([6, 5]))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(kt.bg_frame)),
                                ..Default::default()
                            }),
                            container(
                                column![
                                    container(text(""))
                                        .width(Length::Fill)
                                        .height(Length::Fixed(14.0))
                                        .style(move |_| container::Style {
                                            background: Some(Background::Color(kt.bg_card)),
                                            border: Border {
                                                color: Color::from_rgba(0.5, 0.5, 0.5, 0.16),
                                                width: 1.0,
                                                radius: Radius::from(4.0),
                                            },
                                            ..Default::default()
                                        }),
                                    container(
                                        container(text(""))
                                            .width(Length::Fixed(44.0))
                                            .height(Length::Fixed(4.0))
                                            .style(move |_| container::Style {
                                                background: Some(Background::Color(kt.accent)),
                                                border: Border {
                                                    radius: Radius::from(99.0),
                                                    ..Default::default()
                                                },
                                                ..Default::default()
                                            }),
                                    )
                                    .width(Length::Fill)
                                    .height(Length::Fill)
                                    .padding(4)
                                    .align_y(Alignment::End)
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(kt.bg_card)),
                                        border: Border {
                                            color: Color::from_rgba(0.5, 0.5, 0.5, 0.16),
                                            width: 1.0,
                                            radius: Radius::from(4.0),
                                        },
                                        ..Default::default()
                                    }),
                                ]
                                .spacing(5)
                                .width(Length::Fill)
                                .height(Length::Fill),
                            )
                            .width(Length::FillPortion(8))
                            .height(Length::Fill)
                            .padding(6)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(kt.bg_canvas)),
                                border: Border {
                                    radius: Radius {
                                        top_left: 6.0,
                                        top_right: 0.0,
                                        bottom_right: 0.0,
                                        bottom_left: 0.0,
                                    },
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                        ]
                        .width(Length::Fill)
                        .height(Length::Fill),
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(54.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(kt.bg_frame)),
                        border: Border {
                            color: Color::from_rgba(0.5, 0.5, 0.5, 0.18),
                            width: 1.0,
                            radius: Radius::from(7.0),
                        },
                        ..Default::default()
                    });

                    button(
                        column![
                            swatch,
                            column![
                                text(kind.name()).size(12).color(t.text_primary),
                                text(kind.description()).size(11).color(t.text_muted),
                            ]
                            .spacing(2),
                        ]
                        .spacing(10)
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .padding(12)
                    .on_press(Message::SelectTheme(kind))
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if active {
                            t.bg_active_row
                        } else if matches!(status, button::Status::Hovered) {
                            t.bg_hover
                        } else {
                            t.bg_card_subtle
                        })),
                        border: Border {
                            color: if active { t.accent } else { t.border_card },
                            width: 1.5,
                            radius: Radius::from(10.0),
                        },
                        text_color: t.text_primary,
                        ..Default::default()
                    })
                    .into()
                })
                .collect();
            let mut iter = cards.into_iter();
            let c0 = iter.next().expect("6 themes");
            let c1 = iter.next().expect("6 themes");
            let c2 = iter.next().expect("6 themes");
            let c3 = iter.next().expect("6 themes");
            let c4 = iter.next().expect("6 themes");
            let c5 = iter.next().expect("6 themes");
            card(
                column![
                    row![
                        section_kicker("Curated Console Themes", t),
                        container(text("")).width(Length::Fill),
                        text("6 built-in themes").size(12).color(t.text_muted),
                    ]
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                    row![c0, c1, c2].spacing(12),
                    row![c3, c4, c5].spacing(12),
                ]
                .spacing(12),
                t,
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        }
        #[cfg(not(feature = "ms_store"))]
        SettingsTab::Updates => card(
            column![
                setting_row(
                    "Automatic Update Checks",
                    "Check GitHub Releases latest.json with SHA-256 and Ed25519 verification.",
                    rounded_switch(app.config.settings.auto_update_enabled, Message::ToggleAutoUpdate, t),
                    t,
                ),
                subtle_card(
                    row![
                        text(&app.update_status).size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        btn_primary("Check now", Message::CheckUpdates, t),
                    ]
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                    t,
                ),
            ]
            .spacing(14),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SettingsTab::Backup => card(
            column![
                setting_row(
                    "Atomic TOML Configuration",
                    "Profiles, OSD rules, and app filters save atomically via temp-file + fsync + rename.",
                    row![
                        btn_secondary("Reload", Message::ReloadConfig, t),
                        btn_secondary("Save Now", Message::SaveActiveProfile, t),
                    ]
                    .spacing(8)
                    .into(),
                    t,
                ),
            ]
            .spacing(14),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SettingsTab::About => card(super::about::view(app, t), t)
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    };

    column![
        header,
        row![
            subnav,
            container(content)
                .width(Length::FillPortion(9))
                .height(Length::Fill),
        ]
        .spacing(16)
        .height(Length::Fixed(520.0))
        .width(Length::Fill),
    ]
    .spacing(16)
    .width(Length::Fill)
    .into()
}
