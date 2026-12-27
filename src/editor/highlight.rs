use std::ops::Range;

use iced::advanced::text::highlighter::{self, Format};
use iced::{Color, Font};

use crate::app::theme::{IdeThemeKind, Palette};

/// Settings for the native Rune / generic IDE syntax highlighter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdeHighlightSettings {
    pub language: String,
    pub theme: IdeThemeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    Control,
    Type,
    Function,
    String,
    Number,
    Comment,
    Operator,
    Macro,
    Attribute,
    Boolean,
    Punctuation,
}

impl TokenKind {
    pub fn color(self, p: &Palette) -> Color {
        match self {
            Self::Plain => p.syn_variable,
            Self::Keyword => p.syn_keyword,
            Self::Control => p.syn_control,
            Self::Type => p.syn_type,
            Self::Function => p.syn_function,
            Self::String => p.syn_string,
            Self::Number => p.syn_number,
            Self::Comment => p.syn_comment,
            Self::Operator => p.syn_operator,
            Self::Macro => p.syn_macro,
            Self::Attribute => p.syn_attribute,
            Self::Boolean => p.syn_boolean,
            Self::Punctuation => p.syn_punctuation,
        }
    }
}

#[derive(Debug)]
pub struct IdeHighlighter {
    settings: IdeHighlightSettings,
    palette: Palette,
    current_line: usize,
    in_block_comment: bool,
    fallback: Option<iced::highlighter::Highlighter>,
}

impl IdeHighlighter {
    fn uses_native_rune(&self) -> bool {
        matches!(self.settings.language.as_str(), "rn" | "rune")
    }

    fn make_fallback(settings: &IdeHighlightSettings) -> Option<iced::highlighter::Highlighter> {
        if matches!(settings.language.as_str(), "rn" | "rune") {
            return None;
        }
        let h_settings = iced::highlighter::Settings {
            theme: settings.theme.highlighter_theme(),
            token: settings.language.clone(),
        };
        Some(highlighter::Highlighter::new(&h_settings))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IdeHighlight {
    pub color: Option<Color>,
    pub font: Option<Font>,
}

impl IdeHighlight {
    pub fn to_format(&self) -> Format<Font> {
        Format {
            color: self.color,
            font: self.font,
        }
    }
}

impl highlighter::Highlighter for IdeHighlighter {
    type Settings = IdeHighlightSettings;
    type Highlight = IdeHighlight;
    type Iterator<'a> = Box<dyn Iterator<Item = (Range<usize>, Self::Highlight)> + 'a>;

    fn new(settings: &Self::Settings) -> Self {
        Self {
            settings: settings.clone(),
            palette: settings.theme.palette(),
            current_line: 0,
            in_block_comment: false,
            fallback: Self::make_fallback(settings),
        }
    }

    fn update(&mut self, new_settings: &Self::Settings) {
        self.settings = new_settings.clone();
        self.palette = new_settings.theme.palette();
        self.fallback = Self::make_fallback(new_settings);
        self.change_line(0);
    }

    fn change_line(&mut self, line: usize) {
        self.current_line = line;
        if line == 0 {
            self.in_block_comment = false;
        }
        if let Some(fb) = &mut self.fallback {
            fb.change_line(line);
        }
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.current_line += 1;

        if let Some(fb) = &mut self.fallback {
            let iter = fb.highlight_line(line).map(|(range, h)| {
                let fmt = h.to_format();
                (
                    range,
                    IdeHighlight {
                        color: fmt.color,
                        font: fmt.font,
                    },
                )
            });
            let collected: Vec<_> = iter.collect();
            return Box::new(collected.into_iter());
        }

        if self.uses_native_rune() {
            let tokens = tokenize_rune_line(line, &mut self.in_block_comment);
            let p = self.palette;
            let mapped: Vec<_> = tokens
                .into_iter()
                .map(|(range, kind)| {
                    (
                        range,
                        IdeHighlight {
                            color: Some(kind.color(&p)),
                            font: None,
                        },
                    )
                })
                .collect();
            return Box::new(mapped.into_iter());
        }

        Box::new(std::iter::empty())
    }

    fn current_line(&self) -> usize {
        self.current_line
    }
}

const RUNE_KEYWORDS: &[&str] = &[
    "let", "mut", "fn", "pub", "struct", "enum", "impl", "const", "mod", "use", "as", "async",
    "move", "self", "Self", "super", "crate", "type", "where", "is", "not", "in", "select",
];

const RUNE_CONTROL: &[&str] = &[
    "if", "else", "match", "for", "while", "loop", "break", "continue", "return", "yield", "await",
];

const RUNE_BOOLEANS: &[&str] = &["true", "false", "Some", "None", "Ok", "Err"];

const RUNE_BUILTINS: &[&str] = &[
    "println", "print", "dbg", "format", "panic", "assert", "assert_eq", "Vec", "Object", "Tuple",
    "String", "Option", "Result", "Generator", "Stream", "Future",
];

pub fn tokenize_rune_line(line: &str, in_block_comment: &mut bool) -> Vec<(Range<usize>, TokenKind)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        if *in_block_comment {
            let start = i;
            if let Some(rel_end) = line[i..].find("*/") {
                i += rel_end + 2;
                *in_block_comment = false;
            } else {
                i = len;
            }
            out.push((start..i, TokenKind::Comment));
            continue;
        }

        let b = bytes[i];

        // Whitespace
        if b.is_ascii_whitespace() {
            let start = i;
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            out.push((start..i, TokenKind::Plain));
            continue;
        }

        // Line comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            out.push((i..len, TokenKind::Comment));
            break;
        }

        // Block comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            if let Some(rel_end) = line[i..].find("*/") {
                i += rel_end + 2;
            } else {
                i = len;
                *in_block_comment = true;
            }
            out.push((start..i, TokenKind::Comment));
            continue;
        }

        // Attribute #[...]
        if b == b'#' && i + 1 < len && bytes[i + 1] == b'[' {
            let start = i;
            let mut depth = 0usize;
            while i < len {
                if bytes[i] == b'[' {
                    depth += 1;
                } else if bytes[i] == b']' {
                    depth = depth.saturating_sub(1);
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                    continue;
                }
                i += 1;
            }
            out.push((start..i, TokenKind::Attribute));
            continue;
        }

        // Strings: "...", '...', or Rune template `...`
        if b == b'"' || b == b'`' || b == b'\'' {
            let quote = b;
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push((start..i, TokenKind::String));
            continue;
        }

        // Numbers
        if b.is_ascii_digit() {
            let start = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                // Avoid eating `..` range operator
                if bytes[i] == b'.' && i + 1 < len && bytes[i + 1] == b'.' {
                    break;
                }
                i += 1;
            }
            out.push((start..i, TokenKind::Number));
            continue;
        }

        // Identifiers / keywords / functions / types / macros
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &line[start..i];
            let next_non_ws = line[i..].trim_start().as_bytes().first().copied();

            let kind = if next_non_ws == Some(b'!') {
                i = line[i..].find('!').map(|p| i + p + 1).unwrap_or(i);
                TokenKind::Macro
            } else if RUNE_CONTROL.contains(&word) {
                TokenKind::Control
            } else if RUNE_KEYWORDS.contains(&word) {
                TokenKind::Keyword
            } else if RUNE_BOOLEANS.contains(&word) {
                TokenKind::Boolean
            } else if RUNE_BUILTINS.contains(&word) {
                if next_non_ws == Some(b'(') {
                    TokenKind::Macro
                } else {
                    TokenKind::Type
                }
            } else if next_non_ws == Some(b'(') {
                TokenKind::Function
            } else if word
                .chars()
                .next()
                .map(|c| c.is_ascii_uppercase())
                .unwrap_or(false)
            {
                TokenKind::Type
            } else {
                TokenKind::Plain
            };
            out.push((start..i, kind));
            continue;
        }

        // Operators
        if matches!(
            b,
            b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'!' | b'<' | b'>' | b'&' | b'|' | b'^'
                | b'?' | b'~'
        ) {
            let start = i;
            i += 1;
            while i < len
                && matches!(
                    bytes[i],
                    b'=' | b'>' | b'&' | b'|' | b'<' | b'-'
                )
            {
                i += 1;
            }
            out.push((start..i, TokenKind::Operator));
            continue;
        }

        // Punctuation or multi-byte UTF-8 char
        let ch_len = line[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        out.push((i..i + ch_len, TokenKind::Punctuation));
        i += ch_len;
    }

    out
}
