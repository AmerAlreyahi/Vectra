//! Settings view modeled after COARCH's structured sub-nav + stacked card layout
//! (100% original MIT/Apache-2.0 code built with `aether-ui-kit`).

#[cfg(not(feature = "ms_store"))]
use aether_ui_kit::btn_primary;
use aether_ui_kit::{
    Icon, MONO_FONT, MatteThemeKind, PaletteTokens, RADIUS_CONTROL, RADIUS_PILL, btn_danger,
    btn_secondary, card, divider, icon, inter_weight, matte_slider, rounded_dropdown,
    rounded_switch, section_kicker, styled_scrollable, subtle_card,
};
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::state::{AetherApp, Message, SettingsTab};

fn subnav_kicker<'a>(label: &'a str, first: bool, t: PaletteTokens) -> Element<'a, Message> {
    container(section_kicker(label, t))
        .padding(Padding {
            top: if first { 2.0 } else { 7.0 },
            right: 0.0,
            bottom: 2.0,
            left: 8.0,
        })
        .into()
}

fn subnav_btn<'a>(
    label: &'a str,
    glyph: Icon,
    active: bool,
    tab: SettingsTab,
    status_dot: Option<Color>,
    badge: Option<&'a str>,
    t: PaletteTokens,
) -> Element<'a, Message> {
    let accent_bar = container(text(""))
        .width(Length::Fixed(3.0))
        .height(Length::Fixed(18.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(if active {
                t.accent
            } else {
                Color::TRANSPARENT
            })),
            border: Border {
                radius: Radius::from(2.0),
                ..Default::default()
            },
            ..Default::default()
        });

    let icon_tile = container(icon(glyph, 13.0).color(if active {
        t.accent_fg
    } else {
        t.text_secondary
    }))
    .width(Length::Fixed(24.0))
    .height(Length::Fixed(24.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        background: Some(Background::Color(if active {
            t.accent_solid
        } else {
            t.pill_bg
        })),
        border: Border {
            radius: Radius::from(7.0),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut content = row![
        accent_bar,
        icon_tile,
        text(label)
            .size(13.5)
            .wrapping(iced::widget::text::Wrapping::None)
            .font(inter_weight(if active {
                Weight::Semibold
            } else {
                Weight::Normal
            }))
            .color(if active {
                t.text_primary
            } else {
                t.text_secondary
            })
            .width(Length::Fill),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    if let Some(count) = badge {
        content = content.push(
            container(text(count).size(11.5).font(MONO_FONT).color(if active {
                t.accent_text
            } else {
                t.text_muted
            }))
            .padding(Padding::from([2, 8]))
            .style(move |_| container::Style {
                background: Some(Background::Color(if active {
                    t.accent_soft
                } else {
                    t.pill_bg
                })),
                border: Border {
                    radius: Radius::from(RADIUS_PILL),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    } else if let Some(dot_col) = status_dot {
        content = content.push(
            container(text(""))
                .width(Length::Fixed(7.0))
                .height(Length::Fixed(7.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(dot_col)),
                    border: Border {
                        radius: Radius::from(RADIUS_PILL),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        );
    }

    button(content)
        .width(Length::Fill)
        .padding(Padding::from([4, 7]))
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
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(RADIUS_CONTROL),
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
    container(
        row![
            column![
                text(title).size(14).color(t.text_primary),
                text(desc).size(12).color(t.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill),
            control,
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding(Padding::from([6, 0]))
    .width(Length::Fill)
    .into()
}

fn setting_toggle_row<'a>(
    title: &'a str,
    desc: &'a str,
    value: bool,
    on_toggle: Message,
    t: PaletteTokens,
) -> Element<'a, Message> {
    setting_row(title, desc, rounded_switch(value, on_toggle, t), t)
}

fn section_card<'a>(
    kicker: &'a str,
    body: Element<'a, Message>,
    t: PaletteTokens,
) -> Element<'a, Message> {
    card(
        column![section_kicker(kicker, t), body]
            .spacing(14)
            .width(Length::Fill),
        t,
    )
    .padding(Padding::from([18, 22]))
    .width(Length::Fill)
    .into()
}

pub(crate) fn view<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let (breadcrumb, subtitle) = match app.settings_tab {
        SettingsTab::General => (
            "General",
            "System tray behavior, local diagnostic logging, and factory reset.",
        ),
        SettingsTab::AutoProfiles => (
            "Auto-profiles",
            "Automatic profile switching between desktop (2D) and gaming (3D) workloads.",
        ),
        SettingsTab::Safety => (
            "GPU & Safety",
            "Overclock crash protection, voltage unlock guardrail, and adapter mode.",
        ),
        SettingsTab::Fan => (
            "Fan Control",
            "Deadband hysteresis and slew-rate smoothing for quiet, stable fans.",
        ),
        SettingsTab::Capture => (
            "Overlay & Capture",
            "Screen capture privacy and frametime telemetry surface preferences.",
        ),
        SettingsTab::Hotkeys => (
            "Hotkeys",
            "Keyboard shortcuts for toggling the overlay, capturing frames, and switching profiles.",
        ),
        SettingsTab::Appearance => (
            "Themes",
            "Six curated solid matte palettes for the desktop console.",
        ),
        #[cfg(not(feature = "ms_store"))]
        SettingsTab::Updates => (
            "Updates",
            "Check for signed releases and configure automatic update checks.",
        ),
        SettingsTab::Backup => (
            "Backup & Transfer",
            "Reload or save your atomic TOML configuration file.",
        ),
        SettingsTab::About => (
            "About Aether",
            "Version, open-source license, and project credits.",
        ),
    };

    let header = column![
        row![
            text("Settings")
                .size(26)
                .font(inter_weight(Weight::Semibold))
                .color(t.text_secondary),
            text("  ›  ").size(24).color(t.text_muted),
            text(breadcrumb)
                .size(26)
                .font(inter_weight(Weight::Semibold))
                .color(t.text_primary),
        ]
        .align_y(Alignment::Center),
        text(subtitle).size(13.5).color(t.text_secondary),
    ]
    .spacing(4);

    let mut console_items: Vec<Element<'a, Message>> = vec![
        subnav_kicker("Console", false, t),
        subnav_btn(
            "Themes",
            Icon::Puzzle,
            app.settings_tab == SettingsTab::Appearance,
            SettingsTab::Appearance,
            None,
            Some("6"),
            t,
        ),
    ];
    #[cfg(not(feature = "ms_store"))]
    console_items.push(subnav_btn(
        "Updates",
        Icon::External,
        app.settings_tab == SettingsTab::Updates,
        SettingsTab::Updates,
        None,
        None,
        t,
    ));
    console_items.push(subnav_btn(
        "Backup & Transfer",
        Icon::FileText,
        app.settings_tab == SettingsTab::Backup,
        SettingsTab::Backup,
        None,
        None,
        t,
    ));

    let safety_dot = if !app.is_read_only_gpu() && !app.snapshot.watchdog_tripped {
        t.success_dot
    } else {
        t.warn_text
    };
    let subnav = card(
        column![
            subnav_kicker("System", true, t),
            subnav_btn(
                "General",
                Icon::Settings,
                app.settings_tab == SettingsTab::General,
                SettingsTab::General,
                None,
                None,
                t,
            ),
            subnav_btn(
                "Auto-profiles (2D / 3D)",
                Icon::Zap,
                app.settings_tab == SettingsTab::AutoProfiles,
                SettingsTab::AutoProfiles,
                None,
                None,
                t,
            ),
            subnav_kicker("Hardware", false, t),
            subnav_btn(
                "GPU & Safety",
                Icon::Target,
                app.settings_tab == SettingsTab::Safety,
                SettingsTab::Safety,
                Some(safety_dot),
                None,
                t,
            ),
            subnav_btn(
                "Fan Control",
                Icon::Refresh,
                app.settings_tab == SettingsTab::Fan,
                SettingsTab::Fan,
                None,
                None,
                t,
            ),
            subnav_kicker("Overlay & Capture", false, t),
            subnav_btn(
                "Benchmark & Capture",
                Icon::Screen,
                app.settings_tab == SettingsTab::Capture,
                SettingsTab::Capture,
                None,
                None,
                t,
            ),
            subnav_btn(
                "Hotkeys",
                Icon::Code,
                app.settings_tab == SettingsTab::Hotkeys,
                SettingsTab::Hotkeys,
                None,
                Some("4"),
                t,
            ),
            column(console_items).spacing(2).width(Length::Fill),
            subnav_kicker("Application", false, t),
            subnav_btn(
                "About Aether",
                Icon::Heart,
                app.settings_tab == SettingsTab::About,
                SettingsTab::About,
                None,
                None,
                t,
            ),
        ]
        .spacing(2)
        .width(Length::Fill),
        t,
    )
    .padding(Padding::from([10, 10]))
    .width(Length::Fixed(256.0))
    .height(Length::Shrink);

    let content: Element<'a, Message> = match app.settings_tab {
        SettingsTab::General => column![
            section_card(
                "Window & Tray",
                setting_toggle_row(
                    "Close to system tray",
                    "Hide the window to the notification area when closing. Right-click the tray icon to quit.",
                    app.config.settings.close_to_tray,
                    Message::ToggleCloseToTray,
                    t,
                ),
                t,
            ),
            section_card(
                "Diagnostics",
                setting_row(
                    "Diagnostic log level",
                    "Controls verbosity of local diagnostic logs.",
                    container(rounded_dropdown(
                        ["error", "warn", "info", "debug"],
                        Some(app.config.settings.log_level.as_str()),
                        |l| Message::SetLogLevel(l.to_string()),
                        t,
                    ))
                    .width(Length::Fixed(118.0))
                    .into(),
                    t,
                ),
                t,
            ),
            section_card(
                "Danger Zone",
                setting_row(
                    "Factory Reset",
                    "Restore all profiles, OSD rules, and preferences to defaults.",
                    if app.factory_reset_confirm {
                        row![
                            btn_secondary("Cancel", Message::CancelFactoryReset, t),
                            btn_danger("Confirm Reset", Message::FactoryReset, t),
                        ]
                        .spacing(8)
                        .into()
                    } else {
                        btn_danger("Factory Reset", Message::RequestFactoryReset, t)
                    },
                    t,
                ),
                t,
            ),
        ]
        .spacing(14)
        .width(Length::Fill)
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
            column![
                section_card(
                    "Profile Switching",
                    setting_toggle_row(
                        "2D / 3D Auto-switch",
                        "Saved preference (automatic profile switching activates when driver writes are wired).",
                        app.config.settings.auto_switch_2d_3d,
                        Message::ToggleAutoSwitch2d3d,
                        t,
                    ),
                    t,
                ),
                section_card(
                    "Default Slots",
                    column![
                        setting_row(
                            "Desktop (2D) Profile",
                            "Applied when no allowed game is in the foreground.",
                            container(rounded_dropdown(
                                slot_labels,
                                Some(cur_2d),
                                move |s| Message::SetProfile2dSlot(parse_slot(s)),
                                t,
                            ))
                            .width(Length::Fixed(118.0))
                            .into(),
                            t,
                        ),
                        divider(t),
                        setting_row(
                            "Gaming (3D) Profile",
                            "Applied automatically when an allowed game is active.",
                            container(rounded_dropdown(
                                slot_labels,
                                Some(cur_3d),
                                move |s| Message::SetProfile3dSlot(parse_slot(s)),
                                t,
                            ))
                            .width(Length::Fixed(118.0))
                            .into(),
                            t,
                        ),
                    ]
                    .spacing(12)
                    .into(),
                    t,
                ),
            ]
            .spacing(14)
            .width(Length::Fill)
            .into()
        }
        SettingsTab::Safety => column![
            section_card(
                "Voltage & Limits",
                setting_toggle_row(
                    "Unlock Core Voltage Offset",
                    "Keep locked unless you intentionally want voltage offset adjustment.",
                    app.config.settings.voltage_unlocked,
                    Message::ToggleVoltageUnlock,
                    t,
                ),
                t,
            ),
            section_card(
                "Safety Guardrails",
                subtle_card(
                    text("Two-phase OC watchdog is ALWAYS ON: pending_oc.lock flushes before every apply and clears only after 10 healthy seconds.")
                        .size(12)
                        .color(t.text_secondary),
                    t,
                )
                .into(),
                t,
            ),
        ]
        .spacing(14)
        .width(Length::Fill)
        .into(),
        SettingsTab::Fan => section_card(
            "Fan Smoothing",
            column![
                column![
                    row![
                        text("Hysteresis Deadband").size(13).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(format!("{:.1} °C", app.config.settings.fan_hysteresis_c))
                            .size(12)
                            .font(MONO_FONT)
                            .color(t.text_primary),
                    ],
                    matte_slider(
                        2..=16,
                        (app.config.settings.fan_hysteresis_c * 2.0).round() as i32,
                        1,
                        Message::SetFanHysteresis,
                        t,
                    ),
                    text("Default 2.5 °C prevents audible fan oscillation (0.5 °C steps).")
                        .size(11)
                        .color(t.text_muted),
                ]
                .spacing(6),
                divider(t),
                column![
                    row![
                        text("Slew Rate Limit").size(13).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(format!("{:.0}% / s", app.config.settings.fan_slew_pct_per_sec))
                            .size(12)
                            .font(MONO_FONT)
                            .color(t.text_primary),
                    ],
                    matte_slider(
                        1..=20,
                        app.config.settings.fan_slew_pct_per_sec.round() as i32,
                        1,
                        Message::SetFanSlewRate,
                        t,
                    ),
                    text("Caps fan ramp speed so fans never spike abruptly.")
                        .size(11)
                        .color(t.text_muted),
                ]
                .spacing(6),
            ]
            .spacing(14)
            .into(),
            t,
        ),
        SettingsTab::Capture => section_card(
            "Overlay Surface",
            column![
                setting_toggle_row(
                    "DirectComposition Click-Through",
                    "Zero DLL injection overlay surface on Windows 11.",
                    app.config.settings.direct_composition,
                    Message::ToggleDirectComposition,
                    t,
                ),
                divider(t),
                setting_toggle_row(
                    "Auto-hide OSD in screenshots",
                    "Exclude overlay frames from capture tools when supported.",
                    app.config.settings.auto_hide_in_screenshots,
                    Message::ToggleHideOsdInShots,
                    t,
                ),
            ]
            .spacing(12)
            .into(),
            t,
        ),
        SettingsTab::Hotkeys => section_card(
            "Shortcuts",
            column![
                setting_row(
                    "Toggle On-Screen Display",
                    "Show or hide overlay in-game",
                    text("Ctrl + Shift + O").size(12).font(MONO_FONT).color(t.accent_text).into(),
                    t,
                ),
                divider(t),
                setting_row(
                    "Start / Stop Benchmark",
                    "Toggle frametime CSV capture",
                    text("Ctrl + Shift + B").size(12).font(MONO_FONT).color(t.accent_text).into(),
                    t,
                ),
                divider(t),
                setting_row(
                    "Capture Screenshot",
                    "Save lossless PNG screenshot",
                    text("Ctrl + Shift + S").size(12).font(MONO_FONT).color(t.accent_text).into(),
                    t,
                ),
                divider(t),
                setting_row(
                    "Cycle Profile (1-5)",
                    "Switch tuning profile in-game",
                    text("Ctrl + Alt + P").size(12).font(MONO_FONT).color(t.accent_text).into(),
                    t,
                ),
            ]
            .spacing(12)
            .into(),
            t,
        ),
        SettingsTab::Appearance => {
            let cards: Vec<Element<'a, Message>> = MatteThemeKind::ALL
                .iter()
                .map(|&kind| theme_card(kind, app.theme == kind, t))
                .collect();
            let mut rows_col = column![].spacing(12).width(Length::Fill);
            let mut iter = cards.into_iter();
            loop {
                let mut r = row![].spacing(12).width(Length::Fill);
                let mut any = false;
                for _ in 0..3 {
                    if let Some(el) = iter.next() {
                        r = r.push(el);
                        any = true;
                    }
                }
                if !any {
                    break;
                }
                rows_col = rows_col.push(r);
            }
            section_card(
                "Curated Console Themes",
                column![
                    row![
                        text("Select a solid matte palette for the console.")
                            .size(12)
                            .color(t.text_secondary),
                        container(text("")).width(Length::Fill),
                        text("6 built-in themes").size(12).color(t.text_muted),
                    ]
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                    rows_col,
                ]
                .spacing(12)
                .into(),
                t,
            )
        }
        #[cfg(not(feature = "ms_store"))]
        SettingsTab::Updates => column![
            section_card(
                "Automatic Updates",
                setting_toggle_row(
                    "Automatic Update Checks",
                    "Check GitHub Releases latest.json with SHA-256 and Ed25519 verification.",
                    app.config.settings.auto_update_enabled,
                    Message::ToggleAutoUpdate,
                    t,
                ),
                t,
            ),
            section_card(
                "Update Channel",
                subtle_card(
                    row![
                        text(&app.update_status).size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        btn_primary("Check now", Message::CheckUpdates, t),
                    ]
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                    t,
                )
                .into(),
                t,
            ),
        ]
        .spacing(14)
        .width(Length::Fill)
        .into(),
        SettingsTab::Backup => section_card(
            "Configuration File",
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
            t,
        ),
        SettingsTab::About => container(super::about::view(app, t))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into(),
    };

    let right_pane: Element<'a, Message> = if app.settings_tab == SettingsTab::About {
        content
    } else {
        styled_scrollable(
            container(content).width(Length::Fill).padding(Padding {
                top: 0.0,
                right: 2.0,
                bottom: 16.0,
                left: 0.0,
            }),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    column![
        header,
        row![
            styled_scrollable(subnav, t)
                .width(Length::Fixed(272.0))
                .height(Length::Fill),
            right_pane,
        ]
        .spacing(16)
        .width(Length::Fill)
        .height(Length::Fill),
    ]
    .spacing(16)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn theme_card<'a>(kind: MatteThemeKind, active: bool, t: PaletteTokens) -> Element<'a, Message> {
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
            width: if active { 1.5 } else { 1.0 },
            radius: Radius::from(10.0),
        },
        text_color: t.text_primary,
        ..Default::default()
    })
    .into()
}
