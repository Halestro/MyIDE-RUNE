//! Top-level layout for Rune Studio.
//!
//! ```text
//! +--------------------------------------------------------------+
//! | menu bar                                                     |
//! +----+-------------+-------------------------------------------+
//! | act|  sidebar    | editor tabs                               |
//! | iv |             | breadcrumbs                               |
//! | it |             | editor (gutter + highlighted text editor) |
//! | y  |             +-------------------------------------------+
//! |    |             | panel: terminal / problems / console / out|
//! +----+-------------+-------------------------------------------+
//! | status bar                                                   |
//! +--------------------------------------------------------------+
//! ```
//! Overlays (menus, command palette, dialogs, toasts) are stacked on top.

use std::path::PathBuf;

use iced::alignment::{Alignment, Vertical};
use iced::font::Weight;
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{
    button, column, container, mouse_area, opaque, row, rule, scrollable, stack, text,
    text_editor, text_input, Column, Row, Space,
};
use iced::{Background, Border, Color, Element, Fill, Font, Length, Padding, Pixels};

use crate::app::actions::{self, Command};
use crate::app::icons::{icon, Icon};
use crate::app::panels::{self, pill};
use crate::app::theme::{
    accent_button_style, editor_style, ghost_button_style, input_style, menu_style,
    scrollable_style, status_button_style, surface_style, tab_close_button_style,
    tab_select_button_style, toast_style, tree_row_style, Palette,
};
use crate::app::{
    ActivityView, App, InfoPage, MenuKind, Message, PanelTab, PromptKind, Toast, ToastKind,
    ACTIVITY_WIDTH, BREADCRUMB_HEIGHT, EDITOR_ID, EDITOR_SCROLL_ID, FIND_INPUT_ID, MENUBAR_HEIGHT,
    PANEL_HEADER_HEIGHT, PROMPT_INPUT_ID, REPLACE_INPUT_ID, SEARCH_INPUT_ID, SPLITTER_SIZE,
    STATUSBAR_HEIGHT, TABSTRIP_HEIGHT,
};
use crate::debugger::{DebugCommand, DebugState, DiagnosticSeverity};
use crate::editor::gutter::view_gutter;
use crate::editor::highlight::{IdeHighlightSettings, IdeHighlighter};
use crate::editor::{EDITOR_FONT_SIZE, EDITOR_LINE_HEIGHT, EDITOR_TOP_PAD};
use crate::workspace::BufferId;

fn bold_font() -> Font {
    Font {
        weight: Weight::Bold,
        ..Font::DEFAULT
    }
}

fn mono_font() -> Font {
    Font::MONOSPACE
}

fn rgba(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

// ---------------------------------------------------------------------------------------------
// Root view
// ---------------------------------------------------------------------------------------------

pub fn view(app: &App) -> Element<'_, Message> {
    let palette = app.palette();

    let base: Element<'_, Message> = column![
        menu_bar(app, palette),
        workspace_area(app, palette),
        status_bar(app, palette),
    ]
    .width(Fill)
    .height(Fill)
    .into();

    let mut layers: Vec<Element<'_, Message>> = vec![base];

    if let Some(kind) = app.open_menu {
        layers.push(menu_overlay(app, palette, kind));
    }
    if let Some(page) = app.info_page {
        layers.push(info_overlay(page, palette));
    }
    if let Some(id) = app.confirm_close {
        layers.push(confirm_close_overlay(app, palette, id));
    }
    if app.prompt.is_some() {
        layers.push(prompt_overlay(app, palette));
    }
    if let Some(toast) = &app.toast {
        layers.push(toast_overlay(palette, toast));
    }

    stack(layers).width(Fill).height(Fill).into()
}

// ---------------------------------------------------------------------------------------------
// Menu bar
// ---------------------------------------------------------------------------------------------

fn menu_bar<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let logo = container(
        row![
            icon(Icon::Rune, 17.0, palette.accent),
            text("Rune Studio")
                .size(13.5)
                .font(bold_font())
                .color(palette.fg),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 0.0,
        right: 10.0,
        bottom: 0.0,
        left: 12.0,
    })
    .height(Fill)
    .align_y(Vertical::Center);

    let mut menu_items: Row<'a, Message> = Row::new().spacing(0).align_y(Alignment::Center);
    for kind in MenuKind::ALL {
        let active = app.open_menu == Some(kind);
        let btn = button(
            container(text(kind.title()).size(12.5).color(if active {
                palette.fg
            } else {
                palette.fg_muted
            }))
            .padding(Padding {
                top: 0.0,
                right: 10.0,
                bottom: 0.0,
                left: 10.0,
            })
            .height(Fill)
            .align_y(Vertical::Center),
        )
        .on_press(Message::ToggleMenu(kind))
        .padding(0)
        .height(Length::Fixed(MENUBAR_HEIGHT))
        .style(move |_, status| {
            let bg = if active {
                palette.accent_soft
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                palette.hover
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: palette.fg,
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        });
        menu_items = menu_items.push(btn);
    }

    let workspace_chip = text(format!("◈ {}", app.workspace.root_name()))
        .size(11.5)
        .font(mono_font())
        .color(palette.fg_dim);

    let mut right: Row<'a, Message> = Row::new().spacing(6).align_y(Alignment::Center);

    let is_rune = app.buffers.active().map(|b| b.is_rune()).unwrap_or(false);
    let debugged = !matches!(app.run_state, DebugState::Idle);

    let run_btn = button(
        row![
            icon(Icon::Play, 11.0, palette.success),
            text("Run").size(12.0).color(palette.fg),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press_maybe(is_rune.then_some(Message::RunScript))
    .padding([4, 9])
    .style(move |_, status| {
        let enabled = !matches!(status, button::Status::Disabled);
        let color = if enabled { palette.success } else { palette.fg_dim };
        let alpha = match status {
            button::Status::Hovered => 0.24,
            button::Status::Pressed => 0.32,
            button::Status::Disabled => 0.06,
            _ => 0.14,
        };
        button::Style {
            background: Some(Background::Color(rgba(color, alpha))),
            text_color: if enabled { palette.fg } else { palette.fg_dim },
            border: Border {
                color: rgba(color, 0.45),
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    });

    let debug_btn = button(
        row![
            icon(Icon::Debug, 12.0, palette.accent),
            text("Debug").size(12.0).color(palette.fg),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press_maybe(is_rune.then_some(Message::DebugScript))
    .padding([4, 9])
    .style(move |_, status| {
        let enabled = !matches!(status, button::Status::Disabled);
        let color = if enabled { palette.accent } else { palette.fg_dim };
        let alpha = match status {
            button::Status::Hovered => 0.24,
            button::Status::Pressed => 0.32,
            button::Status::Disabled => 0.06,
            _ => 0.14,
        };
        button::Style {
            background: Some(Background::Color(rgba(color, alpha))),
            text_color: if enabled { palette.fg } else { palette.fg_dim },
            border: Border {
                color: rgba(color, 0.45),
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    });

    right = right.push(run_btn).push(debug_btn);

    if debugged {
        let stop_btn = button(
            row![
                icon(Icon::Stop, 11.0, palette.error),
                text("Stop").size(12.0).color(palette.fg),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::StopDebug)
        .padding([4, 9])
        .style(move |_, status| {
            let alpha = match status {
                button::Status::Hovered => 0.26,
                button::Status::Pressed => 0.34,
                _ => 0.16,
            };
            button::Style {
                background: Some(Background::Color(rgba(palette.error, alpha))),
                text_color: palette.fg,
                border: Border {
                    color: rgba(palette.error, 0.5),
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            }
        });
        right = right.push(stop_btn);
    }

    let theme_btn = button(
        row![
            icon(Icon::Theme, 13.0, palette.fg_muted),
            text(app.theme.name()).size(11.5).color(palette.fg_muted),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ToggleTheme)
    .padding([4, 8])
    .style(ghost_button_style(palette, palette.fg_muted));
    right = right.push(theme_btn);

    let bar = row![
        logo,
        menu_items,
        Space::new().width(Fill),
        workspace_chip,
        Space::new().width(12),
        right,
        Space::new().width(8),
    ]
    .height(Fill)
    .align_y(Alignment::Center);

    container(bar)
        .width(Fill)
        .height(Length::Fixed(MENUBAR_HEIGHT))
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.titlebar_bg)),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Approximate x position of a top-level menu dropdown under its menu-bar label.
fn menu_dropdown_x(kind: MenuKind) -> f32 {
    match kind {
        MenuKind::File => 116.0,
        MenuKind::Edit => 162.0,
        MenuKind::View => 207.0,
        MenuKind::Run => 259.0,
        MenuKind::Help => 303.0,
    }
}

fn starts_menu_group(command: Command) -> bool {
    matches!(
        command,
        Command::OpenFolder
            | Command::Save
            | Command::CloseTab
            | Command::ShowWelcome
            | Command::GoToLine
            | Command::QuickOpen
            | Command::ToggleSidebar
            | Command::ToggleTheme
            | Command::ShowShortcuts
            | Command::ToggleBreakpoint
    )
}

fn menu_overlay<'a>(app: &'a App, palette: Palette, kind: MenuKind) -> Element<'a, Message> {
    let backdrop = mouse_area(
        container(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill),
    )
    .on_press(Message::CloseMenu);

    let commands = actions::menu_commands(kind);
    let mut list: Column<'a, Message> = Column::new().spacing(1).padding(5).width(Fill);
    for (index, command) in commands.iter().copied().enumerate() {
        if index > 0 && starts_menu_group(command) {
            list = list.push(
                container(rule::horizontal(1).style(move |_| rule::Style {
                    color: palette.border,
                    radius: 0.0.into(),
                    fill_mode: rule::FillMode::Full,
                    snap: true,
                }))
                .padding([4, 4]),
            );
        }

        let enabled = actions::is_enabled(app, command);
        let checked = actions::is_checked(app, command);
        let shortcut = command.shortcut();

        let check_mark: Element<'a, Message> = if checked {
            text("✓")
                .size(12.0)
                .font(bold_font())
                .color(palette.accent)
                .into()
        } else {
            Space::new().width(12).into()
        };

        let content = row![
            container(check_mark)
                .width(Length::Fixed(16.0))
                .align_x(Alignment::Center),
            text(command.title())
                .size(12.5)
                .color(if enabled {
                    palette.fg
                } else {
                    palette.fg_dim
                })
                .width(Fill),
            text(shortcut).size(11.0).color(palette.fg_dim),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let btn = button(content)
            .on_press_maybe(enabled.then_some(Message::MenuAction(command)))
            .width(Fill)
            .padding([6, 8])
            .style(move |_, status| {
                let bg = if !enabled {
                    Color::TRANSPARENT
                } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    palette.accent_soft
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: if enabled { palette.fg } else { palette.fg_dim },
                    border: Border {
                        color: if matches!(status, button::Status::Hovered) && enabled {
                            rgba(palette.accent, 0.35)
                        } else {
                            Color::TRANSPARENT
                        },
                        width: 0.0,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                }
            });
        list = list.push(btn);
    }

    let dropdown = container(list)
        .width(Length::Fixed(300.0))
        .style(menu_style(palette));

    let positioned = container(opaque(dropdown))
        .width(Fill)
        .height(Fill)
        .padding(Padding {
            top: MENUBAR_HEIGHT + 2.0,
            right: 0.0,
            bottom: 0.0,
            left: menu_dropdown_x(kind),
        })
        .align_x(Alignment::Start)
        .align_y(Vertical::Top);

    stack(vec![backdrop.into(), positioned.into()])
        .width(Fill)
        .height(Fill)
        .into()
}

// ---------------------------------------------------------------------------------------------
// Workspace row: activity bar + sidebar + splitter + main area
// ---------------------------------------------------------------------------------------------

fn workspace_area<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let mut cols: Vec<Element<'a, Message>> = Vec::new();
    cols.push(activity_bar(app, palette));
    if app.sidebar_visible {
        cols.push(sidebar(app, palette));
        cols.push(vertical_splitter(palette));
    }
    cols.push(main_area(app, palette));

    row(cols)
        .width(Fill)
        .height(Fill)
        .spacing(0)
        .into()
}

fn activity_bar<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let entries = [
        (ActivityView::Explorer, Icon::Explorer, "Explorer"),
        (ActivityView::Search, Icon::Search, "Search"),
        (ActivityView::RunDebug, Icon::Debug, "Run and Debug"),
    ];
    let mut top: Column<'a, Message> = Column::new().spacing(4).align_x(Alignment::Center);
    for (view, icon_kind, _) in entries {
        let active = app.sidebar_visible && app.activity == view;
        top = top.push(activity_button(view, icon_kind, active, palette));
    }

    let col = column![
        top,
        Space::new().height(Fill),
        activity_button_bottom(Icon::Theme, "Toggle color theme", Message::ToggleTheme, palette),
    ]
    .width(Fill)
    .height(Fill)
    .align_x(Alignment::Center)
    .padding(Padding {
        top: 8.0,
        right: 0.0,
        bottom: 8.0,
        left: 0.0,
    });

    container(col)
        .width(Length::Fixed(ACTIVITY_WIDTH))
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.activity_bg)),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn activity_button<'a>(
    view: ActivityView,
    icon_kind: Icon,
    active: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let indicator = container(Space::new().width(2).height(Fill)).width(Length::Fixed(2.0)).height(Fill).style(
        move |_| container::Style {
            background: Some(Background::Color(if active {
                palette.accent
            } else {
                Color::TRANSPARENT
            })),
            ..Default::default()
        },
    );

    let color = if active { palette.fg } else { palette.fg_muted };
    let btn = button(container(icon(icon_kind, 21.0, color)).padding(8))
        .on_press(Message::ActivitySelected(view))
        .padding(0)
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
                text_color: color,
                border: Border::default(),
                ..Default::default()
            }
        });

    container(row![indicator, btn].align_y(Alignment::Center))
        .width(Fill)
        .height(Length::Fixed(44.0))
        .into()
}

fn activity_button_bottom<'a>(
    icon_kind: Icon,
    _label: &'static str,
    message: Message,
    palette: Palette,
) -> Element<'a, Message> {
    button(container(icon(icon_kind, 19.0, palette.fg_muted)).padding(8))
        .on_press(message)
        .padding(0)
        .style(move |_, status| {
            let bg = if matches!(status, button::Status::Hovered) {
                palette.hover
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: palette.fg_muted,
                border: Border {
                    radius: 5.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .into()
}

fn sidebar<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let header = sidebar_header(app, palette);
    let body: Element<'a, Message> = match app.activity {
        ActivityView::Explorer => explorer_view(app, palette),
        ActivityView::Search => search_view(app, palette),
        ActivityView::RunDebug => run_debug_view(app, palette),
    };

    container(column![header, body].width(Fill).height(Fill))
        .width(Length::Fixed(app.sidebar_width))
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.sidebar_bg)),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn sidebar_header<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let mut actions: Row<'a, Message> = Row::new().spacing(0).align_y(Alignment::Center);
    match app.activity {
        ActivityView::Explorer => {
            actions = actions
                .push(panels::header_action(
                    Icon::NewFile,
                    "New file",
                    Message::MenuAction(Command::NewFile),
                    palette,
                ))
                .push(panels::header_action(
                    Icon::FolderOpen,
                    "Open folder",
                    Message::OpenFolderDialog,
                    palette,
                ))
                .push(panels::header_action(
                    Icon::Refresh,
                    "Refresh",
                    Message::RefreshWorkspace,
                    palette,
                ))
                .push(panels::header_action(
                    Icon::Collapse,
                    "Collapse folders",
                    Message::CollapseAll,
                    palette,
                ));
        }
        ActivityView::Search => {
            actions = actions.push(panels::header_action(
                Icon::Refresh,
                "Refresh search",
                Message::SearchQueryChanged(app.search_query.clone()),
                palette,
            ));
        }
        ActivityView::RunDebug => {
            actions = actions.push(panels::header_action(
                Icon::Trash,
                "Clear breakpoints",
                Message::ClearBreakpoints,
                palette,
            ));
        }
    }

    let header = row![
        text(app.activity.title())
            .size(11.0)
            .font(bold_font())
            .color(palette.fg_muted),
        Space::new().width(Fill),
        actions,
    ]
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 6.0,
        right: 6.0,
        bottom: 6.0,
        left: 12.0,
    });

    container(header)
        .width(Fill)
        .style(move |_| container::Style {
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn section_label<'a>(label: impl Into<String>, palette: Palette) -> Element<'a, Message> {
    container(
        text(label.into())
            .size(10.0)
            .font(bold_font())
            .color(palette.fg_dim),
    )
    .width(Fill)
    .padding(Padding {
        top: 8.0,
        right: 10.0,
        bottom: 4.0,
        left: 12.0,
    })
    .into()
}

fn thin_divider<'a>(palette: Palette) -> Element<'a, Message> {
    container(
        rule::horizontal(1).style(move |_| rule::Style {
            color: palette.border,
            radius: 0.0.into(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        }),
    )
    .padding([4, 8])
    .into()
}

fn explorer_view<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let active_path: Option<PathBuf> = app.buffers.active().and_then(|b| b.path.clone());
    let mut col: Column<'a, Message> = Column::new().spacing(1).width(Fill).padding(Padding {
        top: 2.0,
        right: 6.0,
        bottom: 16.0,
        left: 0.0,
    });

    if !app.buffers.buffers().is_empty() {
        col = col.push(section_label("OPEN EDITORS", palette));
        for buf in app.buffers.buffers() {
            let active = app.buffers.active_id() == Some(buf.id);
            let title = if buf.dirty {
                format!("● {}", buf.title)
            } else {
                buf.title.clone()
            };
            let color = if active { palette.fg } else { palette.fg_muted };
            let dirty_dot: Element<'a, Message> = if buf.dirty {
                text("●").size(8.0).color(palette.warning).into()
            } else {
                Space::new().width(0).into()
            };
            let row = row![
                icon(Icon::File, 13.0, if active { palette.accent } else { palette.fg_dim }),
                text(title).size(12.5).color(color).width(Fill),
                dirty_dot,
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding(Padding {
                top: 2.0,
                right: 4.0,
                bottom: 2.0,
                left: 2.0,
            });
            col = col.push(
                button(row)
                    .on_press(Message::TabSelected(buf.id))
                    .width(Fill)
                    .padding([4, 8])
                    .style(tree_row_style(palette, active)),
            );
        }
        col = col.push(thin_divider(palette));
    }

    let root_name = app.workspace.root_name();
    col = col.push(section_label(root_name.to_uppercase(), palette));

    if app.workspace.entries.is_empty() {
        col = col.push(
            container(
                text("The workspace folder is empty. Create a new script or open another folder.")
                    .size(12.0)
                    .color(palette.fg_dim),
            )
            .padding(12),
        );
    }

    for node in &app.workspace.entries {
        let selected = !node.is_dir && active_path.as_deref() == Some(node.path.as_path());
        let indent = 6.0 + node.depth as f32 * 12.0;

        let (chevron, node_icon, text_color): (Element<'a, Message>, Element<'a, Message>, Color) =
            if node.is_dir {
                (
                    icon(
                        if node.expanded {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        },
                        12.0,
                        palette.fg_dim,
                    ),
                    icon(
                        if node.expanded {
                            Icon::FolderOpen
                        } else {
                            Icon::Folder
                        },
                        14.0,
                        if node.expanded {
                            palette.accent
                        } else {
                            palette.warning
                        },
                    ),
                    palette.fg,
                )
            } else {
                (
                    Space::new().width(12).into(),
                    icon(
                        Icon::File,
                        13.0,
                        if selected {
                            palette.accent
                        } else {
                            palette.fg_dim
                        },
                    ),
                    if selected {
                        palette.fg
                    } else {
                        palette.fg_muted
                    },
                )
            };

        let content = row![
            chevron,
            node_icon,
            text(node.name.clone())
                .size(12.5)
                .color(text_color)
                .width(Fill),
        ]
        .spacing(5)
        .align_y(Alignment::Center);

        let message = if node.is_dir {
            Message::TreeToggle(node.path.clone())
        } else {
            Message::TreeOpenFile(node.path.clone())
        };

        col = col.push(
            button(content)
                .on_press(message)
                .width(Fill)
                .padding(Padding {
                    top: 3.0,
                    right: 8.0,
                    bottom: 3.0,
                    left: indent,
                })
                .style(tree_row_style(palette, selected)),
        );
    }

    // Outline of the active Rune buffer
    if let Some(buf) = app.buffers.active() {
        if !buf.symbols.is_empty() {
            col = col.push(thin_divider(palette));
            col = col.push(section_label("OUTLINE", palette));
            let path = buf.path.clone();
            for symbol in &buf.symbols {
                let badge_color = match symbol.kind {
                    crate::workspace::SymbolKind::Function => palette.syn_function,
                    crate::workspace::SymbolKind::Struct => palette.syn_type,
                    crate::workspace::SymbolKind::Enum => palette.syn_keyword,
                    crate::workspace::SymbolKind::Const => palette.syn_number,
                    crate::workspace::SymbolKind::Impl => palette.syn_macro,
                };
                let line = symbol.line;
                let target = path.clone();
                let content = row![
                    container(
                        text(symbol.kind.badge())
                            .size(9.5)
                            .font(mono_font())
                            .color(badge_color)
                    )
                    .width(Length::Fixed(22.0)),
                    text(symbol.name.clone())
                        .size(12.0)
                        .font(mono_font())
                        .color(palette.fg_muted)
                        .width(Fill),
                    text(format!(":{}", symbol.line))
                        .size(10.5)
                        .font(mono_font())
                        .color(palette.fg_dim),
                ]
                .spacing(4)
                .align_y(Alignment::Center);
                col = col.push(
                    button(content)
                        .on_press(Message::JumpToLocation(target, line, 1))
                        .width(Fill)
                        .padding([4, 8])
                        .style(tree_row_style(palette, false)),
                );
            }
        }
    }

    scrollable(col)
        .height(Fill)
        .width(Fill)
        .style(scrollable_style(palette))
        .into()
}

fn search_view<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let mut col: Column<'a, Message> = Column::new().spacing(6).width(Fill).padding(10);

    let input = text_input("Search workspace…", &app.search_query)
        .id(SEARCH_INPUT_ID)
        .on_input(Message::SearchQueryChanged)
        .padding([8, 10])
        .size(13.0)
        .style(input_style(palette));
    col = col.push(input);

    let query = app.search_query.trim();
    if query.is_empty() {
        col = col.push(
            container(
                column![
                    icon(Icon::Search, 30.0, palette.fg_dim),
                    Space::new().height(6),
                    text("Search across every file in the workspace")
                        .size(12.5)
                        .color(palette.fg_muted),
                    text("Results show the file, line number and a preview. Click a match to jump straight to it.")
                        .size(11.5)
                        .color(palette.fg_dim),
                ]
                .spacing(2)
                .align_x(Alignment::Center),
            )
            .width(Fill)
            .padding(Padding {
                top: 26.0,
                right: 8.0,
                bottom: 8.0,
                left: 8.0,
            }),
        );
    } else {
        let count = app.search_hits.len();
        col = col.push(
            text(if count == 0 {
                format!("No results for \"{query}\"")
            } else if count >= 100 {
                format!("Showing first 100 matches for \"{query}\"")
            } else {
                format!("{count} result(s) for \"{query}\"")
            })
            .size(11.5)
            .color(palette.fg_dim),
        );
    }

    for hit in if query.is_empty() { &[][..] } else { &app.search_hits } {
        let file_name = hit
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();
        let path = hit.path.clone();
        let line = hit.line;
        let content = column![
            row![
                icon(Icon::File, 12.0, palette.info),
                text(file_name).size(12.0).font(bold_font()).color(palette.fg),
                Space::new().width(Fill),
                text(format!(":{}", hit.line))
                    .size(11.0)
                    .font(mono_font())
                    .color(palette.fg_dim),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            text(hit.relative.clone())
                .size(10.5)
                .color(palette.fg_dim),
            container(
                text(hit.preview.clone())
                    .size(11.5)
                    .font(mono_font())
                    .color(palette.fg_muted)
                    .wrapping(Wrapping::WordOrGlyph),
            )
            .padding([3, 6])
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(palette.panel_bg)),
                border: Border {
                    color: palette.border,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            }),
        ]
        .spacing(3)
        .width(Fill);

        col = col.push(
            button(content)
                .on_press(Message::JumpToLocation(Some(path), line, 1))
                .width(Fill)
                .padding([6, 8])
                .style(tree_row_style(palette, false)),
        );
    }

    scrollable(col)
        .height(Fill)
        .width(Fill)
        .style(scrollable_style(palette))
        .into()
}

// ---------------------------------------------------------------------------------------------
// Run and Debug sidebar
// ---------------------------------------------------------------------------------------------

fn debug_control<'a>(
    icon_kind: Icon,
    message: Option<Message>,
    color: Color,
    palette: Palette,
) -> Element<'a, Message> {
    let enabled = message.is_some();
    let icon_color = if enabled { color } else { palette.fg_dim };
    button(container(icon(icon_kind, 15.0, icon_color)).padding(6))
        .on_press_maybe(message)
        .padding(0)
        .style(move |_, status| {
            let bg = if !enabled {
                Color::TRANSPARENT
            } else {
                match status {
                    button::Status::Hovered => rgba(color, 0.22),
                    button::Status::Pressed => rgba(color, 0.32),
                    _ => rgba(color, 0.10),
                }
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: icon_color,
                border: Border {
                    color: if enabled {
                        rgba(color, 0.4)
                    } else {
                        palette.border
                    },
                    width: 1.0,
                    radius: 5.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

fn run_debug_view<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let is_rune = app.buffers.active().map(|b| b.is_rune()).unwrap_or(false);
    let active_title = app
        .buffers
        .active()
        .map(|b| b.title.clone())
        .unwrap_or_else(|| "No active script".to_string());

    let mut col: Column<'a, Message> = Column::new()
        .spacing(8)
        .width(Fill)
        .padding(Padding {
            top: 10.0,
            right: 10.0,
            bottom: 18.0,
            left: 10.0,
        });

    // Session status row
    let (state_color, state_label) = match app.run_state {
        DebugState::Idle => (palette.fg_dim, "Idle"),
        DebugState::Running => (palette.accent, "Running"),
        DebugState::Paused { .. } => (palette.debug_line_border, "Paused"),
    };
    col = col.push(
        row![
            pill(state_label, state_color),
            text(active_title.clone())
                .size(11.5)
                .color(palette.fg_muted)
                .width(Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    );

    if !is_rune {
        col = col.push(
            container(
                text("Open or focus a Rune (.rn) script to run or debug it. Native examples live in examples/hello.rn and examples/breakpoints.rn.")
                    .size(11.5)
                    .color(palette.fg_dim),
            )
            .padding([4, 2]),
        );
    }

    // Run / Debug buttons
    let run_btn = button(
        row![
            icon(Icon::Play, 12.0, if is_rune { palette.success } else { palette.fg_dim }),
            text("Run Script").size(12.5),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .on_press_maybe(is_rune.then_some(Message::RunScript))
    .width(Fill)
    .padding([8, 10])
    .style(accent_button_style(palette, palette.success));

    let debug_btn = button(
        row![
            icon(Icon::Debug, 13.0, if is_rune { palette.accent } else { palette.fg_dim }),
            text("Debug Script").size(12.5),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .on_press_maybe(is_rune.then_some(Message::DebugScript))
    .width(Fill)
    .padding([8, 10])
    .style(accent_button_style(palette, palette.accent));

    col = col.push(row![run_btn, debug_btn].spacing(6));

    // Transport controls
    let paused = matches!(app.run_state, DebugState::Paused { .. });
    let active = !matches!(app.run_state, DebugState::Idle);
    let controls = row![
        debug_control(
            Icon::Play,
            paused.then_some(Message::DebugCommand(DebugCommand::Continue)),
            palette.success,
            palette,
        ),
        debug_control(
            Icon::StepOver,
            paused.then_some(Message::DebugCommand(DebugCommand::StepOver)),
            palette.accent,
            palette,
        ),
        debug_control(
            Icon::StepInto,
            paused.then_some(Message::DebugCommand(DebugCommand::StepInto)),
            palette.accent,
            palette,
        ),
        debug_control(
            Icon::StepOut,
            paused.then_some(Message::DebugCommand(DebugCommand::StepOut)),
            palette.accent,
            palette,
        ),
        debug_control(
            Icon::Stop,
            active.then_some(Message::StopDebug),
            palette.error,
            palette,
        ),
    ]
    .spacing(5)
    .align_y(Alignment::Center);
    col = col.push(controls);
    col = col.push(
        text("F5 continue · F10 over · F11 into · Shift+F11 out · F9 breakpoint")
            .size(10.0)
            .color(palette.fg_dim),
    );

    // Call stack + variables while paused
    if let Some(paused) = &app.paused {
        col = col.push(thin_divider(palette));
        col = col.push(section_label_inline("CALL STACK", palette));
        for frame in &paused.frames {
            let selected = frame.index == 0;
            let content = row![
                text(format!("#{}", frame.index))
                    .font(mono_font())
                    .size(10.5)
                    .color(palette.fg_dim),
                text(frame.function.clone())
                    .font(mono_font())
                    .size(11.5)
                    .color(if selected { palette.fg } else { palette.fg_muted })
                    .width(Fill),
                text(format!("{}:{}", frame.line, frame.col))
                    .font(mono_font())
                    .size(10.5)
                    .color(palette.fg_dim),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            col = col.push(
                button(content)
                    .on_press(Message::JumpToLocation(
                        frame.path.clone(),
                        frame.line,
                        frame.col,
                    ))
                    .width(Fill)
                    .padding([4, 6])
                    .style(tree_row_style(palette, selected)),
            );
        }

        col = col.push(section_label_inline("VARIABLES", palette));
        if paused.locals.is_empty() {
            col = col.push(
                text("No locals in scope.")
                    .size(11.5)
                    .color(palette.fg_dim),
            );
        }
        for local in &paused.locals {
            let value = if local.value.chars().count() > 72 {
                format!("{}…", local.value.chars().take(72).collect::<String>())
            } else {
                local.value.clone()
            };
            let content = row![
                text(format!("slot {}", local.slot))
                    .font(mono_font())
                    .size(11.0)
                    .color(palette.syn_variable),
                text(format!(": {}", local.type_name))
                    .font(mono_font())
                    .size(10.5)
                    .color(palette.fg_dim),
                Space::new().width(4),
                text(value)
                    .font(mono_font())
                    .size(11.0)
                    .color(palette.syn_string)
                    .width(Fill),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .padding([2, 4]);
            col = col.push(content);
        }
    }

    // Breakpoints
    col = col.push(thin_divider(palette));
    let breakpoints = app.breakpoints.all();
    col = col.push(
        row![
            text("BREAKPOINTS")
                .size(10.0)
                .font(bold_font())
                .color(palette.fg_dim),
            Space::new().width(Fill),
            text(format!("{}", breakpoints.len()))
                .size(10.5)
                .font(mono_font())
                .color(palette.fg_dim),
        ]
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 2.0,
            right: 2.0,
            bottom: 2.0,
            left: 2.0,
        }),
    );

    if breakpoints.is_empty() {
        col = col.push(
            text("No breakpoints yet. Press F9 or click a line number in a Rune script to add one.")
                .size(11.5)
                .color(palette.fg_dim),
        );
    }

    for bp in breakpoints.iter().take(40) {
        let file_name = bp
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("untitled")
            .to_string();
        let display_path = if bp.path.starts_with("rune-untitled://") {
            "untitled".to_string()
        } else {
            app.display_path(&bp.path)
        };

        let dot_color = if bp.enabled {
            palette.breakpoint
        } else {
            palette.fg_dim
        };
        let toggle = button(container(icon(Icon::Breakpoint, 12.0, dot_color)).padding(3))
            .on_press(Message::ToggleBreakpointEnabled(bp.path.clone(), bp.line))
            .padding(0)
            .style(ghost_button_style(palette, dot_color));

        let label = column![
            row![
                text(file_name)
                    .size(11.5)
                    .color(if bp.enabled { palette.fg } else { palette.fg_dim }),
                Space::new().width(Fill),
                text(format!(":{}", bp.line))
                    .font(mono_font())
                    .size(11.0)
                    .color(palette.fg_muted),
            ]
            .align_y(Alignment::Center),
            text(if bp.hits > 0 {
                format!("{display_path} · hit {}×", bp.hits)
            } else {
                display_path
            })
            .size(10.0)
            .color(palette.fg_dim),
        ]
        .spacing(0)
        .width(Fill);

        let jump = button(label)
            .on_press(Message::JumpToLocation(Some(bp.path.clone()), bp.line, 1))
            .width(Fill)
            .padding([3, 4])
            .style(ghost_button_style(palette, palette.fg));

        let remove = button(icon(Icon::Close, 11.0, palette.fg_dim))
            .on_press(Message::RemoveBreakpoint(bp.path.clone(), bp.line))
            .padding(3)
            .style(ghost_button_style(palette, palette.fg_dim));

        col = col.push(
            row![toggle, jump, remove]
                .spacing(2)
                .align_y(Alignment::Center)
                .width(Fill),
        );
    }

    scrollable(col)
        .height(Fill)
        .width(Fill)
        .style(scrollable_style(palette))
        .into()
}

fn section_label_inline<'a>(label: &'a str, palette: Palette) -> Element<'a, Message> {
    container(
        text(label)
            .size(10.0)
            .font(bold_font())
            .color(palette.fg_dim),
    )
    .width(Fill)
    .padding(Padding {
        top: 4.0,
        right: 2.0,
        bottom: 0.0,
        left: 2.0,
    })
    .into()
}

// ---------------------------------------------------------------------------------------------
// Splitters
// ---------------------------------------------------------------------------------------------

fn vertical_splitter<'a>(palette: Palette) -> Element<'a, Message> {
    let handle = container(Space::new().width(Fill).height(Fill))
        .width(Length::Fixed(SPLITTER_SIZE))
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.border)),
            ..Default::default()
        });
    mouse_area(handle)
        .on_press(Message::StartDragSidebar)
        .into()
}

fn horizontal_splitter<'a>(palette: Palette) -> Element<'a, Message> {
    let handle = container(Space::new().width(Fill).height(Fill))
        .width(Fill)
        .height(Length::Fixed(SPLITTER_SIZE))
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.border)),
            ..Default::default()
        });
    mouse_area(handle)
        .on_press(Message::StartDragPanel)
        .into()
}

// ---------------------------------------------------------------------------------------------
// Main area: editor + bottom panel
// ---------------------------------------------------------------------------------------------

fn main_area<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let mut rows: Vec<Element<'a, Message>> = vec![editor_area(app, palette)];
    if app.panel_visible {
        rows.push(horizontal_splitter(palette));
        rows.push(panel_area(app, palette));
    }
    column(rows).width(Fill).height(Fill).spacing(0).into()
}

fn editor_area<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let Some(buf) = app.buffers.active() else {
        return panels::welcome_view(app, palette);
    };

    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    rows.push(tab_strip(app, palette));
    rows.push(breadcrumbs(app, &buf_like_path(buf), palette));

    if app.find_open {
        rows.push(find_bar(app, palette));
    }

    rows.push(editor_body(app, buf, palette));

    container(column(rows).width(Fill).height(Fill).spacing(0))
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.editor_bg)),
            ..Default::default()
        })
        .into()
}

fn buf_like_path(buf: &crate::workspace::DocumentBuffer) -> Option<PathBuf> {
    buf.path.clone()
}

fn tab_strip<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let active_id = app.buffers.active_id();
    let mut tabs: Row<'a, Message> = Row::new().spacing(0).align_y(Alignment::Center);

    for buf in app.buffers.buffers() {
        let active = active_id == Some(buf.id);
        let title = if buf.dirty {
            format!("● {}", buf.title)
        } else {
            buf.title.clone()
        };

        let label = row![
            icon(
                Icon::Rune,
                13.0,
                if active {
                    palette.accent
                } else {
                    palette.fg_dim
                },
            ),
            text(title)
                .size(12.5)
                .color(if active { palette.fg } else { palette.fg_muted }),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let select = button(label)
            .on_press(Message::TabSelected(buf.id))
            .height(Length::Fixed(TABSTRIP_HEIGHT))
            .padding(Padding {
                top: 0.0,
                right: 8.0,
                bottom: 0.0,
                left: 11.0,
            })
            .style(tab_select_button_style(palette, active));

        let close = button(icon(
            Icon::Close,
            11.0,
            if active {
                palette.fg_muted
            } else {
                palette.fg_dim
            },
        ))
        .on_press(Message::RequestCloseTab(buf.id))
        .height(Length::Fixed(TABSTRIP_HEIGHT))
        .padding([0, 8])
        .style(tab_close_button_style(palette, active));

        tabs = tabs.push(row![select, close].height(Length::Fixed(TABSTRIP_HEIGHT)));
    }

    let tabs_scroll = scrollable(tabs)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(5.0).scroller_width(4.0),
        ))
        .width(Fill)
        .height(Length::Fixed(TABSTRIP_HEIGHT));

    let is_rune = app.buffers.active().map(|b| b.is_rune()).unwrap_or(false);
    let editor_actions = row![
        button(icon(
            Icon::Play,
            13.0,
            if is_rune { palette.success } else { palette.fg_dim }
        ))
        .on_press_maybe(is_rune.then_some(Message::RunScript))
        .padding(6)
        .style(ghost_button_style(palette, palette.success)),
        button(icon(
            Icon::Debug,
            14.0,
            if is_rune { palette.accent } else { palette.fg_dim }
        ))
        .on_press_maybe(is_rune.then_some(Message::DebugScript))
        .padding(6)
        .style(ghost_button_style(palette, palette.accent)),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let bar = row![tabs_scroll, editor_actions]
        .align_y(Alignment::Center)
        .height(Fill);

    container(
        container(bar)
            .width(Fill)
            .height(Fill)
            .padding(Padding {
                top: 0.0,
                right: 8.0,
                bottom: 0.0,
                left: 0.0,
            }),
    )
    .width(Fill)
    .height(Length::Fixed(TABSTRIP_HEIGHT))
    .style(move |_| container::Style {
        background: Some(Background::Color(palette.tab_bg)),
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn breadcrumbs<'a>(
    app: &'a App,
    path: &Option<PathBuf>,
    palette: Palette,
) -> Element<'a, Message> {
    let mut segments: Vec<String> = Vec::new();
    let root_name = app.workspace.root_name();
    match path {
        Some(path) => {
            segments.push(root_name);
            if let Ok(relative) = path.strip_prefix(&app.workspace.root) {
                for part in relative.iter() {
                    segments.push(part.to_string_lossy().to_string());
                }
            } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                segments.push(name.to_string());
            }
        }
        None => {
            if let Some(buf) = app.buffers.active() {
                segments.push(root_name);
                segments.push(buf.title.clone());
            }
        }
    }

    let mut crumb_row: Row<'a, Message> = Row::new().spacing(5).align_y(Alignment::Center);
    for (index, segment) in segments.iter().enumerate() {
        if index > 0 {
            crumb_row = crumb_row.push(
                text("›")
                    .size(12.0)
                    .color(palette.fg_dim),
            );
        }
        let is_last = index + 1 == segments.len();
        crumb_row = crumb_row.push(
            text(segment.clone())
                .size(11.5)
                .color(if is_last { palette.fg } else { palette.fg_muted }),
        );
    }

    let mut right: Row<'a, Message> = Row::new().spacing(8).align_y(Alignment::Center);
    if let Some(paused) = app.paused.as_ref() {
        if app.debug_buffer.is_some() && app.debug_buffer == app.buffers.active_id() {
            right = right.push(pill(
                format!("⏸ line {}", paused.line),
                palette.debug_line_border,
            ));
        }
    }
    if let Some(buf) = app.buffers.active() {
        let (line, col) = buf.cursor_position();
        right = right.push(
            text(format!("Ln {line}, Col {col}"))
                .size(11.0)
                .font(mono_font())
                .color(palette.fg_dim),
        );
    }

    let bar = row![crumb_row, Space::new().width(Fill), right]
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 14.0,
        });

    container(bar)
        .width(Fill)
        .height(Length::Fixed(BREADCRUMB_HEIGHT))
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.editor_bg)),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn flat_text_button<'a>(
    label: &'a str,
    message: Message,
    palette: Palette,
    color: Color,
    enabled: bool,
) -> Element<'a, Message> {
    button(text(label).size(11.5).color(if enabled { color } else { palette.fg_dim }))
        .on_press_maybe(enabled.then_some(message))
        .padding([4, 8])
        .style(ghost_button_style(palette, color))
        .into()
}

fn find_bar<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let status_text = match app.find_status {
        Some((0, 0)) => "No results".to_string(),
        Some((index, total)) if total > 0 => format!("{index}/{total}"),
        _ => String::new(),
    };

    let find_input = text_input("Find", &app.find_query)
        .id(FIND_INPUT_ID)
        .on_input(Message::FindQueryChanged)
        .on_submit(Message::FindNext)
        .padding([5, 8])
        .size(12.5)
        .width(Length::Fixed(190.0))
        .style(input_style(palette));

    let replace_input = text_input("Replace", &app.replace_query)
        .id(REPLACE_INPUT_ID)
        .on_input(Message::ReplaceQueryChanged)
        .on_submit(Message::ReplaceAll)
        .padding([5, 8])
        .size(12.5)
        .width(Length::Fixed(190.0))
        .style(input_style(palette));

    let bar = row![
        text("Find")
            .size(11.0)
            .font(bold_font())
            .color(palette.fg_dim),
        find_input,
        flat_text_button("↑", Message::FindPrev, palette, palette.fg, true),
        flat_text_button("↓", Message::FindNext, palette, palette.fg, true),
        container(text(status_text).size(11.0).color(palette.fg_dim)).width(Length::Fixed(64.0)),
        text("Replace")
            .size(11.0)
            .font(bold_font())
            .color(palette.fg_dim),
        replace_input,
        flat_text_button("Replace All", Message::ReplaceAll, palette, palette.fg, true),
        Space::new().width(Fill),
        button(icon(Icon::Close, 12.0, palette.fg_muted))
            .on_press(Message::CloseFind)
            .padding(6)
            .style(ghost_button_style(palette, palette.fg_muted)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 5.0,
        right: 10.0,
        bottom: 5.0,
        left: 12.0,
    });

    container(bar)
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.panel_bg)),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn editor_body<'a>(
    app: &'a App,
    buf: &'a crate::workspace::DocumentBuffer,
    palette: Palette,
) -> Element<'a, Message> {
    let id = buf.id;
    let bp_key = app.breakpoint_path(id);
    let enabled_bp = app.breakpoints.enabled_lines_for(&bp_key);
    let disabled_bp = app.breakpoints.disabled_lines_for(&bp_key);
    let paused_line = app.paused_line_for(id);
    let error_lines = app.error_lines_for(id);
    let (cursor_line, _) = buf.cursor_position();
    let line_count = buf.content.line_count().max(1);

    let gutter = view_gutter(
        line_count,
        cursor_line,
        &enabled_bp,
        &disabled_bp,
        paused_line,
        &error_lines,
        palette,
        move |line| Message::ToggleBreakpoint(bp_key.clone(), line),
    );

    let highlight_settings = IdeHighlightSettings {
        language: buf.language.clone(),
        theme: app.theme,
    };

    let editor = text_editor(&buf.content)
        .id(EDITOR_ID)
        .font(mono_font())
        .size(EDITOR_FONT_SIZE)
        .line_height(LineHeight::Absolute(Pixels(EDITOR_LINE_HEIGHT)))
        .padding(Padding {
            top: EDITOR_TOP_PAD,
            right: 14.0,
            bottom: EDITOR_TOP_PAD,
            left: 10.0,
        })
        .height(Length::Shrink)
        .wrapping(Wrapping::None)
        .on_action(Message::EditorAction)
        .highlight_with::<IdeHighlighter>(highlight_settings, |highlight, _| {
            highlight.to_format()
        })
        .style(editor_style(palette));

    let editor_row = row![gutter, editor]
        .width(Fill)
        .height(Length::Shrink)
        .align_y(Vertical::Top);

    scrollable(editor_row)
        .id(EDITOR_SCROLL_ID)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(11.0).scroller_width(8.0),
        ))
        .width(Fill)
        .height(Fill)
        .style(scrollable_style(palette))
        .into()
}

// ---------------------------------------------------------------------------------------------
// Bottom panel
// ---------------------------------------------------------------------------------------------

fn panel_area<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let header = panel_header(app, palette);
    let body: Element<'a, Message> = match app.panel_tab {
        PanelTab::Terminal => panels::terminal_view(app, palette),
        PanelTab::Problems => panels::problems_view(app, palette),
        PanelTab::DebugConsole => panels::debug_console_view(app, palette),
        PanelTab::Output => panels::output_view(app, palette),
    };

    container(column![header, body].width(Fill).height(Fill))
        .width(Fill)
        .height(Length::Fixed(app.panel_height))
        .style(surface_style(palette.panel_bg, palette.border, 1.0))
        .into()
}

fn panel_header<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let tabs = [
        (PanelTab::Terminal, "TERMINAL", Icon::Terminal),
        (PanelTab::Problems, "PROBLEMS", Icon::Problems),
        (PanelTab::DebugConsole, "DEBUG CONSOLE", Icon::Debug),
        (PanelTab::Output, "OUTPUT", Icon::Output),
    ];

    let mut tab_row: Row<'a, Message> = Row::new().spacing(2).align_y(Alignment::Center);
    for (tab, label, icon_kind) in tabs {
        let active = app.panel_tab == tab;
        let color = if active { palette.fg } else { palette.fg_muted };
        let mut content: Row<'a, Message> = Row::new().spacing(6).align_y(Alignment::Center);
        content = content.push(icon(icon_kind, 13.0, color));
        content = content.push(
            text(label)
                .size(11.0)
                .font(bold_font())
                .color(color),
        );
        if tab == PanelTab::Problems {
            let errors = app.diagnostic_count(DiagnosticSeverity::Error);
            let warnings = app.diagnostic_count(DiagnosticSeverity::Warning);
            if errors + warnings > 0 {
                content = content.push(pill(
                    format!("{errors}"),
                    if errors > 0 {
                        palette.error
                    } else {
                        palette.fg_muted
                    },
                ));
                if warnings > 0 {
                    content = content.push(pill(format!("{warnings}"), palette.warning));
                }
            }
        }
        if tab == PanelTab::Terminal {
            if let Some(term) = &app.terminal {
                content = content.push(
                    text(term.shell.clone())
                        .size(10.0)
                        .font(mono_font())
                        .color(palette.fg_dim),
                );
            }
        }

        let btn = button(content)
            .on_press(Message::PanelTabSelected(tab))
            .height(Length::Fixed(PANEL_HEADER_HEIGHT))
            .padding(Padding {
                top: 0.0,
                right: 10.0,
                bottom: 0.0,
                left: 10.0,
            })
            .style(move |_, status| {
                let bg = if active {
                    palette.panel_bg
                } else if matches!(status, button::Status::Hovered) {
                    palette.hover
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: color,
                    border: Border {
                        color: if active {
                            palette.accent
                        } else {
                            Color::TRANSPARENT
                        },
                        width: 0.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                }
            });
        tab_row = tab_row.push(btn);
    }

    let mut actions: Row<'a, Message> = Row::new().spacing(2).align_y(Alignment::Center);
    match app.panel_tab {
        PanelTab::Terminal => {
            actions = actions
                .push(panels::header_action(
                    Icon::Refresh,
                    "Restart terminal",
                    Message::TerminalRestart,
                    palette,
                ))
                .push(panels::header_action(
                    Icon::Trash,
                    "Clear terminal",
                    Message::TerminalClear,
                    palette,
                ));
        }
        PanelTab::Problems => {}
        PanelTab::DebugConsole => {
            actions = actions.push(panels::header_action(
                Icon::Trash,
                "Clear debug console",
                Message::ClearDebugConsole,
                palette,
            ));
        }
        PanelTab::Output => {
            actions = actions.push(panels::header_action(
                Icon::Trash,
                "Clear output",
                Message::ClearOutput,
                palette,
            ));
        }
    }
    actions = actions.push(panels::header_action(
        Icon::Close,
        "Hide panel",
        Message::ClosePanel,
        palette,
    ));

    let bar = row![tab_row, Space::new().width(Fill), actions]
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 0.0,
            right: 6.0,
            bottom: 0.0,
            left: 4.0,
        });

    container(bar)
        .width(Fill)
        .height(Length::Fixed(PANEL_HEADER_HEIGHT))
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.tab_bg)),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

// ---------------------------------------------------------------------------------------------
// Status bar
// ---------------------------------------------------------------------------------------------

fn status_bar<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let fg = palette.statusbar_fg;
    let dim = Color { a: 0.7, ..fg };

    let errors = app.diagnostic_count(DiagnosticSeverity::Error);
    let warnings = app.diagnostic_count(DiagnosticSeverity::Warning);

    let left = row![
        button(
            row![
                icon(Icon::Terminal, 12.0, fg),
                text(if app.terminal.is_some() {
                    "PTY ready"
                } else {
                    "No terminal"
                })
                .size(11.0)
                .color(fg),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
        )
        .on_press(Message::PanelTabSelected(PanelTab::Terminal))
        .padding([2, 6])
        .style(status_button_style(palette)),
        button(
            row![
                icon(Icon::Keyboard, 12.0, fg),
                text("F1 Commands").size(11.0).color(fg),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
        )
        .on_press(Message::MenuAction(Command::CommandPalette))
        .padding([2, 6])
        .style(status_button_style(palette)),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let problem_items = row![
        button(
            row![
                icon(Icon::Error, 12.0, fg),
                text(format!("{errors}")).size(11.0).color(fg),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
        )
        .on_press(Message::PanelTabSelected(PanelTab::Problems))
        .padding([2, 6])
        .style(status_button_style(palette)),
        button(
            row![
                icon(Icon::Warning, 12.0, fg),
                text(format!("{warnings}")).size(11.0).color(fg),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
        )
        .on_press(Message::PanelTabSelected(PanelTab::Problems))
        .padding([2, 6])
        .style(status_button_style(palette)),
    ]
    .spacing(0)
    .align_y(Alignment::Center);

    let (cursor, language, dirty, debug_label) = match app.buffers.active() {
        Some(buf) => {
            let (line, col) = buf.cursor_position();
            (
                format!("Ln {line}, Col {col}"),
                buf.language_display().to_string(),
                buf.dirty,
                Some(match app.run_state {
                    DebugState::Idle => None,
                    DebugState::Running => Some(("● Running", palette.accent)),
                    DebugState::Paused { .. } => Some(("⏸ Paused", palette.debug_line_border)),
                })
                .flatten(),
            )
        }
        None => ("Ln —, Col —".to_string(), "—".to_string(), false, None),
    };

    let mut right: Row<'a, Message> = Row::new().spacing(10).align_y(Alignment::Center);
    if let Some((label, color)) = debug_label {
        right = right.push(pill(label, color));
    }
    if dirty {
        right = right.push(
            text("● Unsaved")
                .size(11.0)
                .color(palette.warning),
        );
    }
    right = right
        .push(text("Spaces: 4").size(11.0).color(dim))
        .push(text("UTF-8").size(11.0).color(dim))
        .push(text("LF").size(11.0).color(dim))
        .push(text(language).size(11.0).color(fg))
        .push(text(cursor).size(11.0).color(fg))
        .push(text(app.theme.name()).size(11.0).color(dim));

    let bar = row![
        left,
        Space::new().width(6),
        problem_items,
        Space::new().width(Fill),
        right,
    ]
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 6.0,
    });

    container(bar)
        .width(Fill)
        .height(Length::Fixed(STATUSBAR_HEIGHT))
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.statusbar_bg)),
            ..Default::default()
        })
        .into()
}

// ---------------------------------------------------------------------------------------------
// Overlays
// ---------------------------------------------------------------------------------------------

fn prompt_overlay<'a>(app: &'a App, palette: Palette) -> Element<'a, Message> {
    let Some(prompt) = app.prompt.as_ref() else {
        return Space::new().width(0).height(0).into();
    };

    let entries = actions::prompt_entries(app, prompt);
    let selected = if entries.is_empty() {
        0
    } else {
        prompt.selected.min(entries.len() - 1)
    };
    let shown = entries.len().min(14);

    let backdrop = mouse_area(
        container(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.42))),
                ..Default::default()
            }),
    )
    .on_press(Message::PromptClosed);

    let input = text_input(prompt.kind.placeholder(), &prompt.query)
        .id(PROMPT_INPUT_ID)
        .on_input(Message::PromptQueryChanged)
        .on_submit(Message::PromptSubmit)
        .padding([11, 14])
        .size(14.5)
        .style(input_style(palette));

    let mut list: Column<'a, Message> = Column::new().spacing(1).width(Fill).padding(5);
    if shown == 0 {
        let hint = match prompt.kind {
            PromptKind::GoToLine => "Type a positive line number and press Enter.",
            PromptKind::QuickOpen => "No files match your search.",
            PromptKind::CommandPalette => "No commands match your search.",
        };
        list = list.push(
            container(text(hint).size(12.5).color(palette.fg_dim))
                .padding(14)
                .width(Fill),
        );
    }

    for index in 0..shown {
        let entry = &entries[index];
        let is_selected = index == selected;
        let title = entry.title();
        let subtitle = entry.subtitle(app);
        let shortcut = entry.shortcut().to_string();

        let mut content: Row<'a, Message> = Row::new().spacing(8).align_y(Alignment::Center);
        content = content.push(
            text(title)
                .size(13.0)
                .color(if is_selected {
                    palette.fg
                } else {
                    palette.fg_muted
                })
                .width(Fill),
        );
        if !subtitle.is_empty() {
            content = content.push(text(subtitle).size(11.0).color(palette.fg_dim));
        }
        if !shortcut.is_empty() {
            content = content.push(
                container(
                    text(shortcut)
                        .size(10.5)
                        .font(mono_font())
                        .color(palette.fg_muted),
                )
                .padding([1, 5])
                .style(move |_| container::Style {
                    background: Some(Background::Color(palette.panel_bg)),
                    border: Border {
                        color: palette.border_strong,
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                }),
            );
        }

        let btn = button(content)
            .on_press(Message::PromptClicked(index))
            .width(Fill)
            .height(Length::Fixed(32.0))
            .padding(Padding {
                top: 0.0,
                right: 10.0,
                bottom: 0.0,
                left: 10.0,
            })
            .style(move |_, status| {
                let bg = if is_selected {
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
                        color: if is_selected {
                            rgba(palette.accent, 0.45)
                        } else {
                            Color::TRANSPARENT
                        },
                        width: if is_selected { 1.0 } else { 0.0 },
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                }
            });
        list = list.push(btn);
    }

    let list_height = if shown == 0 {
        46.0
    } else {
        (shown as f32 * 33.0 + 12.0).min(420.0)
    };
    let results = container(
        scrollable(list)
            .height(Length::Fixed(list_height))
            .width(Fill)
            .style(scrollable_style(palette)),
    )
    .width(Fill);

    let footer = container(
        row![
            hint_key("↑↓", "navigate", palette),
            hint_key("Enter", "select", palette),
            hint_key("Esc", "close", palette),
            Space::new().width(Fill),
            text(format!("{} result(s)", entries.len()))
                .size(10.5)
                .color(palette.fg_dim),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 6.0,
            right: 12.0,
            bottom: 8.0,
            left: 12.0,
        }),
    )
    .width(Fill)
    .style(move |_| container::Style {
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    let panel = container(column![
        container(input).padding(10).width(Fill),
        rule::horizontal(1).style(move |_| rule::Style {
            color: palette.border,
            radius: 0.0.into(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        }),
        results,
        footer,
    ])
    .width(Length::Fixed(640.0))
    .style(menu_style(palette));

    let positioned = container(opaque(panel))
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Vertical::Top)
        .padding(Padding {
            top: 88.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });

    stack(vec![backdrop.into(), positioned.into()])
        .width(Fill)
        .height(Fill)
        .into()
}

fn hint_key<'a>(key: &'a str, label: &'a str, palette: Palette) -> Element<'a, Message> {
    row![
        container(
            text(key)
                .size(10.0)
                .font(mono_font())
                .color(palette.fg_muted),
        )
        .padding([1, 4])
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.panel_bg)),
            border: Border {
                color: palette.border_strong,
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        }),
        text(label).size(10.5).color(palette.fg_dim),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

fn info_overlay<'a>(page: InfoPage, palette: Palette) -> Element<'a, Message> {
    let (title, icon_kind, width) = match page {
        InfoPage::Shortcuts => ("Keyboard Shortcuts", Icon::Keyboard, 620.0),
        InfoPage::About => ("About Rune Studio", Icon::Rune, 600.0),
    };

    let backdrop = mouse_area(
        container(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.42))),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseInfo);

    let mut content: Column<'a, Message> = Column::new().spacing(6).width(Fill);

    match page {
        InfoPage::Shortcuts => {
            content = content.push(
                text("Press a shortcut anywhere in the editor. Terminal and prompt inputs grab plain keys while focused.")
                    .size(12.0)
                    .color(palette.fg_dim),
            );
            content = content.push(Space::new().height(4));
            for command in Command::ALL.iter().copied() {
                let shortcut = command.shortcut();
                if shortcut.is_empty() {
                    continue;
                }
                content = content.push(
                    row![
                        text(format!("{} · {}", command.category(), command.title()))
                            .size(12.5)
                            .color(palette.fg)
                            .width(Fill),
                        container(
                            text(shortcut)
                                .size(11.0)
                                .font(mono_font())
                                .color(palette.fg),
                        )
                        .padding([3, 7])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(palette.panel_bg)),
                            border: Border {
                                color: palette.border_strong,
                                width: 1.0,
                                radius: 4.0.into(),
                            },
                            ..Default::default()
                        }),
                    ]
                    .align_y(Alignment::Center)
                    .padding([4, 2]),
                );
            }
        }
        InfoPage::About => {
            content = content.push(
                text("A native desktop IDE built entirely in Rust.")
                    .size(14.0)
                    .font(bold_font())
                    .color(palette.fg),
            );
            content = content.push(
                text("Rune Studio pairs a VS Code-style workbench with the Rune scripting VM: a workspace explorer, multi-tab syntax-highlighted editor, integrated PTY terminal, and a breakpoint debugger with call stacks and locals.")
                    .size(12.5)
                    .color(palette.fg_muted)
                    .wrapping(Wrapping::WordOrGlyph),
            );
            content = content.push(Space::new().height(6));
            let rows: [(&str, &str); 7] = [
                ("UI toolkit", "iced 0.14 (wgpu renderer)"),
                ("Scripting VM", "Rune 0.14.2"),
                ("Terminal", "portable-pty + vte ANSI parser"),
                ("Editor", "Custom Runetokenizer + gutter with breakpoints"),
                ("Themes", "Obsidian Dark · Tokyo Night · One Light"),
                ("Version", env!("CARGO_PKG_VERSION")),
                ("License", "MIT"),
            ];
            for (key, value) in rows {
                content = content.push(
                    row![
                        text(key)
                            .size(12.0)
                            .color(palette.fg_dim)
                            .width(Length::Fixed(120.0)),
                        text(value)
                            .size(12.5)
                            .font(mono_font())
                            .color(palette.fg),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .padding([3, 2]),
                );
            }
            content = content.push(Space::new().height(8));
            content = content.push(
                text("Debugging shortcuts: F5 debug / continue · F10 step over · F11 step into · Shift+F11 step out · Shift+F5 stop · F9 toggle breakpoint · Ctrl+F5 run without debugging.")
                    .size(12.0)
                    .color(palette.fg_muted)
                    .wrapping(Wrapping::WordOrGlyph),
            );
        }
    }

    let header = row![
        icon(icon_kind, 18.0, palette.accent),
        text(title)
            .size(15.0)
            .font(bold_font())
            .color(palette.fg)
            .width(Fill),
        button(icon(Icon::Close, 13.0, palette.fg_muted))
            .on_press(Message::CloseInfo)
            .padding(5)
            .style(ghost_button_style(palette, palette.fg_muted)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 12.0,
        right: 12.0,
        bottom: 10.0,
        left: 16.0,
    });

    let scroll_height = match page {
        InfoPage::Shortcuts => 430.0,
        InfoPage::About => 330.0,
    };

    let modal = container(column![
        header,
        rule::horizontal(1).style(move |_| rule::Style {
            color: palette.border,
            radius: 0.0.into(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        }),
        container(
            scrollable(content.padding(Padding {
                top: 12.0,
                right: 16.0,
                bottom: 14.0,
                left: 16.0,
            }))
            .height(Length::Fixed(scroll_height))
            .width(Fill)
            .style(scrollable_style(palette))
        )
        .width(Fill),
        rule::horizontal(1).style(move |_| rule::Style {
            color: palette.border,
            radius: 0.0.into(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        }),
        container(
            row![
                hint_key("Esc", "close", palette),
                Space::new().width(Fill),
                text("Rune Studio")
                    .size(10.5)
                    .color(palette.fg_dim),
            ]
            .align_y(Alignment::Center)
            .padding([8, 14]),
        )
        .width(Fill),
    ])
    .width(Length::Fixed(width))
    .style(menu_style(palette));

    let positioned = container(opaque(modal))
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Vertical::Center)
        .padding(24);

    stack(vec![backdrop.into(), positioned.into()])
        .width(Fill)
        .height(Fill)
        .into()
}

fn confirm_close_overlay<'a>(app: &'a App, palette: Palette, id: BufferId) -> Element<'a, Message> {
    let title = app
        .buffers
        .find_by_id(id)
        .map(|b| b.title.clone())
        .unwrap_or_else(|| "this file".to_string());
    let is_untitled = app
        .buffers
        .find_by_id(id)
        .map(|b| b.path.is_none())
        .unwrap_or(false);

    let backdrop = mouse_area(
        container(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.42))),
                ..Default::default()
            }),
    )
    .on_press(Message::ConfirmCloseCancel);

    let save_label = if is_untitled { "Save As…" } else { "Save" };
    let buttons = row![
        Space::new().width(Fill),
        button(text("Cancel").size(12.5).color(palette.fg))
            .on_press(Message::ConfirmCloseCancel)
            .padding([7, 14])
            .style(ghost_button_style(palette, palette.fg)),
        button(text("Don't Save").size(12.5).color(palette.error))
            .on_press(Message::ConfirmCloseDiscard)
            .padding([7, 14])
            .style(accent_button_style(palette, palette.error)),
        button(text(save_label).size(12.5))
            .on_press(Message::ConfirmCloseSave)
            .padding([7, 14])
            .style(accent_button_style(palette, palette.accent)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let dialog = container(
        column![
            row![
                icon(Icon::Warning, 20.0, palette.warning),
                text(format!("Save changes to {title}?"))
                    .size(15.0)
                    .font(bold_font())
                    .color(palette.fg),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            Space::new().height(4),
            text("Your changes will be lost if you don't save them.")
                .size(12.5)
                .color(palette.fg_muted),
            Space::new().height(10),
            buttons,
        ]
        .spacing(6)
        .width(Fill),
    )
    .width(Length::Fixed(480.0))
    .padding(20)
    .style(menu_style(palette));

    let positioned = container(opaque(dialog))
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Vertical::Center)
        .padding(24);

    stack(vec![backdrop.into(), positioned.into()])
        .width(Fill)
        .height(Fill)
        .into()
}

fn toast_overlay<'a>(palette: Palette, toast: &'a Toast) -> Element<'a, Message> {
    let (color, icon_kind) = match toast.kind {
        ToastKind::Info => (palette.info, Icon::Info),
        ToastKind::Success => (palette.success, Icon::Info),
        ToastKind::Warning => (palette.warning, Icon::Warning),
        ToastKind::Error => (palette.error, Icon::Error),
    };

    let card = container(
        row![
            icon(icon_kind, 16.0, color),
            text(toast.text.clone())
                .size(12.5)
                .color(palette.fg)
                .width(Fill)
                .wrapping(Wrapping::WordOrGlyph),
            icon(Icon::Close, 11.0, palette.fg_dim),
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 10.0,
        right: 12.0,
        bottom: 10.0,
        left: 12.0,
    })
    .max_width(520.0)
    .style(toast_style(palette, color));

    let clickable = mouse_area(card).on_press(Message::ToastDismiss);

    container(clickable)
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::End)
        .align_y(Vertical::Bottom)
        .padding(Padding {
            top: 0.0,
            right: 16.0,
            bottom: STATUSBAR_HEIGHT + 16.0,
            left: 0.0,
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_group_separators_only_precede_grouped_commands() {
        assert!(starts_menu_group(Command::OpenFolder));
        assert!(starts_menu_group(Command::ShowShortcuts));
        assert!(!starts_menu_group(Command::NewFile));
        assert!(!starts_menu_group(Command::SaveAs));
        assert!(!starts_menu_group(Command::ShowAbout));
    }

    #[test]
    fn dropdown_positions_increase_left_to_right() {
        let xs: Vec<f32> = MenuKind::ALL.iter().map(|k| menu_dropdown_x(*k)).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    }
}
