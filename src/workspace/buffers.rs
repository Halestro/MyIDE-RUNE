use std::fs;
use std::path::{Path, PathBuf};

use iced::widget::text_editor;

pub type BufferId = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Function,
    Struct,
    Enum,
    Const,
    Impl,
}

impl SymbolKind {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Function => "fn",
            Self::Struct => "S",
            Self::Enum => "E",
            Self::Const => "C",
            Self::Impl => "I",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SymbolItem {
    pub name: String,
    pub kind: SymbolKind,
    pub line: usize, // 1-indexed
}

pub struct DocumentBuffer {
    pub id: BufferId,
    pub path: Option<PathBuf>,
    pub title: String,
    pub content: text_editor::Content,
    pub dirty: bool,
    pub language: String,
    pub symbols: Vec<SymbolItem>,
}

impl DocumentBuffer {
    pub fn from_file(id: BufferId, path: PathBuf) -> std::io::Result<Self> {
        let text = fs::read_to_string(&path)?;
        let title = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("untitled")
            .to_string();
        let language = detect_language(&path).to_string();
        let symbols = extract_symbols(&text);
        Ok(Self {
            id,
            path: Some(path),
            title,
            content: text_editor::Content::with_text(&text),
            dirty: false,
            language,
            symbols,
        })
    }

    pub fn new_untitled(id: BufferId, index: usize, template: &str) -> Self {
        Self {
            id,
            path: None,
            title: format!("untitled_{index}.rn"),
            content: text_editor::Content::with_text(template),
            dirty: true,
            language: "rn".to_string(),
            symbols: extract_symbols(template),
        }
    }

    pub fn is_rune(&self) -> bool {
        self.language == "rn" || self.language == "rune"
    }

    pub fn language_display(&self) -> &'static str {
        match self.language.as_str() {
            "rn" | "rune" => "Rune",
            "rs" => "Rust",
            "toml" => "TOML",
            "json" => "JSON",
            "md" => "Markdown",
            "py" => "Python",
            "js" => "JavaScript",
            "ts" => "TypeScript",
            "sh" => "Shell",
            "yml" | "yaml" => "YAML",
            "html" => "HTML",
            "css" => "CSS",
            _ => "Plain Text",
        }
    }

    pub fn text(&self) -> String {
        self.content.text()
    }

    pub fn refresh_symbols(&mut self) {
        self.symbols = extract_symbols(&self.content.text());
    }

    pub fn cursor_position(&self) -> (usize, usize) {
        let pos = self.content.cursor().position;
        (pos.line + 1, pos.column + 1)
    }

    pub fn save(&mut self) -> std::io::Result<PathBuf> {
        let path = self.path.clone().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "Buffer has no file path")
        })?;
        fs::write(&path, self.content.text())?;
        self.dirty = false;
        self.refresh_symbols();
        Ok(path)
    }

    pub fn save_as(&mut self, path: PathBuf) -> std::io::Result<()> {
        fs::write(&path, self.content.text())?;
        self.title = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("untitled")
            .to_string();
        self.language = detect_language(&path).to_string();
        self.path = Some(path);
        self.dirty = false;
        self.refresh_symbols();
        Ok(())
    }

    pub fn move_cursor_to_line(&mut self, line_1based: usize) {
        let line_count = self.content.line_count().max(1);
        let target_line = line_1based.saturating_sub(1).min(line_count - 1);
        self.content.move_to(text_editor::Cursor {
            position: text_editor::Position {
                line: target_line,
                column: 0,
            },
            selection: None,
        });
    }

    pub fn move_cursor_to_line_col(&mut self, line_1based: usize, col_1based: usize) {
        let line_count = self.content.line_count().max(1);
        let target_line = line_1based.saturating_sub(1).min(line_count - 1);
        let max_col = self
            .content
            .line(target_line)
            .map(|l| l.text.len())
            .unwrap_or(0);
        let target_col = col_1based.saturating_sub(1).min(max_col);
        self.content.move_to(text_editor::Cursor {
            position: text_editor::Position {
                line: target_line,
                column: target_col,
            },
            selection: None,
        });
    }

    pub fn replace_all(&mut self, find: &str, replace: &str) -> usize {
        if find.is_empty() {
            return 0;
        }
        let text = self.content.text();
        let count = text.matches(find).count();
        if count > 0 {
            let updated = text.replace(find, replace);
            let cursor = self.content.cursor();
            self.content = text_editor::Content::with_text(&updated);
            let line_count = self.content.line_count().max(1);
            let safe_line = cursor.position.line.min(line_count - 1);
            self.content.move_to(text_editor::Cursor {
                position: text_editor::Position {
                    line: safe_line,
                    column: 0,
                },
                selection: None,
            });
            self.dirty = true;
            self.refresh_symbols();
        }
        count
    }

    pub fn select_next_match(&mut self, needle: &str, forward: bool) -> (usize, usize) {
        if needle.is_empty() {
            return (0, 0);
        }
        let needle_lower = needle.to_lowercase();
        let mut matches: Vec<(usize, usize, usize)> = Vec::new();
        for (line_idx, line) in self.content.lines().enumerate() {
            let line_lower = line.text.to_lowercase();
            let mut offset = 0;
            while let Some(pos) = line_lower[offset..].find(&needle_lower) {
                let start = offset + pos;
                let end = start + needle.len().min(line.text.len().saturating_sub(start));
                matches.push((line_idx, start, end));
                offset = start + needle_lower.len().max(1);
            }
        }
        if matches.is_empty() {
            return (0, 0);
        }

        let cur = self.content.cursor();
        // When a match is selected the cursor sits at its end; use that (for
        // forward search) or the selection anchor (for backward search) as the
        // starting point so repeated Find Next/Previous always advances and
        // wraps cleanly instead of sticking on the current match.
        let anchor = cur.selection.unwrap_or(cur.position);
        let idx = if forward {
            matches
                .iter()
                .position(|&(l, c, _)| (l, c) >= (cur.position.line, cur.position.column))
                .unwrap_or(0)
        } else {
            matches
                .iter()
                .rposition(|&(l, c, _)| (l, c) < (anchor.line, anchor.column))
                .unwrap_or(matches.len() - 1)
        };

        let (line, start, end) = matches[idx];
        self.content.move_to(text_editor::Cursor {
            position: text_editor::Position { line, column: end },
            selection: Some(text_editor::Position {
                line,
                column: start,
            }),
        });
        (idx + 1, matches.len())
    }
}

pub fn detect_language(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "rn" | "rune" => "rn",
        "rs" => "rs",
        "toml" => "toml",
        "json" => "json",
        "md" | "markdown" => "md",
        "py" => "py",
        "js" | "mjs" | "cjs" => "js",
        "ts" | "tsx" => "ts",
        "sh" | "bash" | "zsh" => "sh",
        "yml" | "yaml" => "yaml",
        "html" | "htm" => "html",
        "css" => "css",
        _ => "txt",
    }
}

pub fn extract_symbols(source: &str) -> Vec<SymbolItem> {
    let mut symbols = Vec::new();
    for (idx, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with("//") || line.starts_with("/*") {
            continue;
        }
        let stripped = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub(super) "))
            .or_else(|| line.strip_prefix("pub "))
            .or_else(|| line.strip_prefix("async "))
            .unwrap_or(line);

        let stripped = stripped.strip_prefix("async ").unwrap_or(stripped);

        if let Some(rest) = stripped.strip_prefix("fn ") {
            if let Some(name) = parse_ident(rest) {
                symbols.push(SymbolItem {
                    name,
                    kind: SymbolKind::Function,
                    line: idx + 1,
                });
            }
        } else if let Some(rest) = stripped.strip_prefix("struct ") {
            if let Some(name) = parse_ident(rest) {
                symbols.push(SymbolItem {
                    name,
                    kind: SymbolKind::Struct,
                    line: idx + 1,
                });
            }
        } else if let Some(rest) = stripped.strip_prefix("enum ") {
            if let Some(name) = parse_ident(rest) {
                symbols.push(SymbolItem {
                    name,
                    kind: SymbolKind::Enum,
                    line: idx + 1,
                });
            }
        } else if let Some(rest) = stripped.strip_prefix("const ") {
            if let Some(name) = parse_ident(rest) {
                symbols.push(SymbolItem {
                    name,
                    kind: SymbolKind::Const,
                    line: idx + 1,
                });
            }
        } else if let Some(rest) = stripped.strip_prefix("impl ") {
            if let Some(name) = parse_ident(rest) {
                symbols.push(SymbolItem {
                    name,
                    kind: SymbolKind::Impl,
                    line: idx + 1,
                });
            }
        }
    }
    symbols
}

fn parse_ident(s: &str) -> Option<String> {
    let mut chars = s.chars();
    let first = chars.next()?;
    if !first.is_alphabetic() && first != '_' {
        return None;
    }
    let mut ident = String::new();
    ident.push(first);
    for ch in chars {
        if ch.is_alphanumeric() || ch == '_' {
            ident.push(ch);
        } else {
            break;
        }
    }
    Some(ident)
}

#[derive(Default)]
pub struct BufferStore {
    buffers: Vec<DocumentBuffer>,
    active_id: Option<BufferId>,
    next_id: BufferId,
    untitled_count: usize,
}

impl BufferStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn buffers(&self) -> &[DocumentBuffer] {
        &self.buffers
    }

    pub fn active_id(&self) -> Option<BufferId> {
        self.active_id
    }

    pub fn active(&self) -> Option<&DocumentBuffer> {
        let id = self.active_id?;
        self.buffers.iter().find(|b| b.id == id)
    }

    pub fn active_mut(&mut self) -> Option<&mut DocumentBuffer> {
        let id = self.active_id?;
        self.buffers.iter_mut().find(|b| b.id == id)
    }

    pub fn find_by_id(&self, id: BufferId) -> Option<&DocumentBuffer> {
        self.buffers.iter().find(|b| b.id == id)
    }

    pub fn find_by_id_mut(&mut self, id: BufferId) -> Option<&mut DocumentBuffer> {
        self.buffers.iter_mut().find(|b| b.id == id)
    }

    pub fn find_by_path(&self, path: &Path) -> Option<BufferId> {
        let canonical = fs::canonicalize(path).ok();
        self.buffers.iter().find_map(|b| {
            let bp = b.path.as_ref()?;
            if bp == path {
                return Some(b.id);
            }
            if let (Some(c1), Ok(c2)) = (&canonical, fs::canonicalize(bp)) {
                if c1 == &c2 {
                    return Some(b.id);
                }
            }
            None
        })
    }

    pub fn open_file(&mut self, path: PathBuf) -> std::io::Result<BufferId> {
        if let Some(existing) = self.find_by_path(&path) {
            self.active_id = Some(existing);
            return Ok(existing);
        }
        let id = self.next_id;
        self.next_id += 1;
        let buffer = DocumentBuffer::from_file(id, path)?;
        self.buffers.push(buffer);
        self.active_id = Some(id);
        Ok(id)
    }

    pub fn new_untitled(&mut self) -> BufferId {
        let id = self.next_id;
        self.next_id += 1;
        self.untitled_count += 1;
        let template = "pub fn main() {\n    println(\"Hello from new Rune script!\");\n}\n";
        let buf = DocumentBuffer::new_untitled(id, self.untitled_count, template);
        self.buffers.push(buf);
        self.active_id = Some(id);
        id
    }

    pub fn activate(&mut self, id: BufferId) {
        if self.buffers.iter().any(|b| b.id == id) {
            self.active_id = Some(id);
        }
    }

    pub fn close(&mut self, id: BufferId) {
        let Some(pos) = self.buffers.iter().position(|b| b.id == id) else {
            return;
        };
        self.buffers.remove(pos);
        if self.active_id == Some(id) {
            self.active_id = if self.buffers.is_empty() {
                None
            } else {
                let next_idx = pos.min(self.buffers.len() - 1);
                Some(self.buffers[next_idx].id)
            };
        }
    }

    pub fn has_dirty(&self) -> bool {
        self.buffers.iter().any(|b| b.dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "rune-studio-buf-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detect_language_maps_extensions() {
        assert_eq!(detect_language(Path::new("hello.rn")), "rn");
        assert_eq!(detect_language(Path::new("HELLO.RUNE")), "rn");
        assert_eq!(detect_language(Path::new("main.rs")), "rs");
        assert_eq!(detect_language(Path::new("config.yaml")), "yaml");
        assert_eq!(detect_language(Path::new("Makefile")), "txt");
    }

    #[test]
    fn extract_symbols_finds_rune_items() {
        let source = "\
const LIMIT = 3;
struct Point {
    x,
}
enum Mode {
    Fast,
}
impl Point {
    fn magnitude(self) {
        self.x
    }
}
// fn commented_out() {}
fn greet(name) {
    `Hello ${name}`
}
pub async fn fetch() {
}
";
        let symbols: Vec<(String, SymbolKind, usize)> = extract_symbols(source)
            .into_iter()
            .map(|s| (s.name, s.kind, s.line))
            .collect();
        assert_eq!(
            symbols,
            vec![
                ("LIMIT".to_string(), SymbolKind::Const, 1),
                ("Point".to_string(), SymbolKind::Struct, 2),
                ("Mode".to_string(), SymbolKind::Enum, 5),
                ("Point".to_string(), SymbolKind::Impl, 8),
                ("magnitude".to_string(), SymbolKind::Function, 9),
                ("greet".to_string(), SymbolKind::Function, 14),
                ("fetch".to_string(), SymbolKind::Function, 17),
            ]
        );
        assert_eq!(SymbolKind::Function.badge(), "fn");
    }

    #[test]
    fn buffer_edit_replace_cursor_and_save() {
        let dir = temp_dir("edit");
        let path = dir.join("script.rn");
        fs::write(
            &path,
            "pub fn main() {\n    println(\"foo foo\");\n}\n",
        )
        .unwrap();

        let mut buf = DocumentBuffer::from_file(0, path.clone()).unwrap();
        assert!(!buf.dirty);
        assert_eq!(buf.title, "script.rn");
        assert!(buf.is_rune());
        assert_eq!(buf.language_display(), "Rune");
        assert_eq!(buf.cursor_position(), (1, 1));
        assert_eq!(buf.symbols.len(), 1);
        assert_eq!(buf.symbols[0].name, "main");

        assert_eq!(buf.replace_all("", "x"), 0);
        assert!(!buf.dirty);
        assert_eq!(buf.replace_all("foo", "bar"), 2);
        assert!(buf.dirty);
        assert!(buf.text().contains("\"bar bar\""));
        assert_eq!(buf.replace_all("foo", "bar"), 0);

        buf.move_cursor_to_line_col(2, 5);
        assert_eq!(buf.cursor_position(), (2, 5));
        buf.move_cursor_to_line_col(999, 999);
        let (line, col) = buf.cursor_position();
        assert_eq!(line, buf.content.line_count().max(1));
        assert!(col >= 1);

        let saved = buf.save().unwrap();
        assert_eq!(saved, path);
        assert!(!buf.dirty);
        assert!(fs::read_to_string(&path).unwrap().contains("\"bar bar\""));

        let renamed = dir.join("renamed.rs");
        buf.save_as(renamed.clone()).unwrap();
        assert_eq!(buf.title, "renamed.rs");
        assert_eq!(buf.language, "rs");
        assert_eq!(buf.path.as_deref(), Some(renamed.as_path()));
        assert!(!buf.dirty);
        assert!(fs::read_to_string(&renamed).unwrap().contains("\"bar bar\""));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn untitled_buffer_requires_path_before_save() {
        let dir = temp_dir("untitled");
        let mut buf = DocumentBuffer::new_untitled(7, 1, "pub fn main() {}\n");
        assert!(buf.dirty);
        assert!(buf.is_rune());
        assert_eq!(buf.title, "untitled_1.rn");
        assert!(buf.save().is_err());

        let target = dir.join("saved.rn");
        buf.save_as(target.clone()).unwrap();
        assert!(!buf.dirty);
        assert!(target.is_file());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn select_next_match_wraps_forward_and_backward() {
        let dir = temp_dir("match");
        let path = dir.join("matches.rn");
        fs::write(&path, "one two one\none\nONE\n").unwrap();
        let mut buf = DocumentBuffer::from_file(0, path).unwrap();
        assert_eq!(buf.select_next_match("", true), (0, 0));

        buf.move_cursor_to_line_col(1, 1);
        // Finds the match at/after the cursor first, then advances through the
        // other matches (including the case-insensitive one on the last line).
        assert_eq!(buf.select_next_match("one", true), (1, 4));
        assert_eq!(buf.cursor_position(), (1, 4));
        assert_eq!(buf.select_next_match("one", true), (2, 4));
        assert_eq!(buf.cursor_position(), (1, 12));
        assert_eq!(buf.select_next_match("one", true), (3, 4));
        assert_eq!(buf.cursor_position(), (2, 4));
        assert_eq!(buf.select_next_match("one", true), (4, 4));
        assert_eq!(buf.cursor_position(), (3, 4));
        // Wraps around to the first match.
        assert_eq!(buf.select_next_match("one", true), (1, 4));
        assert_eq!(buf.cursor_position(), (1, 4));
        // Backward search wraps from the first match to the last one, then
        // steps back through every match without sticking on the same match.
        assert_eq!(buf.select_next_match("one", false), (4, 4));
        assert_eq!(buf.cursor_position(), (3, 4));
        assert_eq!(buf.select_next_match("one", false), (3, 4));
        assert_eq!(buf.select_next_match("one", false), (2, 4));
        assert_eq!(buf.select_next_match("one", false), (1, 4));
        assert_eq!(buf.select_next_match("one", false), (4, 4));
        assert_eq!(buf.select_next_match("missing", true), (0, 0));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn buffer_store_manages_tabs_and_dirty_state() {
        let dir = temp_dir("store");
        let a_path = dir.join("a.rn");
        let b_path = dir.join("b.txt");
        fs::write(&a_path, "pub fn main() {}\n").unwrap();
        fs::write(&b_path, "notes\n").unwrap();

        let mut store = BufferStore::new();
        assert!(store.active().is_none());
        let a = store.open_file(a_path.clone()).unwrap();
        let b = store.open_file(b_path.clone()).unwrap();
        assert_eq!(store.buffers().len(), 2);
        assert_eq!(store.active_id(), Some(b));

        let alt = dir.join(".").join("a.rn");
        assert_eq!(store.open_file(alt).unwrap(), a);
        assert_eq!(store.active_id(), Some(a));
        assert_eq!(store.find_by_path(&a_path), Some(a));
        assert_eq!(store.active().unwrap().title, "a.rn");

        let untitled = store.new_untitled();
        assert_ne!(untitled, a);
        assert_eq!(store.active_id(), Some(untitled));
        assert_eq!(store.active().unwrap().title, "untitled_1.rn");
        assert!(store.find_by_id(untitled).unwrap().dirty);
        assert!(store.has_dirty());
        assert!(
            store
                .find_by_id_mut(untitled)
                .unwrap()
                .save()
                .is_err()
        );

        let second_untitled = store.new_untitled();
        assert_eq!(
            store.find_by_id(second_untitled).unwrap().title,
            "untitled_2.rn"
        );
        store.close(second_untitled);
        assert_eq!(store.active_id(), Some(untitled));

        store.close(untitled);
        assert_eq!(store.active_id(), Some(b));
        store.close(b);
        assert_eq!(store.active_id(), Some(a));
        store.close(a);
        assert!(store.active_id().is_none());
        assert!(store.buffers().is_empty());
        assert!(!store.has_dirty());

        // Activating a stale id is a no-op.
        store.activate(999);
        assert!(store.active_id().is_none());
        let _ = fs::remove_dir_all(dir);
    }
}
