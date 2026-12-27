//! Small, self-contained inline SVG icons used across the chrome and panels.
//!
//! Every icon is a 24x24 stroke icon rendered as a single-color symbolic SVG so
//! iced can tint it with the active palette color.

use iced::widget::svg;
use iced::{Color, Element, Length};

use crate::app::Message;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Explorer,
    Search,
    Debug,
    Play,
    Stop,
    StepOver,
    StepInto,
    StepOut,
    Refresh,
    Collapse,
    NewFile,
    Folder,
    FolderOpen,
    File,
    Close,
    Theme,
    Terminal,
    Error,
    Warning,
    Info,
    Trash,
    ChevronRight,
    ChevronDown,
    Breakpoint,
    Keyboard,
    Command,
    Output,
    Problems,
    Rune,
}

impl Icon {
    fn body(self) -> &'static str {
        match self {
            Icon::Explorer => r#"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>"#,
            Icon::Search => r#"<circle cx="11" cy="11" r="7.5"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>"#,
            Icon::Debug => r#"<rect x="8" y="6" width="8" height="14" rx="4"/><line x1="3" y1="13" x2="8" y2="13"/><line x1="16" y1="13" x2="21" y2="13"/><line x1="4" y1="7" x2="8" y2="10"/><line x1="20" y1="7" x2="16" y2="10"/><line x1="4" y1="19" x2="8" y2="16"/><line x1="20" y1="19" x2="16" y2="16"/><line x1="12" y1="2" x2="12" y2="6"/>"#,
            Icon::Play => r#"<polygon points="6 3 20 12 6 21 6 3" fill="black"/>"#,
            Icon::Stop => r#"<rect x="6" y="6" width="12" height="12" rx="1.5" fill="black"/>"#,
            Icon::StepOver => r#"<line x1="12" y1="3" x2="12" y2="14"/><polyline points="8 10 12 14 16 10"/><line x1="5" y1="20" x2="19" y2="20"/>"#,
            Icon::StepInto => r#"<line x1="12" y1="3" x2="12" y2="14"/><polyline points="8 10 12 14 16 10"/><circle cx="12" cy="20" r="1.6" fill="black"/>"#,
            Icon::StepOut => r#"<line x1="12" y1="21" x2="12" y2="10"/><polyline points="8 14 12 10 16 14"/><circle cx="12" cy="4" r="1.6" fill="black"/>"#,
            Icon::Refresh => r#"<polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/>"#,
            Icon::Collapse => r#"<polyline points="4 14 10 14 10 20"/><polyline points="20 10 14 10 14 4"/><line x1="14" y1="10" x2="21" y2="3"/><line x1="3" y1="21" x2="10" y2="14"/>"#,
            Icon::NewFile => r#"<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="12" y1="18" x2="12" y2="12"/><line x1="9" y1="15" x2="15" y2="15"/>"#,
            Icon::Folder => r#"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>"#,
            Icon::FolderOpen => r#"<path d="M2 8V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2v1"/><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2l2.5-9h19z"/>"#,
            Icon::File => r#"<path d="M13 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><polyline points="13 2 13 9 20 9"/>"#,
            Icon::Close => r#"<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>"#,
            Icon::Theme => r#"<circle cx="12" cy="12" r="4.5"/><line x1="12" y1="2" x2="12" y2="4"/><line x1="12" y1="20" x2="12" y2="22"/><line x1="2" y1="12" x2="4" y2="12"/><line x1="20" y1="12" x2="22" y2="12"/><line x1="4.9" y1="4.9" x2="6.3" y2="6.3"/><line x1="17.7" y1="17.7" x2="19.1" y2="19.1"/><line x1="4.9" y1="19.1" x2="6.3" y2="17.7"/><line x1="17.7" y1="6.3" x2="19.1" y2="4.9"/>"#,
            Icon::Terminal => r#"<polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/>"#,
            Icon::Error => r#"<circle cx="12" cy="12" r="9.5"/><line x1="15" y1="9" x2="9" y2="15"/><line x1="9" y1="9" x2="15" y2="15"/>"#,
            Icon::Warning => r#"<path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13.5"/><line x1="12" y1="17" x2="12.01" y2="17"/>"#,
            Icon::Info => r#"<circle cx="12" cy="12" r="9.5"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/>"#,
            Icon::Trash => r#"<polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#,
            Icon::ChevronRight => r#"<polyline points="9 18 15 12 9 6"/>"#,
            Icon::ChevronDown => r#"<polyline points="6 9 12 15 18 9"/>"#,
            Icon::Breakpoint => r#"<circle cx="12" cy="12" r="6" fill="black"/>"#,
            Icon::Keyboard => r#"<rect x="2" y="6" width="20" height="12" rx="2"/><line x1="6" y1="10" x2="6.01" y2="10"/><line x1="10" y1="10" x2="10.01" y2="10"/><line x1="14" y1="10" x2="14.01" y2="10"/><line x1="18" y1="10" x2="18.01" y2="10"/><line x1="8" y1="14" x2="16" y2="14"/>"#,
            Icon::Command => r#"<path d="M18 3a3 3 0 0 0-3 3v12a3 3 0 0 0 3 3 3 3 0 0 0 3-3 3 3 0 0 0-3-3H6a3 3 0 0 0-3 3 3 3 0 0 0 3 3 3 3 0 0 0 3-3V6a3 3 0 0 0-3-3 3 3 0 0 0-3 3 3 3 0 0 0 3 3h12a3 3 0 0 0 3-3 3 3 0 0 0-3-3z"/>"#,
            Icon::Output => r#"<line x1="4" y1="6" x2="20" y2="6"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="18" x2="14" y2="18"/>"#,
            Icon::Problems => r#"<path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13.5"/><line x1="12" y1="17" x2="12.01" y2="17"/>"#,
            Icon::Rune => r#"<polygon points="12 2 22 8.5 22 15.5 12 22 2 15.5 2 8.5 12 2"/><line x1="12" y1="22" x2="12" y2="12"/><line x1="2" y1="8.5" x2="12" y2="12"/><line x1="22" y1="8.5" x2="12" y2="12"/>"#,
        }
    }
}

/// Render an icon as a tinted SVG element.
pub fn icon<'a>(kind: Icon, size: f32, color: Color) -> Element<'a, Message> {
    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        kind.body()
    );
    svg(svg::Handle::from_memory(markup.into_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
}
