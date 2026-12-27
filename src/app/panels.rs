//! Welcome screen and bottom-panel views: terminal, problems, debug console, output.

use iced::alignment::{Alignment, Vertical};
use iced::font::Weight;
use iced::widget::text::{LineHeight, Span};
use iced::widget::{
    button, column, container, rich_text, row, scrollable, span, text, text_input, Column, Row,
    Space,
};
use iced::{Background, Border, Color, Element, Fill, Font, Length, Padding, Pixels, Theme};

use crate::app::icons::{icon, Icon};
use crate::app::theme::{
    accent_button_style, ghost_button_style, rounded_panel_style, scrollable_style,
    terminal_input_style, tree_row_style, Palette,
};
use crate::app::{
    App, LogKind, LogLine, Message, DEBUG_CONSOLE_SCROLL_ID, OUTPUT_SCROLL_ID,
    TERMINAL_INPUT_ID, TERMINAL_SCROLL_ID,
};
use crate::debugger::DiagnosticSeverity;

pub fn log_color(kind: LogKind, palette: Palette) -> Color {
    match kind {
        LogKind::Stdout => palette.fg,
        LogKind::Stderr => palette.error,
        LogKind::Info => palette.info,
        LogKind::Success => palette.success,
        LogKind::System => palette.fg_muted,
    }
}

fn bold_font() -> Font {
    Font {
        weight: Weight::Bold,
        ..Font::DEFAULT
    }
}

fn mono_font() -> Font {
    Font::MONOSPACE
}

// ---------------------------------------------------------------------------------------------
// Welcome screen
// ---------------------------------------------------------------------------------------------

fn action_card<'a>(
    title: &'a str,
    subtitle: &'a str,
    icon_kind: Icon,
    accent: Color,
    palette: Palette,
    message: Message,
) -> Element<'a, Message> {
    let body = row![
        container(icon(icon_kind, 18.0, accent))
            .padding(8)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.14, ..accent })),
                border: Border {
                    radius: 6.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        column![
            text(title).size(13.5).font(bold_font()).color(palette.fg),
            text(subtitle).size(11.5).color(palette.fg_dim),
        ]
        .spacing(1)
        .align_x(Alignment::Start),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .padding([10, 12]);

    button(body)
        .on_press(message)
        .width(Fill)
        .style(move |_, status| {
            let bg = match status {
                button::Status::Hovered => palette.hover,
                button::Status::Pressed => palette.accent_soft,
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: palette.fg,
                border: Border {
                    color: palette.border,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

pub fn welcome_view(app: &App, palette: Palette) -> Element<'_, Message> {
    let logo = container(icon(Icon::Rune, 44.0, palette.accent))
        .padding(16)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.accent_soft)),
            border: Border {
                color: Color { a: 0.4, ..palette.accent },
                width: 1.0,
                radius: 16.0.into(),
            },
            ..Default::default()
        });

    let hero = column![
        logo,
        text("Rune Studio")
            .size(32)
            .font(bold_font())
            .color(palette.fg),
        text("A native, VS Code-style IDE built with iced and the Rune VM")
            .size(13.5)
            .color(palette.fg_muted),
    ]
    .spacing(10)
    .align_x(Alignment::Center);

    let start_card = container(
        column![
            text("Start")
                .size(11.0)
                .font(bold_font())
                .color(palette.fg_muted),
            action_card(
                "New Rune Script",
                "Create an untitled .rn buffer · Ctrl+N",
                Icon::NewFile,
                palette.success,
                palette,
                Message::MenuAction(crate::app::actions::Command::NewFile),
            ),
            action_card(
                "Open File…",
                "Open a file from disk · Ctrl+O",
                Icon::File,
                palette.info,
                palette,
                Message::OpenFileDialog,
            ),
            action_card(
                "Open Folder…",
                "Switch the workspace root",
                Icon::FolderOpen,
                palette.warning,
                palette,
                Message::OpenFolderDialog,
            ),
            action_card(
                "Run Active Script",
                "Execute with the Rune VM · Ctrl+F5",
                Icon::Play,
                palette.accent,
                palette,
                Message::RunScript,
            ),
            action_card(
                "Command Palette",
                "Every action at your fingertips · Ctrl+Shift+P",
                Icon::Command,
                palette.syn_keyword,
                palette,
                Message::MenuAction(crate::app::actions::Command::CommandPalette),
            ),
        ]
        .spacing(6)
        .width(Fill),
    )
    .padding(14)
    .width(Length::Fixed(360.0))
    .style(rounded_panel_style(palette.sidebar_bg, palette.border, 10.0));

    // Recent files / quick tips card
    let mut tips: Column<'_, Message> = Column::new().spacing(6).width(Fill);
    if app.recent.is_empty() {
        tips = tips.push(
            text("No recent files yet. Open the workspace tree on the left to explore examples/hello.rn and examples/breakpoints.rn.")
                .size(12.0)
                .color(palette.fg_dim),
        );
    } else {
        tips = tips.push(
            text("RECENT")
                .size(10.5)
                .font(bold_font())
                .color(palette.fg_dim),
        );
        for path in app.recent.iter().take(6) {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("untitled")
                .to_string();
            let dir = app.workspace.relative_display(path);
            tips = tips.push(
                button(
                    row![
                        icon(Icon::File, 14.0, palette.info),
                        column![
                            text(name).size(12.5).color(palette.fg),
                            text(dir).size(11.0).color(palette.fg_dim),
                        ]
                        .spacing(0),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenRecent(path.clone()))
                .width(Fill)
                .padding([6, 8])
                .style(tree_row_style(palette, false)),
            );
        }
    }
    let recent_card = container(
        column![
            text("Workspace")
                .size(11.0)
                .font(bold_font())
                .color(palette.fg_muted),
            tips,
        ]
        .spacing(8)
        .width(Fill),
    )
    .padding(14)
    .width(Length::Fixed(360.0))
    .height(Length::Shrink)
    .style(rounded_panel_style(palette.sidebar_bg, palette.border, 10.0));

    let shortcuts_hint = row![
        shortcut_chip("F5", "Debug", palette),
        shortcut_chip("F9", "Breakpoint", palette),
        shortcut_chip("F10", "Step Over", palette),
        shortcut_chip("F11", "Step Into", palette),
        shortcut_chip("Ctrl+`", "Terminal", palette),
        shortcut_chip("F1", "Commands", palette),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let content = column![
        hero,
        Space::new().height(18),
        row![start_card, recent_card].spacing(16).align_y(Alignment::Start),
        Space::new().height(14),
        shortcuts_hint,
    ]
    .spacing(0)
    .align_x(Alignment::Center)
    .width(Fill)
    .padding(Padding {
        top: 46.0,
        right: 24.0,
        bottom: 32.0,
        left: 24.0,
    });

    container(scrollable(content).style(scrollable_style(palette)))
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.editor_bg)),
            ..Default::default()
        })
        .into()
}

fn shortcut_chip<'a>(keys: &'a str, label: &'a str, palette: Palette) -> Element<'a, Message> {
    row![
        container(text(keys).size(10.5).font(mono_font()).color(palette.fg))
            .padding([2, 6])
            .style(move |_| container::Style {
                background: Some(Background::Color(palette.panel_bg)),
                border: Border {
                    color: palette.border_strong,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            }),
        text(label).size(11.0).color(palette.fg_dim),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .into()
}

// ---------------------------------------------------------------------------------------------
// Terminal
// ---------------------------------------------------------------------------------------------

pub fn terminal_view<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let Some(term) = app.terminal.as_ref() else {
        return empty_state(
            "Terminal is unavailable. Press Ctrl+` to start a shell.",
            palette,
        );
    };

    let styled_lines = term.buffer.lines_styled();
    let mut col: Column<'a, Message> = Column::new().spacing(0).width(Fill);
    for line in styled_lines {
        if line.is_empty() {
            col = col.push(
                text(" ")
                    .font(mono_font())
                    .size(12.5)
                    .line_height(LineHeight::Absolute(Pixels(17.0))),
            );
            continue;
        }
        let mut spans: Vec<Span<'a, (), Font>> = Vec::with_capacity(line.len());
        for piece in &line {
            let color = piece.color.unwrap_or(palette.fg);
            let font = if piece.bold {
                Font {
                    weight: Weight::Bold,
                    ..mono_font()
                }
            } else {
                mono_font()
            };
            spans.push(
                span(piece.text.clone())
                    .font(font)
                    .size(12.5)
                    .color(color),
            );
        }
        col = col.push(
            rich_text(spans)
                .font(mono_font())
                .size(12.5)
                .line_height(LineHeight::Absolute(Pixels(17.0)))
                .width(Fill),
        );
    }

    let scroll = scrollable(col)
        .id(TERMINAL_SCROLL_ID)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(9.0).scroller_width(6.0),
        ))
        .height(Fill)
        .width(Fill)
        .style(scrollable_style(palette));

    let mut column_children: Vec<Element<'a, Message>> = vec![scroll.into()];

    if let Some(err) = &term.error {
        column_children.push(
            container(
                row![
                    icon(Icon::Warning, 14.0, palette.warning),
                    text(err).size(12.0).color(palette.warning),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([4, 12])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color {
                    a: 0.10,
                    ..palette.warning
                })),
                ..Default::default()
            })
            .into(),
        );
    }

    let prompt_row = row![
        text("❯").font(mono_font()).size(14.0).color(palette.success),
        text_input("Run a shell command in the PTY…", &app.terminal_input)
            .id(TERMINAL_INPUT_ID)
            .font(mono_font())
            .size(12.5)
            .padding([7, 10])
            .on_input(Message::TerminalInputChanged)
            .on_submit(Message::TerminalSubmit)
            .style(terminal_input_style(palette)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 4.0,
        right: 10.0,
        bottom: 8.0,
        left: 12.0,
    });

    column_children.push(prompt_row.into());

    Column::with_children(column_children)
        .width(Fill)
        .height(Fill)
        .into()
}

// ---------------------------------------------------------------------------------------------
// Problems
// ---------------------------------------------------------------------------------------------

pub fn problems_view<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    if app.diagnostics.is_empty() {
        return empty_state(
            "No problems have been detected in the active Rune script.",
            palette,
        );
    }

    let mut rows: Column<'a, Message> = Column::new().spacing(2).width(Fill).padding([8, 8]);
    for (index, diag) in app.diagnostics.iter().enumerate() {
        let (color, kind) = match diag.severity {
            DiagnosticSeverity::Error => (palette.error, Icon::Error),
            DiagnosticSeverity::Warning => (palette.warning, Icon::Warning),
        };
        let message = diag.message.trim().replace('\n', " ");
        let message = if message.chars().count() > 180 {
            format!("{}…", message.chars().take(180).collect::<String>())
        } else {
            message
        };
        let location = format!("Ln {}, Col {}", diag.line, diag.col);
        let path = diag.path.clone();
        let line = diag.line;
        let col = diag.col;

        let body = row![
            text(format!("{:>3}", index + 1))
                .font(mono_font())
                .size(11.0)
                .color(palette.fg_dim),
            icon(kind, 15.0, color),
            text(message)
                .size(12.5)
                .color(palette.fg)
                .width(Fill)
                .wrapping(iced::advanced::text::Wrapping::WordOrGlyph),
            text(location).font(mono_font()).size(11.5).color(palette.fg_muted),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .padding([5, 8]);

        rows = rows.push(
            button(body)
                .on_press(Message::JumpToLocation(path, line, col))
                .width(Fill)
                .padding(0)
                .style(tree_row_style(palette, false)),
        );
    }

    scrollable(rows)
        .height(Fill)
        .width(Fill)
        .style(scrollable_style(palette))
        .into()
}

// ---------------------------------------------------------------------------------------------
// Log-backed panels (Debug Console / Output)
// ---------------------------------------------------------------------------------------------

fn log_lines_view<'a>(
    lines: &'a [LogLine],
    palette: Palette,
    empty_hint: &'a str,
    scroll_id: &'static str,
) -> Element<'a, Message> {
    if lines.is_empty() {
        return empty_state(empty_hint, palette);
    }

    let mut col: Column<'a, Message> = Column::new().spacing(1).width(Fill);
    for line in lines {
        let color = log_color(line.kind, palette);
        let body = if line.text.is_empty() {
            " ".to_string()
        } else {
            line.text.clone()
        };
        let spans: Vec<Span<'a, (), Font>> = vec![span(body)
            .font(mono_font())
            .size(12.5)
            .color(color)];
        col = col.push(
            rich_text(spans)
                .font(mono_font())
                .size(12.5)
                .line_height(LineHeight::Absolute(Pixels(18.0)))
                .width(Fill)
                .wrapping(iced::advanced::text::Wrapping::WordOrGlyph),
        );
    }

    container(
        scrollable(container(col).width(Fill).padding(Padding {
            top: 8.0,
            right: 12.0,
            bottom: 10.0,
            left: 12.0,
        }))
        .id(scroll_id)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(9.0).scroller_width(6.0),
        ))
        .height(Fill)
        .width(Fill)
        .style(scrollable_style(palette)),
    )
    .width(Fill)
    .height(Fill)
    .into()
}

pub fn debug_console_view<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    // Small status strip while paused shows the current location and frames.
    if let Some(paused) = &app.paused {
        let location = paused
            .frames
            .first()
            .map(|f| format!("{} at line {}:{}", f.function, f.line, f.col))
            .unwrap_or_else(|| format!("line {}:{}", paused.line, paused.col));
        let banner = container(
            row![
                container(text("PAUSED").size(10.0).font(bold_font()).color(palette.debug_line_border))
                    .padding([2, 6])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(palette.debug_line)),
                        border: Border {
                            color: palette.debug_line_border,
                            width: 1.0,
                            radius: 3.0.into(),
                        },
                        ..Default::default()
                    }),
                text(location).font(mono_font()).size(12.0).color(palette.fg),
                Space::new().width(Fill),
                text(format!(
                    "{} local(s) · {} frame(s)",
                    paused.locals.len(),
                    paused.frames.len()
                ))
                .size(11.5)
                .color(palette.fg_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding([5, 12]),
        )
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color {
                a: 0.12,
                ..palette.debug_line_border
            })),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        });

        return column![
            banner,
            log_lines_view(
                &app.debug_lines,
                palette,
                "No output yet. Continue (F5) to keep debugging.",
                DEBUG_CONSOLE_SCROLL_ID,
            )
        ]
        .width(Fill)
        .height(Fill)
        .into();
    }

    log_lines_view(
        &app.debug_lines,
        palette,
        "Debug Console is empty. Press F5 to debug the active Rune script or Ctrl+F5 to run it.",
        DEBUG_CONSOLE_SCROLL_ID,
    )
}

pub fn output_view<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    log_lines_view(
        &app.output_lines,
        palette,
        "Output will appear here when scripts run or files are opened.",
        OUTPUT_SCROLL_ID,
    )
}

/// Small ghost button used inside panel/sidebar headers.
pub fn header_action<'a>(
    icon_kind: Icon,
    _tooltip: &'static str,
    message: Message,
    palette: Palette,
) -> Element<'a, Message> {
    button(icon(icon_kind, 14.0, palette.fg_muted))
        .on_press(message)
        .padding(5)
        .style(ghost_button_style(palette, palette.fg_muted))
        .into()
}

/// Generic icon button (no text label) for headers and toolbars.
#[allow(dead_code)]
pub fn icon_button<'a>(
    icon_kind: Icon,
    message: Message,
    palette: Palette,
    active: bool,
    accent: Color,
) -> Element<'a, Message> {
    button(icon(icon_kind, 16.0, if active { accent } else { palette.fg_muted }))
        .on_press(message)
        .padding(6)
        .style(move |_, status| {
            let bg = if active {
                palette.accent_soft
            } else if matches!(status, button::Status::Hovered) {
                palette.hover
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: palette.fg,
                border: Border {
                    color: if active { accent } else { Color::TRANSPARENT },
                    width: if active { 1.0 } else { 0.0 },
                    radius: 5.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

#[allow(dead_code)]
pub fn primary_button<'a>(
    label: &'a str,
    icon_kind: Option<Icon>,
    message: Message,
    palette: Palette,
    color: Color,
) -> Element<'a, Message> {
    let mut content: Row<'a, Message> = Row::new().spacing(6).align_y(Alignment::Center);
    if let Some(kind) = icon_kind {
        content = content.push(icon(kind, 13.0, color));
    }
    content = content.push(text(label).size(12.5).font(bold_font()));
    button(content)
        .on_press(message)
        .padding([7, 12])
        .style(accent_button_style(palette, color))
        .into()
}

pub fn empty_state<'a>(hint: &'a str, palette: Palette) -> Element<'a, Message> {
    container(
        text(hint)
            .size(12.5)
            .color(palette.fg_dim)
            .align_x(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .align_x(Alignment::Center)
    .align_y(Vertical::Center)
    .padding(18)
    .into()
}

/// A tiny rounded pill (used for badges).
pub fn pill<'a>(label: impl Into<String>, color: Color) -> Element<'a, Message> {
    container(
        text(label.into())
            .size(10.0)
            .font(bold_font())
            .color(color),
    )
    .padding([2, 6])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color { a: 0.16, ..color })),
        border: Border {
            color: Color { a: 0.45, ..color },
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    })
    .into()
}

#[allow(dead_code)]
fn _keep_theme_import(_: &Theme) {}
