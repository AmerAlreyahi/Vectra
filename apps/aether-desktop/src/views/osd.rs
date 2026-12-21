//! Unified OSD & Sensors Studio view (locked v9 layout).

use aether_core::{OsdPaletteId, OsdPosition};
use aether_ui_kit::{
    DragReorderList, Icon, MONO_FONT, PaletteTokens, RADIUS_CONTROL, RADIUS_PILL, btn_primary,
    btn_secondary, card, icon, inter_weight, matte_input, matte_slider, pill_tab, rounded_dropdown,
    rounded_switch, section_kicker, seg_btn, segmented_bar, styled_scrollable, subtle_card,
};
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::{button, canvas, column, container, row, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use super::osd_scene::{
    FrametimePreviewCanvas, SceneBackdrop, palette_colors, preview_metric_values,
};
use crate::state::{AetherApp, InspectorTab, Message, OsdLayoutPreset, OsdScene};

pub(crate) fn view<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let poll_options = ["250 ms", "500 ms", "1000 ms", "2000 ms"];
    let cur_poll = match app.config.settings.poll_interval_ms {
        250 => "250 ms",
        1000 => "1000 ms",
        2000 => "2000 ms",
        _ => "500 ms",
    };

    let header = row![
        column![
            text("OSD & Sensors")
                .size(24)
                .font(inter_weight(Weight::Semibold))
                .color(t.text_primary),
            text("Toggle hardware sensors by device, drag to arrange overlay rows, and style your live in-game HUD.")
                .size(13)
                .color(t.text_secondary),
        ]
        .spacing(4)
        .width(Length::Fill),
        text("Poll rate:").size(12).color(t.text_muted),
        rounded_dropdown(poll_options, Some(cur_poll), |s| Message::SetPollRateLabel(s.to_string()), t),
        btn_primary("+ Add sensors", Message::OpenAddSensorsModal, t),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    // Live Preview
    let (_pal_name, grp_col, val_col, fps_col, bg_col) = palette_colors(app.config.osd.palette);
    let scene_canvas = canvas(SceneBackdrop {
        bright: app.osd_scene == OsdScene::Bright,
        position: app.config.osd.position,
    })
    .width(Length::Fill)
    .height(Length::Fixed(128.0));
    let pos_label = match app.config.osd.position {
        OsdPosition::TopRight => "Top Right",
        OsdPosition::BottomLeft => "Bottom Left",
        OsdPosition::BottomRight => "Bottom Right",
        _ => "Top Left",
    };
    let pos_options = ["Top Left", "Top Right", "Bottom Left", "Bottom Right"];

    let pm = preview_metric_values(&app.snapshot);
    let fs = (app.config.osd.font_size as f32).clamp(10.0, 20.0);

    let osd_box_content: Element<'a, Message> = match app.osd_layout {
        OsdLayoutPreset::FpsOnly => row![
            text(pm.fps_num.clone())
                .size(fs + 6.0)
                .font(MONO_FONT)
                .color(fps_col),
            text("FPS")
                .size((fs - 1.0).max(9.5))
                .font(MONO_FONT)
                .color(grp_col),
        ]
        .spacing(6)
        .align_y(Alignment::End)
        .into(),
        OsdLayoutPreset::TopBar => row![
            text("GPU0").size(fs).font(MONO_FONT).color(grp_col),
            text(pm.gpu_line.clone())
                .size(fs)
                .font(MONO_FONT)
                .color(val_col),
            text("MEM").size(fs).font(MONO_FONT).color(grp_col),
            text(pm.vram_line.clone())
                .size(fs)
                .font(MONO_FONT)
                .color(val_col),
            text("CPU").size(fs).font(MONO_FONT).color(grp_col),
            text(pm.cpu_line.clone())
                .size(fs)
                .font(MONO_FONT)
                .color(val_col),
            text(format!("{} FPS", pm.fps_num))
                .size(fs)
                .font(MONO_FONT)
                .color(fps_col),
        ]
        .spacing(12)
        .into(),
        OsdLayoutPreset::BenchGraph => column![
            row![
                container(text("GPU0").size(fs).font(MONO_FONT).color(grp_col))
                    .width(Length::Fixed(52.0)),
                text(pm.gpu_line.clone())
                    .size(fs)
                    .font(MONO_FONT)
                    .color(val_col),
            ]
            .spacing(8),
            row![
                container(text("FPS").size(fs).font(MONO_FONT).color(grp_col))
                    .width(Length::Fixed(52.0)),
                text(pm.perf_line.clone())
                    .size(fs)
                    .font(MONO_FONT)
                    .color(fps_col),
            ]
            .spacing(8),
            row![
                canvas(FrametimePreviewCanvas {
                    line_color: fps_col,
                })
                .width(Length::Fixed(148.0))
                .height(Length::Fixed(28.0)),
                text(pm.ft_ms_label.clone())
                    .size((fs - 1.0).max(9.5))
                    .font(MONO_FONT)
                    .color(grp_col),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(5)
        .into(),
        _ => {
            let mut preview_rows: Vec<Element<'a, Message>> = Vec::new();
            for (idx, g) in app.config.osd.groups.iter().enumerate() {
                let (vals, col) = match g.id.as_str() {
                    "gpu0" => (pm.gpu_line.clone(), val_col),
                    "vram" => (pm.vram_line.clone(), val_col),
                    "cpu" => (pm.cpu_line.clone(), val_col),
                    "perf" => (pm.perf_line.clone(), fps_col),
                    _ => (format!("{} metrics", g.metrics.len()), val_col),
                };
                preview_rows.push(
                    row![
                        container(text(&g.label).size(fs).font(MONO_FONT).color(grp_col))
                            .width(Length::Fixed(52.0)),
                        text(vals).size(fs).font(MONO_FONT).color(col),
                    ]
                    .spacing(8)
                    .into(),
                );
                if g.divider_after && idx + 1 < app.config.osd.groups.len() {
                    let div_col =
                        if !app.config.osd.show_background && app.osd_scene == OsdScene::Bright {
                            Color::from_rgba(0.08, 0.12, 0.18, 0.24)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.24)
                        };
                    preview_rows.push(
                        container(text(""))
                            .width(Length::Fill)
                            .height(Length::Fixed(1.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(div_col)),
                                ..Default::default()
                            })
                            .into(),
                    );
                }
            }
            let compact_w = (fs / 12.0) * 296.0;
            column(preview_rows)
                .spacing(4)
                .width(Length::Fixed(compact_w))
                .into()
        }
    };

    let osd_opacity = (app.config.osd.opacity_pct as f32) / 100.0;
    let fill_color = Color {
        a: osd_opacity,
        ..bg_col
    };
    let show_shadow = app.config.osd.show_shadow;
    let osd_box = container(osd_box_content)
        .padding(app.config.osd.padding_px as u16)
        .style(move |_| container::Style {
            background: app
                .config
                .osd
                .show_background
                .then_some(Background::Color(fill_color)),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                width: if app.config.osd.show_background {
                    1.0
                } else {
                    0.0
                },
                radius: Radius::from(app.config.osd.border_radius_px as f32),
            },
            shadow: if show_shadow {
                iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.30),
                    offset: iced::Vector::new(0.0, 2.0),
                    blur_radius: 0.0,
                }
            } else {
                iced::Shadow::default()
            },
            ..Default::default()
        });

    let (align_x, align_y) = match app.config.osd.position {
        OsdPosition::TopRight => (Alignment::End, Alignment::Start),
        OsdPosition::BottomLeft => (Alignment::Start, Alignment::End),
        OsdPosition::BottomRight => (Alignment::End, Alignment::End),
        _ => (Alignment::Start, Alignment::Start),
    };

    let viewport = container(stack![
        scene_canvas,
        container(osd_box)
            .width(Length::Fill)
            .height(Length::Fixed(128.0))
            .padding(14)
            .align_x(align_x)
            .align_y(align_y),
    ])
    .width(Length::Fill)
    .height(Length::Fixed(128.0))
    .clip(true)
    .style(move |_| container::Style {
        border: Border {
            color: t.border_card,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        ..Default::default()
    });

    let theme_pill = |pal: OsdPaletteId| -> Element<'a, Message> {
        let (name, swatch, _, _, _) = palette_colors(pal);
        let active = app.config.osd.palette == pal;
        button(
            row![
                container(text(""))
                    .width(Length::Fixed(7.0))
                    .height(Length::Fixed(7.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(swatch)),
                        border: Border {
                            radius: Radius::from(RADIUS_PILL),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                text(name).size(12).color(if active {
                    t.accent_text
                } else {
                    t.text_secondary
                }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([5, 11]))
        .on_press(Message::SetOsdPalette(pal))
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if active {
                t.accent_soft
            } else if matches!(status, button::Status::Hovered) {
                t.bg_hover
            } else {
                Color::TRANSPARENT
            })),
            border: Border {
                color: if active { t.accent } else { t.border_subtle },
                width: 1.0,
                radius: Radius::from(RADIUS_PILL),
            },
            text_color: if active {
                t.accent_text
            } else {
                t.text_secondary
            },
            ..Default::default()
        })
        .into()
    };

    let sample_suffix = if pm.using_sample { " · sample" } else { "" };
    let palette_strip = row![
        text("OSD Theme:").size(12).color(t.text_muted),
        theme_pill(OsdPaletteId::Aether),
        theme_pill(OsdPaletteId::ClassicRtss),
        theme_pill(OsdPaletteId::Monochrome),
        theme_pill(OsdPaletteId::Tactical),
        theme_pill(OsdPaletteId::AmberPro),
        container(text("")).width(Length::Fill),
        text(match app.config.osd.position {
            OsdPosition::Custom { x, y } => format!("{x}, {y} px"),
            OsdPosition::TopRight => "Top Right".into(),
            OsdPosition::BottomLeft => "Bottom Left".into(),
            OsdPosition::BottomRight => "Bottom Right".into(),
            OsdPosition::TopLeft => "20, 20 px".into(),
        })
        .size(12)
        .font(MONO_FONT)
        .color(t.text_muted),
        text(format!(
            "·  {} active{sample_suffix}",
            app.active_sensor_count()
        ))
        .size(12)
        .font(MONO_FONT)
        .color(t.text_secondary),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let preview_card = card(
        column![
            row![
                section_kicker("Live Preview", t),
                segmented_bar(
                    vec![
                        seg_btn(
                            "Compact",
                            app.osd_layout == OsdLayoutPreset::Compact,
                            Message::SetOsdLayout(OsdLayoutPreset::Compact),
                            t
                        ),
                        seg_btn(
                            "Top Bar",
                            app.osd_layout == OsdLayoutPreset::TopBar,
                            Message::SetOsdLayout(OsdLayoutPreset::TopBar),
                            t
                        ),
                        seg_btn(
                            "Bench + Graph",
                            app.osd_layout == OsdLayoutPreset::BenchGraph,
                            Message::SetOsdLayout(OsdLayoutPreset::BenchGraph),
                            t
                        ),
                        seg_btn(
                            "FPS Only",
                            app.osd_layout == OsdLayoutPreset::FpsOnly,
                            Message::SetOsdLayout(OsdLayoutPreset::FpsOnly),
                            t
                        ),
                    ],
                    t,
                ),
                container(text("")).width(Length::Fill),
                rounded_dropdown(
                    pos_options,
                    Some(pos_label),
                    |s| Message::SetOsdPosition(s.to_string()),
                    t
                ),
                segmented_bar(
                    vec![
                        seg_btn(
                            "Dark",
                            app.osd_scene == OsdScene::Dark,
                            Message::SetOsdScene(OsdScene::Dark),
                            t
                        ),
                        seg_btn(
                            "Bright",
                            app.osd_scene == OsdScene::Bright,
                            Message::SetOsdScene(OsdScene::Bright),
                            t
                        ),
                    ],
                    t,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            viewport,
            palette_strip,
        ]
        .spacing(12)
        .width(Length::Fill),
        t,
    )
    .width(Length::Fill);

    // Bottom Left: Hardware Sensors by Device Tree
    let cpu_cat_title = if app.snapshot.cpu.name.is_empty() {
        "CPU".to_string()
    } else {
        format!("CPU · {}", app.snapshot.cpu.name)
    };
    let cats = [
        ("gpu0", format!("GPU 0 · {}", app.gpu_name())),
        ("vram", "Memory & VRAM".to_string()),
        ("cpu", cpu_cat_title),
        ("perf", "Performance · Frametime".to_string()),
        ("sys", "System & Network".to_string()),
    ];
    let q = app.sensor_search.to_ascii_lowercase();
    let mut tree_rows: Vec<Element<'a, Message>> = Vec::new();
    for (cat_id, cat_title) in cats {
        if app.sensor_filter != "all"
            && app.sensor_filter != "active"
            && app.sensor_filter != cat_id
        {
            continue;
        }
        let items: Vec<_> = app
            .sensors
            .iter()
            .filter(|s| s.cat_id == cat_id)
            .filter(|s| app.sensor_filter != "active" || s.in_osd)
            .filter(|s| q.is_empty() || s.name.to_ascii_lowercase().contains(&q))
            .collect();
        if items.is_empty() && !q.is_empty() {
            continue;
        }
        let collapsed = app.collapsed_cats.iter().any(|c| c == cat_id);
        let cat_any_on = items.iter().any(|s| s.in_osd);
        let arrow_icon = if collapsed {
            Icon::ChevronDown
        } else {
            Icon::ChevronUp
        };
        tree_rows.push(
            container(
                row![
                    button(
                        row![
                            icon(arrow_icon, 13.0).color(t.text_muted),
                            text(cat_title)
                                .size(12)
                                .wrapping(iced::widget::text::Wrapping::None)
                                .color(t.text_primary),
                            container(text("")).width(Length::Fill),
                            text(format!("{} sensors", items.len()))
                                .size(11)
                                .wrapping(iced::widget::text::Wrapping::None)
                                .color(t.text_muted),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .padding(Padding::from([8, 4]))
                    .on_press(Message::ToggleCategoryCollapse(cat_id.into()))
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(t.bg_hover))
                        } else {
                            None
                        },
                        border: Border {
                            radius: Radius::from(RADIUS_CONTROL - 2.0),
                            ..Default::default()
                        },
                        text_color: t.text_primary,
                        ..Default::default()
                    }),
                    rounded_switch(cat_any_on, Message::ToggleCategoryAllOsd(cat_id.into()), t),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .padding(Padding::from([0, 12]))
            .style(move |_| container::Style {
                background: Some(Background::Color(t.bg_card_subtle)),
                border: Border {
                    radius: Radius::from(RADIUS_CONTROL),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into(),
        );
        if !collapsed {
            for s in items {
                let selected = s.id == app.selected_sensor_id;
                let id_sel = s.id.clone();
                let id_tog = s.id.clone();
                tree_rows.push(
                    container(
                        row![
                            button(
                                row![
                                    text(&s.name).size(12).color(if selected {
                                        t.text_primary
                                    } else {
                                        t.text_secondary
                                    }),
                                    container(text("")).width(Length::Fill),
                                    text(if s.cat_id == "gpu0" || s.cat_id == "vram" {
                                        app.gpu_source_label()
                                    } else {
                                        s.source.as_str()
                                    })
                                    .size(10)
                                    .font(MONO_FONT)
                                    .wrapping(iced::widget::text::Wrapping::None)
                                    .color(t.text_muted),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center)
                                .width(Length::Fill),
                            )
                            .width(Length::Fill)
                            .padding(Padding::from([6, 4]))
                            .on_press(Message::SelectSensor(id_sel))
                            .style(move |_, status| button::Style {
                                background: if matches!(status, button::Status::Hovered) {
                                    Some(Background::Color(t.bg_hover))
                                } else {
                                    None
                                },
                                border: Border {
                                    radius: Radius::from(6.0),
                                    ..Default::default()
                                },
                                text_color: t.text_primary,
                                ..Default::default()
                            }),
                            rounded_switch(s.in_osd, Message::ToggleSensorOsd(id_tog), t),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .padding(Padding::from([0, 12]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if selected {
                            t.bg_active_row
                        } else {
                            Color::TRANSPARENT
                        })),
                        border: Border {
                            radius: Radius::from(6.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into(),
                );
            }
        }
    }

    let sensor_card = card(
        column![
            row![
                section_kicker("Hardware Sensors by Device", t),
                container(text("")).width(Length::Fill),
                btn_secondary("Expand all", Message::ExpandAllCategories, t),
                btn_secondary("Collapse all", Message::CollapseAllCategories, t),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            matte_input(
                "Filter sensors (GPU 0, VRAM, CPU, FPS)...",
                &app.sensor_search,
                Message::SetSensorSearch,
                t
            ),
            row![
                pill_tab(
                    "All",
                    app.sensor_filter == "all",
                    Message::SetSensorFilter("all".into()),
                    t
                ),
                pill_tab(
                    "Active",
                    app.sensor_filter == "active",
                    Message::SetSensorFilter("active".into()),
                    t
                ),
                pill_tab(
                    "GPU 0",
                    app.sensor_filter == "gpu0",
                    Message::SetSensorFilter("gpu0".into()),
                    t
                ),
                pill_tab(
                    "VRAM",
                    app.sensor_filter == "vram",
                    Message::SetSensorFilter("vram".into()),
                    t
                ),
                pill_tab(
                    "CPU",
                    app.sensor_filter == "cpu",
                    Message::SetSensorFilter("cpu".into()),
                    t
                ),
                pill_tab(
                    "FPS",
                    app.sensor_filter == "perf",
                    Message::SetSensorFilter("perf".into()),
                    t
                ),
            ]
            .spacing(5),
            styled_scrollable(column(tree_rows).spacing(4).width(Length::Fill), t)
                .height(Length::Fill),
        ]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill),
        t,
    )
    .width(Length::FillPortion(7))
    .height(Length::Fill);

    // Bottom Right: 3-Tab Inspector
    let insp_tabs = segmented_bar(
        vec![
            seg_btn(
                "Sensor",
                app.inspector_tab == InspectorTab::Sensor,
                Message::SetInspectorTab(InspectorTab::Sensor),
                t,
            ),
            seg_btn(
                "OSD Rows",
                app.inspector_tab == InspectorTab::Rows,
                Message::SetInspectorTab(InspectorTab::Rows),
                t,
            ),
            seg_btn(
                "Overlay Style",
                app.inspector_tab == InspectorTab::Style,
                Message::SetInspectorTab(InspectorTab::Style),
                t,
            ),
        ],
        t,
    );

    let insp_body: Element<'a, Message> = match app.inspector_tab {
        InspectorTab::Sensor => {
            let sel = app
                .sensors
                .iter()
                .find(|s| s.id == app.selected_sensor_id)
                .unwrap_or(&app.sensors[0]);
            let modes = [
                "Text Only",
                "Text + Meter Bar",
                "Sparkline Only",
                "Text + Sparkline",
            ];
            let src_label = if sel.cat_id == "gpu0" || sel.cat_id == "vram" {
                app.gpu_source_label()
            } else {
                sel.source.as_str()
            };
            let unit_lbl = if sel.unit == "C" {
                "°C"
            } else {
                sel.unit.as_str()
            };
            column![
                text(&sel.name).size(15).color(t.text_primary),
                text(format!("Source: {src_label} · Unit: {unit_lbl}"))
                    .size(12)
                    .color(t.text_muted),
                column![
                    text("Display Mode").size(12).color(t.text_secondary),
                    rounded_dropdown(
                        modes,
                        Some(sel.display_mode.as_str()),
                        |m| Message::SetSensorDisplayMode(m.to_string()),
                        t
                    ),
                ]
                .spacing(5),
                row![
                    text("Show in OSD").size(12).color(t.text_primary),
                    container(text("")).width(Length::Fill),
                    rounded_switch(sel.in_osd, Message::ToggleSensorOsd(sel.id.clone()), t),
                ]
                .align_y(Alignment::Center)
                .width(Length::Fill),
                row![
                    text("Pin readout to System Tray")
                        .size(12)
                        .color(t.text_primary),
                    container(text("")).width(Length::Fill),
                    rounded_switch(sel.in_tray, Message::ToggleSensorTray(sel.id.clone()), t),
                ]
                .align_y(Alignment::Center)
                .width(Length::Fill),
                subtle_card(
                    text("OSD color palette is configured in the OSD Theme strip above.")
                        .size(11)
                        .color(t.text_muted),
                    t,
                ),
            ]
            .spacing(12)
            .width(Length::Fill)
            .into()
        }
        InspectorTab::Rows => {
            let metric_label = |id: &str| -> &'static str {
                match id {
                    "gpu_temp" => "Temp",
                    "gpu_hotspot" => "Hotspot",
                    "gpu_usage" => "Usage",
                    "gpu_clock" => "Core Clock",
                    "gpu_power" => "Power",
                    "gpu_volt" => "Voltage",
                    "gpu_fan_pct" => "Fan %",
                    "gpu_fan_rpm" => "Fan RPM",
                    "vram" => "VRAM Usage",
                    "vram_clock" => "VRAM Clock",
                    "vram_temp" => "VRAM Temp",
                    "sys_ram" => "System RAM",
                    "cpu_temp" => "Package Temp",
                    "cpu_usage" => "Usage",
                    "cpu_power" => "Power",
                    "cpu_clock" => "Clock",
                    "fps" => "Framerate",
                    "frametime" => "Frametime",
                    "fps_1low" => "1% Low",
                    "fps_01low" => "0.1% Low",
                    "gpu_busy" => "GPU Busy",
                    "net_down" => "Download",
                    "clock_time" => "Time",
                    _ => "Metric",
                }
            };
            let row_items: Vec<Element<'a, Message>> = app
                .config
                .osd
                .groups
                .iter()
                .enumerate()
                .map(|(i, g)| {
                    let count = g.metrics.len();
                    let chips: Vec<Element<'a, Message>> = g
                        .metrics
                        .iter()
                        .map(|mid| {
                            let is_sel = app.selected_sensor_id == *mid;
                            button(
                                row![
                                    container(text(""))
                                        .width(Length::Fixed(6.0))
                                        .height(Length::Fixed(6.0))
                                        .style(move |_| container::Style {
                                            background: Some(Background::Color(if is_sel {
                                                t.accent
                                            } else {
                                                t.text_muted
                                            })),
                                            border: Border {
                                                radius: Radius::from(99.0),
                                                ..Default::default()
                                            },
                                            ..Default::default()
                                        }),
                                    text(metric_label(mid)).size(11).color(if is_sel {
                                        t.accent_text
                                    } else {
                                        t.text_primary
                                    }),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .padding(Padding::from([4, 9]))
                            .on_press(Message::SelectSensor(mid.clone()))
                            .style(move |_, status| button::Style {
                                background: Some(Background::Color(if is_sel {
                                    t.bg_active_row
                                } else if matches!(status, button::Status::Hovered) {
                                    t.bg_hover
                                } else {
                                    t.bg_input
                                })),
                                border: Border {
                                    color: if is_sel { t.accent } else { t.border_card },
                                    width: 1.0,
                                    radius: Radius::from(RADIUS_PILL),
                                },
                                text_color: t.text_primary,
                                ..Default::default()
                            })
                            .into()
                        })
                        .collect();

                    subtle_card(
                        column![
                            row![
                                icon(Icon::Grip, 13.0).color(t.text_muted),
                                text(&g.label).size(12).font(MONO_FONT).color(t.accent_text),
                                text(format!("{count}"))
                                    .size(11)
                                    .font(MONO_FONT)
                                    .color(t.text_muted),
                                container(text("")).width(Length::Fill),
                                text("Div").size(10.5).color(t.text_muted),
                                rounded_switch(
                                    g.divider_after,
                                    Message::ToggleOsdGroupDivider(i),
                                    t,
                                ),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center)
                            .width(Length::Fill),
                            iced::widget::Row::with_children(chips).spacing(6).wrap(),
                        ]
                        .spacing(5)
                        .width(Length::Fill),
                        t,
                    )
                    .padding(Padding::from([6, 12]))
                    .width(Length::Fill)
                    .into()
                })
                .collect();

            column![
                text("Drag group headers to reorder HUD rows.")
                    .size(11)
                    .color(t.text_muted),
                DragReorderList::new(row_items, 5.0, t, Message::ReorderOsdGroup),
            ]
            .spacing(10)
            .width(Length::Fill)
            .into()
        }
        InspectorTab::Style => column![
            column![
                row![
                    text("Background Opacity").size(12).color(t.text_primary),
                    container(text("")).width(Length::Fill),
                    text(format!("{}%", app.config.osd.opacity_pct))
                        .size(12)
                        .font(MONO_FONT)
                        .color(t.text_secondary),
                ],
                matte_slider(
                    0..=100,
                    app.config.osd.opacity_pct as i32,
                    2,
                    |v| Message::SetOsdOpacity(v as u8),
                    t
                ),
            ]
            .spacing(5),
            column![
                row![
                    text("Font Size").size(12).color(t.text_primary),
                    container(text("")).width(Length::Fill),
                    text(format!("{} px", app.config.osd.font_size))
                        .size(12)
                        .font(MONO_FONT)
                        .color(t.text_secondary),
                ],
                matte_slider(
                    10..=20,
                    app.config.osd.font_size as i32,
                    1,
                    |v| Message::SetOsdFontSize(v as u8),
                    t
                ),
            ]
            .spacing(5),
            column![
                row![
                    text("Inner Padding").size(12).color(t.text_primary),
                    container(text("")).width(Length::Fill),
                    text(format!("{} px", app.config.osd.padding_px))
                        .size(12)
                        .font(MONO_FONT)
                        .color(t.text_secondary),
                ],
                matte_slider(
                    4..=18,
                    app.config.osd.padding_px as i32,
                    1,
                    |v| Message::SetOsdPadding(v as u8),
                    t
                ),
            ]
            .spacing(5),
            column![
                row![
                    text("Corner Radius").size(12).color(t.text_primary),
                    container(text("")).width(Length::Fill),
                    text(format!("{} px", app.config.osd.border_radius_px))
                        .size(12)
                        .font(MONO_FONT)
                        .color(t.text_secondary),
                ],
                matte_slider(
                    0..=14,
                    app.config.osd.border_radius_px as i32,
                    1,
                    |v| Message::SetOsdRadius(v as u8),
                    t
                ),
            ]
            .spacing(5),
            row![
                text("Background Fill").size(12).color(t.text_primary),
                container(text("")).width(Length::Fill),
                rounded_switch(app.config.osd.show_background, Message::ToggleOsdFill, t),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
            row![
                text("Drop Shadow").size(12).color(t.text_primary),
                container(text("")).width(Length::Fill),
                rounded_switch(app.config.osd.show_shadow, Message::ToggleOsdShadow, t),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill)
        .into(),
    };

    let inspector_card = card(
        column![
            insp_tabs,
            styled_scrollable(insp_body, t).height(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill),
        t,
    )
    .width(Length::FillPortion(5))
    .height(Length::Fill);

    column![
        header,
        preview_card,
        row![sensor_card, inspector_card]
            .spacing(16)
            .height(Length::Fill)
            .width(Length::Fill),
    ]
    .spacing(14)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
