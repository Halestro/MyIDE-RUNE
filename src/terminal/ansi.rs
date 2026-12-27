use std::collections::VecDeque;

use iced::Color;
use vte::{Params, Parser, Perform};

const MAX_SCROLLBACK: usize = 500;

#[derive(Debug, Clone)]
pub struct StyledSpan {
    pub text: String,
    pub color: Option<Color>,
    pub bold: bool,
}

#[derive(Debug, Clone)]
struct Cell {
    ch: char,
    color: Option<Color>,
    bold: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            color: None,
            bold: false,
        }
    }
}

pub struct TerminalBuffer {
    parser: Parser,
    screen: ScreenState,
}

struct ScreenState {
    scrollback: VecDeque<Vec<Cell>>,
    lines: Vec<Vec<Cell>>,
    cursor_row: usize,
    cursor_col: usize,
    cols: usize,
    rows: usize,
    current_color: Option<Color>,
    current_bold: bool,
}

impl Default for TerminalBuffer {
    fn default() -> Self {
        Self::new(100, 24)
    }
}

impl TerminalBuffer {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            parser: Parser::new(),
            screen: ScreenState {
                scrollback: VecDeque::new(),
                lines: vec![Vec::new()],
                cursor_row: 0,
                cursor_col: 0,
                cols,
                rows,
                current_color: None,
                current_bold: false,
            },
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.screen, bytes);
    }

    pub fn clear(&mut self) {
        self.screen.scrollback.clear();
        self.screen.lines.clear();
        self.screen.lines.push(Vec::new());
        self.screen.cursor_row = 0;
        self.screen.cursor_col = 0;
        self.screen.current_color = None;
        self.screen.current_bold = false;
    }

    pub fn append_system_line(&mut self, text: &str, color: Color) {
        let prev_color = self.screen.current_color;
        self.screen.current_color = Some(color);
        let msg = format!("{text}\r\n");
        self.feed(msg.as_bytes());
        self.screen.current_color = prev_color;
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.screen.cols = cols.max(20);
        self.screen.rows = rows.max(4);
    }

    pub fn lines_styled(&self) -> Vec<Vec<StyledSpan>> {
        let mut out = Vec::with_capacity(self.screen.scrollback.len() + self.screen.lines.len());
        for line in self.screen.scrollback.iter().chain(self.screen.lines.iter()) {
            out.push(collapse_cells(line));
        }
        // Trim trailing completely empty lines except keep at least one.
        while out.len() > 1 && out.last().map(|l| l.is_empty()).unwrap_or(false) {
            out.pop();
        }
        out
    }
}

fn collapse_cells(cells: &[Cell]) -> Vec<StyledSpan> {
    if cells.is_empty() {
        return Vec::new();
    }
    let mut spans: Vec<StyledSpan> = Vec::new();
    for cell in cells {
        if let Some(last) = spans.last_mut() {
            if last.color == cell.color && last.bold == cell.bold {
                last.text.push(cell.ch);
                continue;
            }
        }
        let mut s = String::new();
        s.push(cell.ch);
        spans.push(StyledSpan {
            text: s,
            color: cell.color,
            bold: cell.bold,
        });
    }
    spans
}

impl ScreenState {
    fn ensure_row(&mut self, row: usize) {
        while self.lines.len() <= row {
            self.lines.push(Vec::new());
        }
        while self.lines.len() > self.rows + 60 {
            let removed = self.lines.remove(0);
            self.scrollback.push_back(removed);
            if self.scrollback.len() > MAX_SCROLLBACK {
                self.scrollback.pop_front();
            }
            self.cursor_row = self.cursor_row.saturating_sub(1);
        }
    }

    fn newline(&mut self) {
        self.cursor_row += 1;
        if self.cursor_row >= self.rows {
            if !self.lines.is_empty() {
                let removed = self.lines.remove(0);
                self.scrollback.push_back(removed);
                if self.scrollback.len() > MAX_SCROLLBACK {
                    self.scrollback.pop_front();
                }
            }
            self.cursor_row = self.rows.saturating_sub(1);
        }
        self.ensure_row(self.cursor_row);
    }

    fn put_char(&mut self, ch: char) {
        let row = self.cursor_row;
        self.ensure_row(row);
        let row = self.cursor_row;
        let col = self.cursor_col;
        let line = &mut self.lines[row];
        if line.len() <= col {
            line.resize(col + 1, Cell::default());
        }
        line[col] = Cell {
            ch,
            color: self.current_color,
            bold: self.current_bold,
        };
        self.cursor_col += 1;
        if self.cursor_col >= self.cols {
            self.cursor_col = 0;
            self.newline();
        }
    }

    fn apply_sgr(&mut self, params: &Params) {
        let mut iter = params.iter();
        let first = iter.next();
        if first.is_none() {
            self.current_color = None;
            self.current_bold = false;
            return;
        }
        let all_params: Vec<&[u16]> = std::iter::once(first.unwrap()).chain(iter).collect();
        let mut i = 0;
        while i < all_params.len() {
            let code = all_params[i].first().copied().unwrap_or(0);
            match code {
                0 => {
                    self.current_color = None;
                    self.current_bold = false;
                }
                1 => self.current_bold = true,
                22 => self.current_bold = false,
                39 => self.current_color = None,
                30..=37 => self.current_color = Some(ansi_color(code - 30, self.current_bold)),
                90..=97 => self.current_color = Some(ansi_color(code - 90 + 8, false)),
                38 => {
                    // Extended foreground color: 38;5;n or 38;2;r;g;b
                    if i + 2 < all_params.len() && all_params[i + 1].first() == Some(&5) {
                        let n = all_params[i + 2].first().copied().unwrap_or(7);
                        self.current_color = Some(xterm_256(n));
                        i += 2;
                    } else if i + 4 < all_params.len() && all_params[i + 1].first() == Some(&2) {
                        let r = all_params[i + 2].first().copied().unwrap_or(200) as u8;
                        let g = all_params[i + 3].first().copied().unwrap_or(200) as u8;
                        let b = all_params[i + 4].first().copied().unwrap_or(200) as u8;
                        self.current_color = Some(Color::from_rgb8(r, g, b));
                        i += 4;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
}

impl Perform for ScreenState {
    fn print(&mut self, c: char) {
        self.put_char(c);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            b'\r' => self.cursor_col = 0,
            b'\n' | 0x0b | 0x0c => self.newline(),
            0x08 => self.cursor_col = self.cursor_col.saturating_sub(1),
            b'\t' => {
                let next = ((self.cursor_col / 8) + 1) * 8;
                self.cursor_col = next.min(self.cols.saturating_sub(1));
            }
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, _intermediates: &[u8], _ignore: bool, action: char) {
        let first = params
            .iter()
            .next()
            .and_then(|p| p.first().copied())
            .unwrap_or(0);
        match action {
            'm' => self.apply_sgr(params),
            'K' => {
                self.ensure_row(self.cursor_row);
                let row = self.cursor_row;
                let col = self.cursor_col;
                match first {
                    0 => {
                        if col < self.lines[row].len() {
                            self.lines[row].truncate(col);
                        }
                    }
                    1 => {
                        for c in 0..col.min(self.lines[row].len()) {
                            self.lines[row][c] = Cell::default();
                        }
                    }
                    2 => self.lines[row].clear(),
                    _ => {}
                }
            }
            'J' => match first {
                2 | 3 => {
                    self.lines.clear();
                    self.lines.push(Vec::new());
                    self.cursor_row = 0;
                    self.cursor_col = 0;
                }
                0 => {
                    self.ensure_row(self.cursor_row);
                    let row = self.cursor_row;
                    self.lines[row].truncate(self.cursor_col);
                    self.lines.truncate(row + 1);
                }
                _ => {}
            },
            'H' | 'f' => {
                let mut it = params.iter();
                let r = it
                    .next()
                    .and_then(|p| p.first().copied())
                    .unwrap_or(1)
                    .max(1) as usize;
                let c = it
                    .next()
                    .and_then(|p| p.first().copied())
                    .unwrap_or(1)
                    .max(1) as usize;
                self.cursor_row = (r - 1).min(self.rows.saturating_sub(1));
                self.cursor_col = (c - 1).min(self.cols.saturating_sub(1));
                self.ensure_row(self.cursor_row);
            }
            'G' => {
                let c = first.max(1) as usize;
                self.cursor_col = (c - 1).min(self.cols.saturating_sub(1));
            }
            'A' => {
                let n = first.max(1) as usize;
                self.cursor_row = self.cursor_row.saturating_sub(n);
            }
            'B' => {
                let n = first.max(1) as usize;
                self.cursor_row = (self.cursor_row + n).min(self.rows.saturating_sub(1));
            }
            'C' => {
                let n = first.max(1) as usize;
                self.cursor_col = (self.cursor_col + n).min(self.cols.saturating_sub(1));
            }
            'D' => {
                let n = first.max(1) as usize;
                self.cursor_col = self.cursor_col.saturating_sub(n);
            }
            _ => {}
        }
    }
}

fn ansi_color(idx: u16, bold: bool) -> Color {
    let bright = if bold && idx < 8 { idx + 8 } else { idx };
    match bright {
        0 => Color::from_rgb8(48, 52, 64),
        1 => Color::from_rgb8(224, 108, 117),
        2 => Color::from_rgb8(152, 195, 121),
        3 => Color::from_rgb8(229, 192, 123),
        4 => Color::from_rgb8(97, 175, 239),
        5 => Color::from_rgb8(198, 120, 221),
        6 => Color::from_rgb8(86, 182, 194),
        7 => Color::from_rgb8(205, 211, 222),
        8 => Color::from_rgb8(99, 109, 131),
        9 => Color::from_rgb8(240, 128, 136),
        10 => Color::from_rgb8(178, 222, 148),
        11 => Color::from_rgb8(245, 212, 148),
        12 => Color::from_rgb8(126, 196, 250),
        13 => Color::from_rgb8(216, 148, 238),
        14 => Color::from_rgb8(116, 206, 218),
        _ => Color::from_rgb8(240, 244, 250),
    }
}

fn xterm_256(n: u16) -> Color {
    if n < 16 {
        return ansi_color(n, false);
    }
    if (16..=231).contains(&n) {
        let idx = n - 16;
        let r = (idx / 36) as u8;
        let g = ((idx % 36) / 6) as u8;
        let b = (idx % 6) as u8;
        let scale = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
        return Color::from_rgb8(scale(r), scale(g), scale(b));
    }
    let gray = ((n.saturating_sub(232)) * 10 + 8).min(255) as u8;
    Color::from_rgb8(gray, gray, gray)
}

#[cfg(test)]
mod ansi_tests {
    use super::*;

    #[test]
    fn buffer_parses_colors_and_control_sequences() {
        let mut buf = TerminalBuffer::new(40, 6);
        buf.append_system_line("banner", Color::from_rgb8(100, 150, 250));
        buf.feed(
            b"\x1b[?2004h\x1b]0;shell title\x07\x1b[31mred\x1b[0m plain\r\n\x1b[01;32mgreen\x1b[00m$ ",
        );

        let lines = buf.lines_styled();
        let texts: Vec<String> = lines
            .iter()
            .map(|line| line.iter().map(|span| span.text.as_str()).collect())
            .collect();
        assert_eq!(texts[0], "banner");
        assert_eq!(texts[1], "red plain");
        assert_eq!(texts[2], "green$ ");

        let red = lines[1]
            .iter()
            .find(|span| span.text.contains("red"))
            .expect("red span");
        assert_eq!(red.color, Some(ansi_color(1, false)));
        let plain = lines[1]
            .iter()
            .find(|span| span.text.contains("plain"))
            .expect("plain span");
        assert_eq!(plain.color, None);
        assert!(lines[2].iter().any(|span| span.bold));
    }
}
