//! Modal dialogs: Report an Issue (anonymized diagnostics) and Hardware Sensor Library.

use aether_ui_kit::{
    MONO_FONT, PaletteTokens, btn_primary, btn_secondary, matte_input, rounded_switch, seg_btn,
    segmented_bar, subtle_card,
};
use iced::widget::{column, container, row, scrollable, text};
use iced::{Alignment, Element, Length, Padding};

use crate::state::{AetherApp, EXTRA_SENSORS, IssueType, Message};

pub(crate) fn report_issue_dialog<'a>(
    app: &'a AetherApp,
    t: PaletteTokens,
) -> Element<'a, Message> {
    column![
        row![
            column![
                text("Report an Issue").size(16).color(t.text_primary),
                text("Send a bug report, GPU detection issue, or feature request to GitHub.")
                    .size(12)
                    .color(t.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            btn_secondary("Close", Message::CloseReportModal, t),
        ]
        .align_y(Alignment::Center)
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
    let rows: Vec<Element<'a, Message>> = EXTRA_SENSORS
        .iter()
        .filter(|d| {
            q.is_empty()
                || d.name.to_ascii_lowercase().contains(&q)
                || d.source.to_ascii_lowercase().contains(&q)
        })
        .map(|d| {
            let added = app.sensors.iter().any(|s| s.id == d.id);
            subtle_card(
                row![
                    column![
                        text(d.name).size(12).color(t.text_primary),
                        text(format!("{} · {}", d.source, d.unit))
                            .size(10)
                            .font(MONO_FONT)
                            .color(t.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    if added {
                        text("Added").size(11).color(t.success_text).into()
                    } else {
                        btn_primary("+ Add", Message::AddExtraSensor(d.id.into()), t)
                    },
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill),
                t,
            )
            .width(Length::Fill)
            .into()
        })
        .collect();

    column![
        row![
            column![
                text("Hardware Sensor Library")
                    .size(16)
                    .color(t.text_primary),
                text("Add deeper NVAPI, PresentMon ETW, PawnIO, and NVMe/OS telemetry.")
                    .size(12)
                    .color(t.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            btn_secondary("Done", Message::CloseAddSensorsModal, t),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
        matte_input(
            "Search PCIe, NVENC, Latency, VRM, NVMe...",
            &app.sensor_library_search,
            Message::SensorLibrarySearchChanged,
            t
        ),
        scrollable(column(rows).spacing(8).width(Length::Fill)).height(Length::Fixed(320.0)),
    ]
    .spacing(12)
    .padding(Padding::from([18, 20]))
    .width(Length::Fill)
    .into()
}
