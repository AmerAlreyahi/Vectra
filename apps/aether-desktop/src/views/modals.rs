//! Modal dialogs: Report an Issue (anonymized diagnostics) and Hardware Sensor Library.

use aether_ui_kit::{
    MONO_FONT, PaletteTokens, btn_primary, btn_secondary, matte_input, rounded_switch, seg_btn,
    segmented_bar, styled_scrollable, subtle_card,
};
use iced::widget::{column, container, row, text};
use iced::{Alignment, Element, Length, Padding};

use crate::state::{AetherApp, EXTRA_SENSORS, IssueType, Message};

pub(crate) fn report_issue_dialog<'a>(
    app: &'a AetherApp,
    t: PaletteTokens,
) -> Element<'a, Message> {
    column![
        column![
            text("Report an Issue").size(16).color(t.text_primary),
            text("Send a bug report, GPU detection issue, or feature request to GitHub.")
                .size(12)
                .color(t.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
        segmented_bar(
            vec![
                seg_btn(
                    "Bug Report",
                    app.issue_type == IssueType::Bug,
                    Message::SetIssueType(IssueType::Bug),
                    t
                ),
                seg_btn(
                    "GPU / Sensor",
                    app.issue_type == IssueType::Sensor,
                    Message::SetIssueType(IssueType::Sensor),
                    t
                ),
                seg_btn(
                    "Feature Request",
                    app.issue_type == IssueType::Feature,
                    Message::SetIssueType(IssueType::Feature),
                    t
                ),
            ],
            t,
        ),
        column![
            text("Summary").size(12).color(t.text_secondary),
            matte_input(
                "e.g. OSD not attaching to Vulkan game",
                &app.issue_title,
                Message::IssueTitleChanged,
                t
            ),
        ]
        .spacing(4),
        column![
            text("Details & Steps to Reproduce")
                .size(12)
                .color(t.text_secondary),
            matte_input(
                "Describe what happened and what you expected...",
                &app.issue_details,
                Message::IssueDetailsChanged,
                t
            ),
        ]
        .spacing(4),
        subtle_card(
            row![
                column![
                    text("Attach anonymized hardware diagnostics")
                        .size(12)
                        .color(t.text_primary),
                    text(app.diagnostics_line())
                        .size(11)
                        .font(MONO_FONT)
                        .color(t.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                rounded_switch(app.attach_diagnostics, Message::ToggleAttachDiagnostics, t),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
            t,
        ),
        row![
            container(text("")).width(Length::Fill),
            btn_secondary("Close", Message::CloseReportModal, t),
            btn_secondary("Save Report", Message::ExportReport, t),
            btn_primary("Open on GitHub", Message::OpenGithubIssue, t),
        ]
        .spacing(8)
        .width(Length::Fill),
    ]
    .spacing(12)
    .padding(Padding::from([18, 20]))
    .width(Length::Fill)
    .into()
}

pub(crate) fn add_sensors_dialog<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let q = app.sensor_library_search.to_ascii_lowercase();
    let cats = [
        ("gpu0", "GPU"),
        ("vram", "Memory & VRAM"),
        ("cpu", "CPU"),
        ("perf", "Performance & Frametime"),
        ("sys", "System & Network"),
    ];

    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for (cat_id, cat_label) in cats {
        let mut group_items: Vec<Element<'a, Message>> = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for s in app.sensors.iter().filter(|s| s.cat_id == cat_id) {
            seen.insert(s.id.as_str());
            if !q.is_empty()
                && !s.name.to_ascii_lowercase().contains(&q)
                && !s.source.to_ascii_lowercase().contains(&q)
                && !cat_label.to_ascii_lowercase().contains(&q)
            {
                continue;
            }
            let src = if s.cat_id == "gpu0" || s.cat_id == "vram" {
                app.gpu_source_label()
            } else {
                s.source.as_str()
            };
            let action = if s.in_osd {
                btn_secondary("Added", Message::ToggleSensorOsd(s.id.clone()), t)
            } else {
                btn_primary("+ Add", Message::ToggleSensorOsd(s.id.clone()), t)
            };
            group_items.push(
                subtle_card(
                    row![
                        column![
                            text(&s.name).size(13.5).color(t.text_primary),
                            text(format!("{src} · {}", s.unit))
                                .size(11)
                                .font(MONO_FONT)
                                .color(t.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        action,
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                    t,
                )
                .padding(Padding::from([10, 14]))
                .width(Length::Fill)
                .into(),
            );
        }

        for d in EXTRA_SENSORS
            .iter()
            .filter(|d| d.cat_id == cat_id && !seen.contains(d.id))
        {
            if !q.is_empty()
                && !d.name.to_ascii_lowercase().contains(&q)
                && !d.source.to_ascii_lowercase().contains(&q)
                && !cat_label.to_ascii_lowercase().contains(&q)
            {
                continue;
            }
            group_items.push(
                subtle_card(
                    row![
                        column![
                            text(d.name).size(13.5).color(t.text_primary),
                            text(format!("{} · {}", d.source, d.unit))
                                .size(11)
                                .font(MONO_FONT)
                                .color(t.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        btn_primary("+ Add", Message::AddExtraSensor(d.id.into()), t),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                    t,
                )
                .padding(Padding::from([10, 14]))
                .width(Length::Fill)
                .into(),
            );
        }

        if !group_items.is_empty() {
            rows.push(
                container(aether_ui_kit::section_kicker(cat_label, t))
                    .padding(Padding {
                        top: if rows.is_empty() { 0.0 } else { 8.0 },
                        right: 0.0,
                        bottom: 2.0,
                        left: 2.0,
                    })
                    .into(),
            );
            rows.extend(group_items);
        }
    }

    let body: Element<'a, Message> = if rows.is_empty() {
        container(
            text("No sensors match your search.")
                .size(13)
                .color(t.text_muted),
        )
        .width(Length::Fill)
        .padding(Padding::from([28, 12]))
        .align_x(Alignment::Center)
        .into()
    } else {
        styled_scrollable(column(rows).spacing(7).width(Length::Fill), t)
            .height(Length::Fixed(380.0))
            .into()
    };

    column![
        row![
            column![
                text("Add Hardware Sensors").size(18).color(t.text_primary),
                text(
                    "Choose GPU, VRAM, CPU, frametime, and extended telemetry to show in your OSD."
                )
                .size(12.5)
                .color(t.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill),
            btn_secondary("Done", Message::CloseAddSensorsModal, t),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
        matte_input(
            "Search GPU, VRAM, CPU, FPS, PCIe, latency...",
            &app.sensor_library_search,
            Message::SensorLibrarySearchChanged,
            t
        ),
        body,
    ]
    .spacing(12)
    .padding(Padding::from([20, 22]))
    .width(Length::Fill)
    .into()
}
