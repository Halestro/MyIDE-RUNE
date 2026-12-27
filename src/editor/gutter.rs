use std::collections::HashSet;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding};

use crate::app::theme::Palette;
use crate::editor::EDITOR_LINE_HEIGHT;

/// Build the clickable line-number + breakpoint + current-debug-line gutter column.
pub fn view_gutter<'a, Message: Clone + 'a>(
    line_count: usize,
    cursor_line_1based: usize,
    breakpoints: &HashSet<usize>,
    disabled_breakpoints: &HashSet<usize>,
    paused_line_1based: Option<usize>,
    error_lines: &HashSet<usize>,
    palette: Palette,
    on_toggle_breakpoint: impl Fn(usize) -> Message + 'a,
) -> Element<'a, Message> {
    let lines = line_count.max(1);
    let mut rows = Vec::with_capacity(lines);

    for line in 1..=lines {
        let is_bp = breakpoints.contains(&line);
        let is_disabled = disabled_breakpoints.contains(&line);
        let is_paused = paused_line_1based == Some(line);
        let is_cursor = cursor_line_1based == line;
        let has_error = error_lines.contains(&line);

        let indicator: Element<'a, Message> = if is_paused && is_bp {
            text("◉")
                .size(11)
                .color(palette.debug_line_border)
                .into()
        } else if is_paused {
            text("▶")
                .size(10)
                .color(palette.debug_line_border)
                .into()
        } else if is_bp {
            text("●")
                .size(12)
                .color(palette.breakpoint)
                .into()
        } else if is_disabled {
            text("○")
                .size(11)
                .color(palette.fg_dim)
                .into()
        } else if has_error {
            text("×")
                .size(12)
                .color(palette.error)
                .into()
        } else {
            text(" ").size(11).into()
        };

        let num_color = if is_paused {
            palette.debug_line_border
        } else if has_error {
            palette.error
        } else if is_cursor {
            palette.fg
        } else {
            palette.fg_dim
        };

        let row_bg = if is_paused {
            palette.debug_line
        } else if is_cursor {
            palette.hover
        } else {
            Color::TRANSPARENT
        };

        let line_content = row![
            container(indicator)
                .width(14)
                .align_x(Alignment::Center)
                .align_y(Vertical::Center),
            text(format!("{line:>4}"))
                .font(Font::MONOSPACE)
                .size(12)
                .color(num_color),
        ]
        .spacing(2)
        .align_y(Alignment::Center)
        .height(Length::Fixed(EDITOR_LINE_HEIGHT));

        let btn = button(line_content)
            .on_press(on_toggle_breakpoint(line))
            .padding(Padding {
                top: 0.0,
                right: 6.0,
                bottom: 0.0,
                left: 4.0,
            })
            .width(Length::Fill)
            .style(move |_, status| {
                let bg = if matches!(status, button::Status::Hovered) {
                    palette.accent_soft
                } else {
                    row_bg
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: num_color,
                    border: Border {
                        color: if is_paused {
                            palette.debug_line_border
                        } else {
                            Color::TRANSPARENT
                        },
                        width: 0.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                }
            });

        rows.push(btn.into());
    }

    container(
        column(rows)
            .spacing(0)
            .padding(Padding {
                top: 8.0,
                right: 0.0,
                bottom: 8.0,
                left: 0.0,
            }),
    )
    .width(Length::Fixed(58.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(palette.gutter_bg)),
        border: Border {
            color: palette.border,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}
