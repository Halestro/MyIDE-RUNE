use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct FileNode {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub depth: usize,
    pub expanded: bool,
}

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub path: PathBuf,
    pub relative: String,
    pub line: usize,
    pub preview: String,
}

#[derive(Debug, Clone)]
pub struct WorkspaceTree {
    pub root: PathBuf,
    pub expanded: HashSet<PathBuf>,
    pub entries: Vec<FileNode>,
}

const IGNORED_DIRS: &[&str] = &["target", ".git", "node_modules", ".idea", ".vscode", "__pycache__"];

impl WorkspaceTree {
    pub fn open(root: PathBuf) -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(root.clone());
        // Expand `examples` and `src` by default for quick discovery.
        let examples = root.join("examples");
        if examples.is_dir() {
            expanded.insert(examples);
        }
        let src = root.join("src");
        if src.is_dir() {
            expanded.insert(src);
        }

        let mut tree = Self {
            root,
            expanded,
            entries: Vec::new(),
        };
        tree.refresh();
        tree
    }

    pub fn root_name(&self) -> String {
        self.root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("workspace")
            .to_string()
    }

    pub fn relative_display(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| path.to_string_lossy().to_string())
    }

    pub fn toggle_dir(&mut self, path: &Path) {
        if self.expanded.contains(path) {
            self.expanded.remove(path);
        } else {
            self.expanded.insert(path.to_path_buf());
        }
        self.refresh();
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        let root = self.root.clone();
        self.collect_dir(&root, 0);
    }

    /// Expand all ancestor directories of `path` so it becomes visible in the tree.
    pub fn reveal(&mut self, path: &Path) {
        let root = self.root.clone();
        let mut current = path.parent();
        while let Some(dir) = current {
            if dir.starts_with(&root) {
                self.expanded.insert(dir.to_path_buf());
            }
            if dir == root.as_path() {
                break;
            }
            current = dir.parent();
        }
        self.refresh();
    }

    /// Collapse every directory except the workspace root.
    pub fn collapse_all(&mut self) {
        self.expanded.clear();
        self.expanded.insert(self.root.clone());
        self.refresh();
    }

    fn collect_dir(&mut self, dir: &Path, depth: usize) {
        let Ok(read_dir) = fs::read_dir(dir) else {
            return;
        };

        let mut items: Vec<(bool, String, PathBuf)> = read_dir
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let path = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                let is_dir = path.is_dir();
                if is_dir && IGNORED_DIRS.contains(&name.as_str()) {
                    return None;
                }
                if name.starts_with('.') && name != ".gitignore" && is_dir {
                    return None;
                }
                Some((is_dir, name, path))
            })
            .collect();

        // Directories first, then alphabetical case-insensitive.
        items.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
        });

        for (is_dir, name, path) in items {
            let expanded = is_dir && self.expanded.contains(&path);
            self.entries.push(FileNode {
                path: path.clone(),
                name,
                is_dir,
                depth,
                expanded,
            });
            if expanded {
                self.collect_dir(&path, depth + 1);
            }
        }
    }

    pub fn all_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for entry in WalkDir::new(&self.root)
            .max_depth(6)
            .into_iter()
            .filter_entry(|e| {
                if e.depth() == 0 || !e.file_type().is_dir() {
                    return true;
                }
                let name = e.file_name().to_string_lossy();
                // Match the Explorer: skip build/vendor directories and dot-directories,
                // while still indexing dot-files such as `.gitignore`.
                !IGNORED_DIRS.contains(&name.as_ref()) && !name.starts_with('.')
            })
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                files.push(entry.into_path());
            }
        }
        files.sort();
        files
    }

    pub fn search_text(&self, query: &str, max_results: usize) -> Vec<SearchHit> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let needle = trimmed.to_lowercase();
        let mut hits = Vec::new();

        for path in self.all_files() {
            if hits.len() >= max_results {
                break;
            }
            if is_likely_binary(&path) {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let relative = self.relative_display(&path);
            for (idx, line) in content.lines().enumerate() {
                if line.to_lowercase().contains(&needle) {
                    let preview = line.trim();
                    let truncated = if preview.chars().count() > 120 {
                        format!("{}…", preview.chars().take(120).collect::<String>())
                    } else {
                        preview.to_string()
                    };
                    hits.push(SearchHit {
                        path: path.clone(),
                        relative: relative.clone(),
                        line: idx + 1,
                        preview: truncated,
                    });
                    if hits.len() >= max_results {
                        break;
                    }
                }
            }
        }

        hits
    }
}

fn is_likely_binary(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "ico" | "webp" | "pdf" | "zip" | "tar" | "gz" | "exe"
            | "so" | "dylib" | "a" | "o" | "wasm" | "ttf" | "otf" | "woff" | "woff2"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_workspace(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "rune-studio-tree-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("examples")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        fs::write(root.join("src/util.rs"), "pub fn helper() {}\n").unwrap();
        fs::write(
            root.join("examples/hello.rn"),
            "pub fn main() {\n    println(\"Needle\");\n}\n",
        )
        .unwrap();
        fs::write(root.join("target/generated.rs"), "Needle in target\n").unwrap();
        fs::write(root.join(".hidden/secret.txt"), "Needle hidden\n").unwrap();
        fs::write(root.join(".gitignore"), "target/\n").unwrap();
        fs::write(
            root.join("README.md"),
            "readme needle\nsecond Needle line\n",
        )
        .unwrap();
        fs::write(root.join("image.png"), "needle inside binary\0\x01").unwrap();
        root
    }

    fn names(tree: &WorkspaceTree) -> Vec<String> {
        tree.entries.iter().map(|e| e.name.clone()).collect()
    }

    #[test]
    fn open_expands_default_dirs_and_skips_ignored() {
        let root = temp_workspace("open");
        let tree = WorkspaceTree::open(root.clone());
        assert_eq!(
            names(&tree),
            vec![
                "examples",
                "hello.rn",
                "src",
                "main.rs",
                "util.rs",
                ".gitignore",
                "image.png",
                "README.md",
            ]
        );
        let hello = tree
            .entries
            .iter()
            .find(|e| e.name == "hello.rn")
            .unwrap();
        assert_eq!(hello.depth, 1);
        assert!(!hello.is_dir);
        assert_eq!(tree.root_name(), root.file_name().unwrap().to_string_lossy());
        assert_eq!(
            tree.relative_display(&root.join("src/main.rs")),
            "src/main.rs"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn toggle_collapse_and_reveal_dirs() {
        let root = temp_workspace("toggle");
        let mut tree = WorkspaceTree::open(root.clone());

        tree.toggle_dir(&root.join("src"));
        assert!(!names(&tree).contains(&"main.rs".to_string()));
        assert!(names(&tree).contains(&"examples".to_string()));

        tree.collapse_all();
        assert_eq!(
            names(&tree),
            vec![
                "examples",
                "src",
                ".gitignore",
                "image.png",
                "README.md",
            ]
        );

        tree.reveal(&root.join("src/main.rs"));
        assert!(names(&tree).contains(&"main.rs".to_string()));
        assert!(names(&tree).contains(&"util.rs".to_string()));
        assert!(!names(&tree).contains(&"hello.rn".to_string()));

        tree.toggle_dir(&root.join("src"));
        assert!(names(&tree).contains(&"src".to_string()));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn all_files_excludes_ignored_and_hidden_dirs() {
        let root = temp_workspace("allfiles");
        let tree = WorkspaceTree::open(root.clone());
        let files: Vec<String> = tree
            .all_files()
            .iter()
            .map(|p| tree.relative_display(p))
            .collect();
        assert!(files.contains(&"src/main.rs".to_string()));
        assert!(files.contains(&"examples/hello.rn".to_string()));
        assert!(files.contains(&"README.md".to_string()));
        assert!(!files.iter().any(|f| f.starts_with("target/")));
        assert!(!files.iter().any(|f| f.starts_with(".hidden/")));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn search_text_is_case_insensitive_and_respects_limits() {
        let root = temp_workspace("search");
        let tree = WorkspaceTree::open(root.clone());

        assert!(tree.search_text("   ", 10).is_empty());

        let hits = tree.search_text("needle", 100);
        let summary: Vec<(String, usize)> = hits
            .iter()
            .map(|h| (h.relative.clone(), h.line))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("README.md".to_string(), 1),
                ("README.md".to_string(), 2),
                ("examples/hello.rn".to_string(), 2),
            ]
        );
        assert_eq!(hits[2].preview, "println(\"Needle\");");

        let limited = tree.search_text("needle", 2);
        assert_eq!(limited.len(), 2);
        assert_eq!(limited[0].line, 1);
        assert_eq!(limited[1].line, 2);
        // PNG files are treated as binary even if they contain matching bytes.
        assert!(limited.iter().all(|h| !h.relative.ends_with(".png")));

        let long = "x".repeat(140) + "needle";
        fs::write(root.join("src/long.txt"), &long).unwrap();
        let long_hits = tree.search_text("needle", 100);
        let long_hit = long_hits
            .iter()
            .find(|h| h.relative == "src/long.txt")
            .unwrap();
        assert!(long_hit.preview.ends_with('…'));
        assert_eq!(long_hit.preview.chars().count(), 121);
        let _ = fs::remove_dir_all(root);
    }
}
