//! Tune view: 4 equal-height live KPI cards, User Profiles (Slots 1-5), and tuning console.

use aether_core::LimitPriority;
use aether_ui_kit::{
    MONO_FONT, PaletteTokens, RADIUS_CONTROL, btn_primary_state, btn_secondary, card, divider,
    inter_weight, kpi_card, matte_slider_state, rounded_switch, rounded_switch_state,
    section_kicker, seg_btn_state, segmented_bar, status_pill,
};
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::state::{AetherApp, Message, SettingsTab, ViewId};

pub(crate) fn view<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let gpu = app.snapshot.gpus.first();
    let ro = app.is_read_only_gpu();
    let core_mhz = gpu.map(|g| g.core_clock_mhz).filter(|&v| v > 0);
    let mem_mhz = gpu.map(|g| g.mem_clock_mhz).filter(|&v| v > 0);
    let volt_mv = gpu.map(|g| g.voltage_mv).filter(|&v| v > 0);
    let temp_c = gpu.map(|g| g.temperature_c).filter(|&v| v > 0.0);
    let power_w = gpu.map(|g| g.power_watts).filter(|&v| v > 0.0);
    let fan_pct = gpu.map(|g| g.fan_duty_pct).filter(|&v| v > 0);

    let cpu_util = app.snapshot.cpu.utilization_pct;
    let ram_used = app.snapshot.cpu.ram_used_gb;
    let ram_total = app.snapshot.cpu.ram_total_gb;

    let header = row![
        column![
            text("Tune")
                .size(24)
                .font(inter_weight(Weight::Semibold))
                .color(t.text_primary),
            text("Live GPU telemetry, tuning profiles, clocks, limits, and fan control.")
                .size(13)
                .color(t.text_secondary),
        ]
        .spacing(4)
        .width(Length::Fill),
        status_pill(
            if ro {
                "Read-only adapter".into()
            } else {
                format!("Driver {}", app.driver_version())
            },
            if ro { t.warn_text } else { t.success_dot },
            t.bg_card,
            t.text_secondary,
        ),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let kpi_4 = if let Some(tc) = temp_c {
        kpi_card(
            "Temp · Power",
            format!(
                "{} · {}",
                power_w
                    .map(|w| format!("{w:.0} W"))
                    .unwrap_or_else(|| "—".into()),
                fan_pct
                    .map(|f| format!("{f}%"))
                    .unwrap_or_else(|| "—".into())
            ),
            format!("{tc:.0} °C"),
            tc / 100.0,
            t.success_dot,
            t.success_text,
            t,
        )
    } else {
        kpi_card(
            "System CPU · RAM",
            if ram_total > 0.0 {
                format!("{ram_used:.1}/{ram_total:.0} GB")
            } else {
                String::new()
            },
            format!("{cpu_util:.0}%"),
            (cpu_util / 100.0).clamp(0.0, 1.0),
            t.accent,
            t.text_primary,
            t,
        )
    };

    let kpis = row![
        kpi_card(
            "Core Clock",
            "MHz".into(),
            core_mhz
                .map(|v| v.to_string())
                .unwrap_or_else(|| "N/A".into()),
            core_mhz.map(|v| (v as f32) / 2400.0).unwrap_or(0.0),
            t.accent,
            if core_mhz.is_some() {
                t.text_primary
            } else {
                t.text_muted
            },
            t
        ),
        kpi_card(
            "Memory Clock",
            "MHz".into(),
            mem_mhz
                .map(|v| v.to_string())
                .unwrap_or_else(|| "N/A".into()),
            mem_mhz.map(|v| (v as f32) / 11500.0).unwrap_or(0.0),
            t.accent,
            if mem_mhz.is_some() {
                t.text_primary
            } else {
                t.text_muted
            },
            t
        ),
        kpi_card(
            "Core Voltage",
            "mV".into(),
            volt_mv
                .map(|v| v.to_string())
                .unwrap_or_else(|| "N/A".into()),
            volt_mv.map(|v| (v as f32) / 1200.0).unwrap_or(0.0),
            t.accent,
            if volt_mv.is_some() {
                t.text_primary
            } else {
                t.text_muted
            },
            t
        ),
        kpi_4,
    ]
    .spacing(14)
    .width(Length::Fill);

    let profile_rows: Vec<Element<'a, Message>> = app
        .config
        .profiles
        .iter()
        .map(|p| {
            let active = p.slot == app.config.active_profile_slot;
            let active_tag: Element<'a, Message> = if active {
                container(text("Active").size(10).color(t.accent_text))
                    .padding(Padding::from([2, 7]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(t.accent_soft)),
                        border: Border {
                            radius: Radius::from(999.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into()
            } else {
                text("").into()
            };
            let accent_bar = container(text(""))
                .width(Length::Fixed(3.0))
                .height(Length::Fixed(24.0))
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
            let spec_line = format!(
                "{:+} MHz · {}% PL · {}% Fan",
                p.core_clock_offset_mhz, p.power_limit_pct, p.fan_duty_pct
            );
            button(
                row![
                    accent_bar,
                    column![
                        row![
                            text(format!("Slot {}", p.slot))
                                .size(11)
                                .font(MONO_FONT)
                                .color(if active { t.accent_text } else { t.text_muted }),
                            text(&p.name)
                                .size(13)
                                .wrapping(iced::widget::text::Wrapping::None)
                                .color(if active {
                                    t.text_primary
                                } else {
                                    t.text_secondary
                                }),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                        text(spec_line)
                            .size(10.5)
                            .font(MONO_FONT)
                            .wrapping(iced::widget::text::Wrapping::None)
                            .color(t.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    active_tag,
                ]
                .spacing(9)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding(Padding::from([10, 10]))
            .on_press(Message::SelectProfile(p.slot))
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
        })
        .collect();

    let profiles_card = card(
        column![
            row![
                section_kicker("User Profiles", t),
                container(text("")).width(Length::Fill),
                btn_secondary(
                    if app.config.profiles_locked {
                        "Locked"
                    } else {
                        "Unlocked"
                    },
                    Message::ToggleProfilesLock,
                    t,
                ),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
            column(profile_rows).spacing(6).width(Length::Fill),
            container(text("")).height(Length::Fill),
            divider(t),
            row![
                column![
                    text("2D / 3D Auto-switch").size(13).color(t.text_primary),
                    text(format!(
                        "Slot {} desktop · Slot {} gaming",
                        app.config.settings.profile_2d_slot, app.config.settings.profile_3d_slot
                    ))
                    .size(11.5)
                    .color(t.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                btn_secondary(
                    "Edit",
                    Message::SetSettingsTab(SettingsTab::AutoProfiles),
                    t
                ),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill),
        t,
    )
    .padding(Padding::from([18, 20]))
    .width(Length::FillPortion(4))
    .height(Length::Fill);

    let active_p = app.config.active_profile().ok();
    let core_off = active_p.map(|p| p.core_clock_offset_mhz).unwrap_or(0);
    let mem_off = active_p.map(|p| p.mem_clock_offset_mhz).unwrap_or(0);
    let volt_off = active_p.and_then(|p| p.core_voltage_offset_mv).unwrap_or(0);
    let power_lim = active_p.map(|p| p.power_limit_pct).unwrap_or(100);
    let temp_lim = active_p.map(|p| p.temp_limit_c).unwrap_or(83);
    let fan_duty = active_p.map(|p| p.fan_duty_pct).unwrap_or(49);
    let fps_lim = active_p.and_then(|p| p.fps_limit).unwrap_or(0);
    let prio = active_p.map(|p| p.priority).unwrap_or(LimitPriority::Power);
    let can_tune = !ro && !app.config.profiles_locked;
    let can_volt = can_tune && app.config.settings.voltage_unlocked;
    let offset_color = if can_tune {
        t.accent_text
    } else {
        t.text_muted
    };
    let val_color = if can_tune {
        t.text_primary
    } else {
        t.text_muted
    };

    let tuning_card = card(
        column![
            row![
                section_kicker("Clocks & Voltage", t),
                container(text("")).width(Length::Fill),
                btn_secondary("Curve Editor →", Message::SwitchView(ViewId::Curves), t),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            row![
                column![
                    row![
                        text("Core Clock Offset").size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(format!("{core_off:+} MHz"))
                            .size(12)
                            .font(MONO_FONT)
                            .color(offset_color),
                    ],
                    matte_slider_state(
                        -500..=300,
                        core_off,
                        5,
                        Message::CoreOffsetChanged,
                        can_tune,
                        t,
                    ),
                ]
                .spacing(3)
                .width(Length::Fill),
                column![
                    row![
                        text("Memory Clock Offset").size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(format!("{mem_off:+} MHz"))
                            .size(12)
                            .font(MONO_FONT)
                            .color(offset_color),
                    ],
                    matte_slider_state(
                        -500..=1500,
                        mem_off,
                        5,
                        Message::MemOffsetChanged,
                        can_tune,
                        t,
                    ),
                ]
                .spacing(3)
                .width(Length::Fill),
            ]
            .spacing(16),
            row![
                column![
                    row![
                        text("Core Voltage Offset").size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(if app.config.settings.voltage_unlocked && !ro {
                            format!("{volt_off:+} mV")
                        } else {
                            "Locked".into()
                        })
                        .size(12)
                        .font(MONO_FONT)
                        .color(t.text_muted),
                    ],
                    matte_slider_state(
                        0..=100,
                        volt_off,
                        1,
                        Message::VoltOffsetChanged,
                        can_volt,
                        t,
                    ),
                ]
                .spacing(3)
                .width(Length::Fill),
                container(
                    column![
                        text("Voltage Control").size(11).color(t.text_muted),
                        text(if ro {
                            "Read-only adapter"
                        } else if app.config.settings.voltage_unlocked {
                            "Unlocked in Safety"
                        } else {
                            "Unlock in Settings › GPU & Safety"
                        })
                        .size(11.5)
                        .font(MONO_FONT)
                        .color(if can_volt {
                            t.accent_text
                        } else {
                            t.text_secondary
                        }),
                    ]
                    .spacing(3),
                )
                .width(Length::Fill)
                .padding(Padding::from([6, 10]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(t.bg_card_subtle)),
                    border: Border {
                        color: t.border_subtle,
                        width: 1.0,
                        radius: Radius::from(8.0),
                    },
                    ..Default::default()
                }),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
            divider(t),
            row![
                section_kicker("Power & Thermal Limits", t),
                container(text("")).width(Length::Fill),
                row![
                    rounded_switch_state(
                        app.link_limits,
                        can_tune.then_some(Message::ToggleLinkLimits),
                        t
                    ),
                    text("Link limits").size(12).color(if can_tune {
                        t.text_secondary
                    } else {
                        t.text_muted
                    }),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                container(text(""))
                    .width(Length::Fixed(1.0))
                    .height(Length::Fixed(18.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(t.border_subtle)),
                        ..Default::default()
                    }),
                text("Priority:").size(11.5).color(t.text_muted),
                segmented_bar(
                    vec![
                        seg_btn_state(
                            "Power",
                            prio == LimitPriority::Power,
                            can_tune.then_some(Message::SetLimitPriority(LimitPriority::Power)),
                            t
                        ),
                        seg_btn_state(
                            "Temp",
                            prio == LimitPriority::Temp,
                            can_tune.then_some(Message::SetLimitPriority(LimitPriority::Temp)),
                            t
                        ),
                    ],
                    t,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            row![
                column![
                    row![
                        text("Power Limit").size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(format!("{power_lim}%"))
                            .size(12)
                            .font(MONO_FONT)
                            .color(val_color),
                    ],
                    matte_slider_state(
                        35..=115,
                        power_lim as i32,
                        1,
                        |v| Message::PowerLimitChanged(v as u32),
                        can_tune,
                        t,
                    ),
                ]
                .spacing(3)
                .width(Length::Fill),
                column![
                    row![
                        text("Temp Limit").size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(format!("{temp_lim} °C"))
                            .size(12)
                            .font(MONO_FONT)
                            .color(val_color),
                    ],
                    matte_slider_state(
                        65..=92,
                        temp_lim as i32,
                        1,
                        |v| Message::TempLimitChanged(v as u32),
                        can_tune,
                        t,
                    ),
                ]
                .spacing(3)
                .width(Length::Fill),
            ]
            .spacing(16),
            divider(t),
            section_kicker("Fan & Framerate Limit", t),
            row![
                column![
                    row![
                        text("Fan Speed").size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        segmented_bar(
                            vec![
                                seg_btn_state(
                                    "Auto",
                                    app.fan_mode_kind == 0,
                                    can_tune.then_some(Message::SetFanModeKind(0)),
                                    t
                                ),
                                seg_btn_state(
                                    "Curve",
                                    app.fan_mode_kind == 1,
                                    can_tune.then_some(Message::SetFanModeKind(1)),
                                    t
                                ),
                                seg_btn_state(
                                    "Manual",
                                    app.fan_mode_kind == 2,
                                    can_tune.then_some(Message::SetFanModeKind(2)),
                                    t
                                ),
                            ],
                            t,
                        ),
                        text(format!("{fan_duty}%"))
                            .size(12)
                            .font(MONO_FONT)
                            .color(val_color),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    matte_slider_state(
                        0..=100,
                        fan_duty as i32,
                        1,
                        |v| Message::FanDutyChanged(v as u32),
                        can_tune && app.fan_mode_kind == 2,
                        t,
                    ),
                ]
                .spacing(3)
                .width(Length::Fill),
                column![
                    row![
                        text("Global FPS Limit").size(12).color(t.text_primary),
                        container(text("")).width(Length::Fill),
                        text(if fps_lim == 0 {
                            "Uncapped".into()
                        } else {
                            format!("{fps_lim} FPS")
                        })
                        .size(12)
                        .font(MONO_FONT)
                        .color(if can_tune {
                            t.success_text
                        } else {
                            t.text_muted
                        }),
                    ]
                    .height(Length::Fixed(28.0))
                    .align_y(Alignment::Center),
                    matte_slider_state(
                        0..=360,
                        fps_lim as i32,
                        1,
                        |v| Message::FpsLimitChanged(v as u32),
                        can_tune,
                        t,
                    ),
                ]
                .spacing(3)
                .width(Length::Fill),
            ]
            .spacing(16),
            divider(t),
            row![
                row![
                    rounded_switch(
                        app.config.settings.apply_at_startup,
                        Message::ToggleStartupApply,
                        t
                    ),
                    text("Apply active profile at startup")
                        .size(12)
                        .color(t.text_secondary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                container(text("")).width(Length::Fill),
                btn_secondary("Reset", Message::ResetTune, t),
                btn_secondary(
                    format!("Save Slot {}", app.config.active_profile_slot),
                    Message::SaveActiveProfile,
                    t,
                ),
                btn_primary_state("Apply", (!ro).then_some(Message::ApplyTune), t),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(7)
        .width(Length::Fill)
        .height(Length::Fill),
        t,
    )
    .padding(Padding::from([14, 18]))
    .width(Length::FillPortion(8))
    .height(Length::Fill);

    let mut root = column![header].spacing(12).width(Length::Fill);
    if ro {
        root = root.push(
            container(
                row![
                    container(text(""))
                        .width(Length::Fixed(3.0))
                        .height(Length::Fixed(22.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(t.warn_text)),
                            border: Border {
                                radius: Radius::from(2.0),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    text(format!(
                        "Read-only display adapter ({}) — live CPU & RAM telemetry active. Clock, voltage, and fan tuning requires NVIDIA NVAPI, AMD ADLX, or Intel IGCL.",
                        app.gpu_name()
                    ))
                    .size(12)
                    .color(t.warn_text),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .padding(Padding::from([9, 12]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.96, 0.62, 0.04, 0.055))),
                border: Border {
                    radius: Radius::from(8.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }
    root.push(kpis)
        .push(
            row![profiles_card, tuning_card]
                .spacing(16)
                .height(Length::Fixed(486.0))
                .width(Length::Fill),
        )
        .into()
}
