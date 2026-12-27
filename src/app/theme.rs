use iced::widget::{button, container, scrollable, text_editor, text_input};
use iced::{Background, Border, Color, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IdeThemeKind {
    #[default]
    ObsidianDark,
    TokyoNight,
    OneLight,
}

impl IdeThemeKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::ObsidianDark => "Obsidian Dark",
            Self::TokyoNight => "Tokyo Night",
            Self::OneLight => "One Light",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::ObsidianDark => Self::TokyoNight,
            Self::TokyoNight => Self::OneLight,
            Self::OneLight => Self::ObsidianDark,
        }
    }

    pub fn to_iced_theme(self) -> Theme {
        match self {
            Self::ObsidianDark => Theme::Dark,
            Self::TokyoNight => Theme::TokyoNight,
            Self::OneLight => Theme::Light,
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::ObsidianDark => Palette::obsidian_dark(),
            Self::TokyoNight => Palette::tokyo_night(),
            Self::OneLight => Palette::one_light(),
        }
    }

    pub fn highlighter_theme(self) -> iced_highlighter_theme::Theme {
        match self {
            Self::ObsidianDark => iced_highlighter_theme::Theme::Base16Ocean,
            Self::TokyoNight => iced_highlighter_theme::Theme::Base16Mocha,
            Self::OneLight => iced_highlighter_theme::Theme::InspiredGitHub,
        }
    }
}

pub mod iced_highlighter_theme {
    pub use iced::highlighter::Theme;
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub titlebar_bg: Color,
    pub activity_bg: Color,
    pub sidebar_bg: Color,
    pub editor_bg: Color,
    pub gutter_bg: Color,
    pub panel_bg: Color,
    pub tab_bg: Color,
    pub tab_active_bg: Color,
    pub statusbar_bg: Color,
    pub statusbar_fg: Color,
    pub modal_bg: Color,

    pub border: Color,
    pub border_strong: Color,

    pub fg: Color,
    pub fg_muted: Color,
    pub fg_dim: Color,

    pub accent: Color,
    pub accent_soft: Color,
    pub hover: Color,
    pub selection: Color,

    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub info: Color,
    pub breakpoint: Color,
    pub debug_line: Color,
    pub debug_line_border: Color,

    // Syntax highlighting colors
    pub syn_keyword: Color,
    pub syn_control: Color,
    pub syn_type: Color,
    pub syn_function: Color,
    pub syn_string: Color,
    pub syn_number: Color,
    pub syn_comment: Color,
    pub syn_operator: Color,
    pub syn_macro: Color,
    pub syn_attribute: Color,
    pub syn_boolean: Color,
    pub syn_variable: Color,
    pub syn_punctuation: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

impl Palette {
    pub const fn obsidian_dark() -> Self {
        Self {
            titlebar_bg: rgb(24, 24, 28),
            activity_bg: rgb(20, 20, 24),
            sidebar_bg: rgb(28, 29, 34),
            editor_bg: rgb(30, 31, 36),
            gutter_bg: rgb(26, 27, 32),
            panel_bg: rgb(25, 26, 31),
            tab_bg: rgb(24, 25, 29),
            tab_active_bg: rgb(30, 31, 36),
            statusbar_bg: rgb(42, 86, 153),
            statusbar_fg: rgb(240, 244, 250),
            modal_bg: rgb(36, 38, 46),

            border: rgb(45, 48, 56),
            border_strong: rgb(62, 66, 78),

            fg: rgb(220, 224, 232),
            fg_muted: rgb(154, 162, 178),
            fg_dim: rgb(104, 112, 128),

            accent: rgb(86, 156, 245),
            accent_soft: rgba(86, 156, 245, 0.16),
            hover: rgba(255, 255, 255, 0.06),
            selection: rgba(58, 110, 185, 0.35),

            success: rgb(115, 201, 145),
            warning: rgb(229, 192, 123),
            error: rgb(240, 113, 120),
            info: rgb(97, 175, 239),
            breakpoint: rgb(229, 72, 77),
            debug_line: rgba(229, 192, 123, 0.18),
            debug_line_border: rgb(229, 192, 123),

            syn_keyword: rgb(198, 120, 221),
            syn_control: rgb(224, 108, 160),
            syn_type: rgb(229, 192, 123),
            syn_function: rgb(97, 175, 239),
            syn_string: rgb(152, 195, 121),
            syn_number: rgb(209, 154, 102),
            syn_comment: rgb(106, 115, 125),
            syn_operator: rgb(86, 182, 194),
            syn_macro: rgb(86, 182, 194),
            syn_attribute: rgb(229, 192, 123),
            syn_boolean: rgb(209, 154, 102),
            syn_variable: rgb(220, 224, 232),
            syn_punctuation: rgb(171, 178, 191),
        }
    }

    pub const fn tokyo_night() -> Self {
        Self {
            titlebar_bg: rgb(22, 22, 30),
            activity_bg: rgb(19, 20, 28),
            sidebar_bg: rgb(24, 25, 34),
            editor_bg: rgb(26, 27, 38),
            gutter_bg: rgb(22, 23, 33),
            panel_bg: rgb(22, 22, 30),
            tab_bg: rgb(20, 21, 29),
            tab_active_bg: rgb(26, 27, 38),
            statusbar_bg: rgb(122, 162, 247),
            statusbar_fg: rgb(18, 20, 30),
            modal_bg: rgb(31, 35, 53),

            border: rgb(41, 46, 66),
            border_strong: rgb(65, 72, 104),

            fg: rgb(192, 202, 245),
            fg_muted: rgb(138, 148, 186),
            fg_dim: rgb(86, 95, 137),

            accent: rgb(122, 162, 247),
            accent_soft: rgba(122, 162, 247, 0.16),
            hover: rgba(192, 202, 245, 0.07),
            selection: rgba(54, 74, 130, 0.45),

            success: rgb(158, 206, 106),
            warning: rgb(224, 175, 104),
            error: rgb(247, 118, 142),
            info: rgb(125, 207, 255),
            breakpoint: rgb(247, 118, 142),
            debug_line: rgba(224, 175, 104, 0.18),
            debug_line_border: rgb(224, 175, 104),

            syn_keyword: rgb(187, 154, 247),
            syn_control: rgb(247, 118, 142),
            syn_type: rgb(42, 195, 222),
            syn_function: rgb(122, 162, 247),
            syn_string: rgb(158, 206, 106),
            syn_number: rgb(255, 158, 100),
            syn_comment: rgb(86, 95, 137),
            syn_operator: rgb(137, 221, 255),
            syn_macro: rgb(125, 207, 255),
            syn_attribute: rgb(224, 175, 104),
            syn_boolean: rgb(255, 158, 100),
            syn_variable: rgb(192, 202, 245),
            syn_punctuation: rgb(169, 177, 214),
        }
    }

    pub const fn one_light() -> Self {
        Self {
            titlebar_bg: rgb(230, 232, 236),
            activity_bg: rgb(222, 225, 230),
            sidebar_bg: rgb(240, 242, 245),
            editor_bg: rgb(250, 250, 252),
            gutter_bg: rgb(244, 245, 248),
            panel_bg: rgb(242, 243, 246),
            tab_bg: rgb(232, 234, 238),
            tab_active_bg: rgb(250, 250, 252),
            statusbar_bg: rgb(64, 120, 242),
            statusbar_fg: rgb(255, 255, 255),
            modal_bg: rgb(255, 255, 255),

            border: rgb(212, 215, 222),
            border_strong: rgb(184, 189, 200),

            fg: rgb(56, 58, 66),
            fg_muted: rgb(100, 104, 114),
            fg_dim: rgb(146, 150, 160),

            accent: rgb(64, 120, 242),
            accent_soft: rgba(64, 120, 242, 0.14),
            hover: rgba(0, 0, 0, 0.05),
            selection: rgba(64, 120, 242, 0.22),

            success: rgb(56, 142, 60),
            warning: rgb(183, 121, 31),
            error: rgb(211, 47, 47),
            info: rgb(2, 136, 209),
            breakpoint: rgb(211, 47, 47),
            debug_line: rgba(245, 198, 66, 0.26),
            debug_line_border: rgb(196, 134, 0),

            syn_keyword: rgb(166, 38, 164),
            syn_control: rgb(196, 26, 96),
            syn_type: rgb(193, 132, 1),
            syn_function: rgb(64, 120, 242),
            syn_string: rgb(80, 161, 79),
            syn_number: rgb(152, 104, 1),
            syn_comment: rgb(148, 152, 160),
            syn_operator: rgb(1, 132, 188),
            syn_macro: rgb(1, 132, 188),
            syn_attribute: rgb(193, 132, 1),
            syn_boolean: rgb(152, 104, 1),
            syn_variable: rgb(56, 58, 66),
            syn_punctuation: rgb(105, 108, 119),
        }
    }
}

pub fn surface_style(bg: Color, border_color: Color, border_width: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_color,
            width: border_width,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn rounded_panel_style(
    bg: Color,
    border_color: Color,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn ghost_button_style(p: Palette, fg: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => p.hover,
            button::Status::Pressed => p.accent_soft,
            _ => Color::TRANSPARENT,
        };
        let text_color = match status {
            button::Status::Disabled => p.fg_dim,
            _ => fg,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn accent_button_style(p: Palette, color: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let alpha = match status {
            button::Status::Hovered => 0.28,
            button::Status::Pressed => 0.38,
            button::Status::Disabled => 0.06,
            _ => 0.16,
        };
        button::Style {
            background: Some(Background::Color(Color { a: alpha, ..color })),
            text_color: if matches!(status, button::Status::Disabled) {
                p.fg_dim
            } else {
                color
            },
            border: Border {
                color: Color { a: 0.45, ..color },
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn tree_row_style(p: Palette, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if selected {
            p.accent_soft
        } else if matches!(status, button::Status::Hovered) {
            p.hover
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if selected { p.fg } else { p.fg_muted },
            border: Border {
                radius: 3.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn editor_style(p: Palette) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, _| text_editor::Style {
        background: Background::Color(p.editor_bg),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        placeholder: p.fg_dim,
        value: p.fg,
        selection: p.selection,
    }
}

pub fn input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let focused = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: Background::Color(p.panel_bg),
            border: Border {
                color: if focused { p.accent } else { p.border_strong },
                width: 1.0,
                radius: 4.0.into(),
            },
            icon: p.fg_muted,
            placeholder: p.fg_dim,
            value: p.fg,
            selection: p.selection,
        }
    }
}

pub fn scrollable_style(p: Palette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_, status| {
        let is_hovered = matches!(
            status,
            scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
        );
        let scroller_color = if is_hovered {
            p.border_strong
        } else {
            Color {
                a: 0.45,
                ..p.fg_dim
            }
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: Background::Color(scroller_color),
                border: Border {
                    radius: 3.0.into(),
                    ..Default::default()
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            auto_scroll: scrollable::AutoScroll {
                background: Background::Color(p.modal_bg),
                border: Border::default(),
                shadow: iced::Shadow::default(),
                icon: p.fg,
            },
        }
    }
}

pub fn tab_close_button_style(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let base = if active { p.tab_active_bg } else { p.tab_bg };
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => {
                Color { a: 0.22, ..p.error }
            }
            _ => base,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                p.fg
            } else {
                p.fg_muted
            },
            border: Border {
                color: if active { p.accent } else { p.border },
                width: if active { 1.0 } else { 0.0 },
                radius: 0.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn tab_select_button_style(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            p.tab_active_bg
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            p.hover
        } else {
            p.tab_bg
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.fg } else { p.fg_muted },
            border: Border {
                color: if active { p.accent } else { p.border },
                width: if active { 1.0 } else { 0.0 },
                radius: 0.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn status_button_style(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => Color { a: 0.16, ..Color::WHITE },
            button::Status::Pressed => Color { a: 0.26, ..Color::WHITE },
            _ => Color::TRANSPARENT,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.statusbar_fg,
            border: Border {
                radius: 3.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn terminal_input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, _| text_input::Style {
        background: Background::Color(p.panel_bg),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 4.0.into(),
        },
        icon: p.fg_muted,
        placeholder: p.fg_dim,
        value: p.fg,
        selection: p.selection,
    }
}

pub fn menu_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.modal_bg)),
        border: Border {
            color: p.border_strong,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: iced::Vector::new(0.0, 6.0),
            blur_radius: 20.0,
        },
        ..Default::default()
    }
}

pub fn toast_style(p: Palette, color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.modal_bg)),
        border: Border {
            color,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.4),
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    }
}
