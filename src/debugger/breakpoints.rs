use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Breakpoint {
    pub path: PathBuf,
    pub line: usize, // 1-indexed
    pub enabled: bool,
    pub hits: usize,
}

#[derive(Debug, Clone, Default)]
pub struct BreakpointStore {
    items: BTreeMap<(PathBuf, usize), Breakpoint>,
}

impl BreakpointStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn toggle(&mut self, path: &Path, line: usize) -> bool {
        let key = (normalize(path), line);
        if self.items.contains_key(&key) {
            self.items.remove(&key);
            false
        } else {
            self.items.insert(
                key.clone(),
                Breakpoint {
                    path: key.0,
                    line,
                    enabled: true,
                    hits: 0,
                },
            );
            true
        }
    }

    pub fn toggle_enabled(&mut self, path: &Path, line: usize) {
        let key = (normalize(path), line);
        if let Some(bp) = self.items.get_mut(&key) {
            bp.enabled = !bp.enabled;
        }
    }

    pub fn remove(&mut self, path: &Path, line: usize) {
        self.items.remove(&(normalize(path), line));
    }

    pub fn clear_all(&mut self) {
        self.items.clear();
    }

    /// Move every breakpoint from one file key to another (used after "Save As").
    pub fn migrate(&mut self, from: &Path, to: &Path) {
        let from = normalize(from);
        let to = normalize(to);
        if from == to {
            return;
        }
        let moved: Vec<Breakpoint> = self
            .items
            .iter()
            .filter(|((path, _), _)| path == &from)
            .map(|(_, bp)| bp.clone())
            .collect();
        for mut bp in moved {
            self.items.remove(&(from.clone(), bp.line));
            bp.path = to.clone();
            self.items.insert((to.clone(), bp.line), bp);
        }
    }

    pub fn record_hit(&mut self, path: &Path, line: usize) {
        let key = (normalize(path), line);
        if let Some(bp) = self.items.get_mut(&key) {
            bp.hits += 1;
        }
    }

    pub fn enabled_lines_for(&self, path: &Path) -> HashSet<usize> {
        let norm = normalize(path);
        self.items
            .values()
            .filter(|bp| bp.enabled && bp.path == norm)
            .map(|bp| bp.line)
            .collect()
    }

    pub fn disabled_lines_for(&self, path: &Path) -> HashSet<usize> {
        let norm = normalize(path);
        self.items
            .values()
            .filter(|bp| !bp.enabled && bp.path == norm)
            .map(|bp| bp.line)
            .collect()
    }

    pub fn all(&self) -> Vec<Breakpoint> {
        self.items.values().cloned().collect()
    }
}

fn normalize(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "rune-studio-bp-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("script.rn");
        std::fs::write(&file, "pub fn main() {}\n").unwrap();
        (dir, file)
    }

    #[test]
    fn toggle_add_remove_and_lookup() {
        let (dir, file) = temp_path("toggle");
        let mut store = BreakpointStore::new();
        assert!(store.toggle(&file, 3));
        assert!(store.toggle(&file, 7));
        assert!(!store.toggle(&file, 3));
        assert_eq!(store.enabled_lines_for(&file), HashSet::from([7]));

        store.toggle_enabled(&file, 7);
        assert!(store.enabled_lines_for(&file).is_empty());
        assert_eq!(store.disabled_lines_for(&file), HashSet::from([7]));

        store.record_hit(&file, 7);
        store.record_hit(&file, 7);
        let all = store.all();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].line, 7);
        assert_eq!(all[0].hits, 2);
        assert!(!all[0].enabled);

        store.remove(&file, 7);
        assert!(store.all().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn equivalent_spelling_normalizes_to_same_breakpoint() {
        let (dir, file) = temp_path("normalize");
        let alt = dir.join(".").join("script.rn");
        let mut store = BreakpointStore::new();
        assert!(store.toggle(&file, 4));
        // Adding via an equivalent spelling replaces/removes the same entry.
        assert!(!store.toggle(&alt, 4));
        assert!(store.all().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn migrate_moves_breakpoints_after_save_as() {
        let (dir, from) = temp_path("migrate-from");
        let to = dir.join("renamed.rn");
        std::fs::write(&to, "pub fn main() {}\n").unwrap();
        let mut store = BreakpointStore::new();
        store.toggle(&from, 2);
        store.toggle(&from, 5);
        store.record_hit(&from, 5);

        store.migrate(&from, &to);
        assert!(store.enabled_lines_for(&from).is_empty());
        assert_eq!(store.enabled_lines_for(&to), HashSet::from([2, 5]));
        let hit = store.all().into_iter().find(|bp| bp.line == 5).unwrap();
        assert_eq!(hit.hits, 1);
        assert_eq!(hit.path, std::fs::canonicalize(&to).unwrap());

        store.clear_all();
        assert!(store.all().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
