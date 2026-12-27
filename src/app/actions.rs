//! Command registry, menu definitions and command execution for Rune Studio.

use std::path::{Path, PathBuf};

use iced::widget::operation;
use iced::Task;

use super::{
    ActivityView, App, InfoPage, MenuKind, Message, PanelTab, PromptKind, PromptState, ToastKind,
    EDITOR_ID, SEARCH_INPUT_ID, TERMINAL_INPUT_ID,
};
use crate::debugger::DebugState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    NewFile,
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    SaveAll,
    CloseTab,

    Find,
    Replace,
    GoToLine,
    QuickOpen,
    CommandPalette,

    ShowExplorer,
    ShowSearch,
    ShowRunDebug,
    ToggleSidebar,
    TogglePanel,
    ToggleTerminal,
    ShowProblems,
    ShowDebugConsole,
    ShowOutput,
    ToggleTheme,

    RunScript,
    DebugScript,
    Continue,
    StepOver,
    StepInto,
    StepOut,
    StopDebug,
    ToggleBreakpoint,
    ClearBreakpoints,

    ShowWelcome,
    ShowShortcuts,
    ShowAbout,
}

impl Command {
    pub const ALL: &'static [Command] = &[
        Command::NewFile,
        Command::OpenFile,
        Command::OpenFolder,
        Command::Save,
        Command::SaveAs,
        Command::SaveAll,
        Command::CloseTab,
        Command::Find,
        Command::Replace,
        Command::GoToLine,
        Command::QuickOpen,
        Command::CommandPalette,
        Command::ShowExplorer,
        Command::ShowSearch,
        Command::ShowRunDebug,
        Command::ToggleSidebar,
        Command::TogglePanel,
        Command::ToggleTerminal,
        Command::ShowProblems,
        Command::ShowDebugConsole,
        Command::ShowOutput,
        Command::ToggleTheme,
        Command::RunScript,
        Command::DebugScript,
        Command::Continue,
        Command::StepOver,
        Command::StepInto,
        Command::StepOut,
        Command::StopDebug,
        Command::ToggleBreakpoint,
        Command::ClearBreakpoints,
        Command::ShowWelcome,
        Command::ShowShortcuts,
        Command::ShowAbout,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::NewFile => "New Text File",
            Self::OpenFile => "Open File…",
            Self::OpenFolder => "Open Folder…",
            Self::Save => "Save",
            Self::SaveAs => "Save As…",
            Self::SaveAll => "Save All",
            Self::CloseTab => "Close Editor",
            Self::Find => "Find",
            Self::Replace => "Replace",
            Self::GoToLine => "Go to Line/Column…",
            Self::QuickOpen => "Go to File…",
            Self::CommandPalette => "Show All Commands",
            Self::ShowExplorer => "Show Explorer",
            Self::ShowSearch => "Show Search",
            Self::ShowRunDebug => "Show Run and Debug",
            Self::ToggleSidebar => "Toggle Primary Side Bar",
            Self::TogglePanel => "Toggle Panel",
            Self::ToggleTerminal => "Toggle Terminal",
            Self::ShowProblems => "Show Problems",
            Self::ShowDebugConsole => "Show Debug Console",
            Self::ShowOutput => "Show Output",
            Self::ToggleTheme => "Toggle Color Theme",
            Self::RunScript => "Run Rune Script",
            Self::DebugScript => "Debug Rune Script",
            Self::Continue => "Continue",
            Self::StepOver => "Step Over",
            Self::StepInto => "Step Into",
            Self::StepOut => "Step Out",
            Self::StopDebug => "Stop Debugging",
            Self::ToggleBreakpoint => "Toggle Breakpoint",
            Self::ClearBreakpoints => "Clear All Breakpoints",
            Self::ShowWelcome => "Show Welcome Page",
            Self::ShowShortcuts => "Keyboard Shortcuts",
            Self::ShowAbout => "About Rune Studio",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            Self::NewFile
            | Self::OpenFile
            | Self::OpenFolder
            | Self::Save
            | Self::SaveAs
            | Self::SaveAll
            | Self::CloseTab => "File",
            Self::Find | Self::Replace | Self::GoToLine => "Edit",
            Self::QuickOpen | Self::CommandPalette => "Search",
            Self::ShowExplorer
            | Self::ShowSearch
            | Self::ShowRunDebug
            | Self::ToggleSidebar
            | Self::TogglePanel
            | Self::ToggleTerminal
            | Self::ShowProblems
            | Self::ShowDebugConsole
            | Self::ShowOutput
            | Self::ToggleTheme => "View",
            Self::RunScript
            | Self::DebugScript
            | Self::Continue
            | Self::StepOver
            | Self::StepInto
            | Self::StepOut
            | Self::StopDebug
            | Self::ClearBreakpoints => "Run",
            Self::ToggleBreakpoint => "Debug",
            Self::ShowWelcome | Self::ShowShortcuts | Self::ShowAbout => "Help",
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            Self::NewFile => "Ctrl+N",
            Self::OpenFile => "Ctrl+O",
            Self::Save => "Ctrl+S",
            Self::SaveAs => "Ctrl+Shift+S",
            Self::CloseTab => "Ctrl+W",
            Self::Find => "Ctrl+F",
            Self::Replace => "Ctrl+H",
            Self::GoToLine => "Ctrl+G",
            Self::QuickOpen => "Ctrl+P",
            Self::CommandPalette => "Ctrl+Shift+P",
            Self::ShowExplorer => "Ctrl+Shift+E",
            Self::ShowSearch => "Ctrl+Shift+F",
            Self::ShowRunDebug => "Ctrl+Shift+D",
            Self::ToggleSidebar => "Ctrl+B",
            Self::TogglePanel => "Ctrl+J",
            Self::ToggleTerminal => "Ctrl+`",
            Self::ShowProblems => "Ctrl+Shift+M",
            Self::RunScript => "Ctrl+F5",
            Self::DebugScript => "F5",
            Self::Continue => "F5",
            Self::StepOver => "F10",
            Self::StepInto => "F11",
            Self::StepOut => "Shift+F11",
            Self::StopDebug => "Shift+F5",
            Self::ToggleBreakpoint => "F9",
            _ => "",
        }
    }
}

pub fn menu_commands(menu: MenuKind) -> &'static [Command] {
    match menu {
        MenuKind::File => &[
            Command::NewFile,
            Command::OpenFile,
            Command::OpenFolder,
            Command::Save,
            Command::SaveAs,
            Command::SaveAll,
            Command::CloseTab,
            Command::ShowWelcome,
        ],
        MenuKind::Edit => &[
            Command::Find,
            Command::Replace,
            Command::GoToLine,
            Command::QuickOpen,
            Command::CommandPalette,
        ],
        MenuKind::View => &[
            Command::ShowExplorer,
            Command::ShowSearch,
            Command::ShowRunDebug,
            Command::ToggleSidebar,
            Command::TogglePanel,
            Command::ToggleTerminal,
            Command::ShowProblems,
            Command::ShowDebugConsole,
            Command::ShowOutput,
            Command::ToggleTheme,
            Command::ShowShortcuts,
        ],
        MenuKind::Run => &[
            Command::RunScript,
            Command::DebugScript,
            Command::Continue,
            Command::StepOver,
            Command::StepInto,
            Command::StepOut,
            Command::StopDebug,
            Command::ToggleBreakpoint,
            Command::ClearBreakpoints,
        ],
        MenuKind::Help => &[Command::ShowShortcuts, Command::ShowAbout, Command::ShowWelcome],
    }
}

pub fn is_checked(app: &App, command: Command) -> bool {
    match command {
        Command::ShowExplorer => app.sidebar_visible && app.activity == ActivityView::Explorer,
        Command::ShowSearch => app.sidebar_visible && app.activity == ActivityView::Search,
        Command::ShowRunDebug => app.sidebar_visible && app.activity == ActivityView::RunDebug,
        Command::ToggleSidebar => app.sidebar_visible,
        Command::TogglePanel => app.panel_visible,
        Command::ToggleTerminal => app.panel_visible && app.panel_tab == PanelTab::Terminal,
        Command::ShowProblems => app.panel_visible && app.panel_tab == PanelTab::Problems,
        Command::ShowDebugConsole => {
            app.panel_visible && app.panel_tab == PanelTab::DebugConsole
        }
        Command::ShowOutput => app.panel_visible && app.panel_tab == PanelTab::Output,
        _ => false,
    }
}

#[derive(Debug, Clone)]
pub enum PromptEntry {
    Command(Command),
    File(PathBuf),
    Line(usize),
}

impl PromptEntry {
    pub fn title(&self) -> String {
        match self {
            Self::Command(command) => command.title().to_string(),
            Self::File(path) => path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("untitled")
                .to_string(),
            Self::Line(line) => format!("Go to line {line}"),
        }
    }

    pub fn subtitle(&self, app: &App) -> String {
        match self {
            Self::Command(command) => command.category().to_string(),
            Self::File(path) => {
                let relative = app.workspace.relative_display(path);
                match Path::new(&relative).parent() {
                    Some(parent) if !parent.as_os_str().is_empty() => {
                        format!("./{}", parent.to_string_lossy())
                    }
                    _ => "./".to_string(),
                }
            }
            Self::Line(_) => "Current editor".to_string(),
        }
    }

    pub fn shortcut(&self) -> &'static str {
        match self {
            Self::Command(command) => command.shortcut(),
            _ => "",
        }
    }
}

fn command_matches(command: Command, query: &str) -> bool {
    let haystack = format!("{} {}", command.category(), command.title()).to_lowercase();
    query
        .split_whitespace()
        .all(|token| haystack.contains(&token.to_lowercase()))
}

fn score_path(relative: &str, file_name: &str, query: &str) -> Option<i32> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let rel = relative.to_lowercase();
    let name = file_name.to_lowercase();
    let tokens: Vec<&str> = q.split_whitespace().collect();
    if tokens.iter().any(|token| !rel.contains(token)) {
        return None;
    }
    let mut score = 0;
    if name.starts_with(&q) {
        score += 120;
    } else if name.contains(&q) {
        score += 90;
    }
    if rel.contains(&q) {
        score += 30;
    }
    for token in tokens {
        if name.contains(token) {
            score += 12;
        } else {
            score += 2;
        }
    }
    Some(score)
}

const MAX_PROMPT_ENTRIES: usize = 80;

pub fn prompt_entries(app: &App, prompt: &PromptState) -> Vec<PromptEntry> {
    match prompt.kind {
        PromptKind::CommandPalette => Command::ALL
            .iter()
            .copied()
            .filter(|command| command_matches(*command, &prompt.query))
            .take(MAX_PROMPT_ENTRIES)
            .map(PromptEntry::Command)
            .collect(),
        PromptKind::QuickOpen => {
            let mut scored: Vec<(i32, usize, PathBuf)> = Vec::new();
            for (index, path) in app.all_files.iter().enumerate() {
                let relative = app.workspace.relative_display(path);
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                if let Some(score) = score_path(&relative, &file_name, &prompt.query) {
                    scored.push((score, index, path.clone()));
                }
            }
            scored.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| a.2.to_string_lossy().len().cmp(&b.2.to_string_lossy().len()))
                    .then_with(|| a.1.cmp(&b.1))
            });
            scored
                .into_iter()
                .take(MAX_PROMPT_ENTRIES)
                .map(|(_, _, path)| PromptEntry::File(path))
                .collect()
        }
        PromptKind::GoToLine => {
            let trimmed = prompt.query.trim();
            match trimmed.parse::<usize>() {
                Ok(line) if line > 0 => vec![PromptEntry::Line(line)],
                _ => Vec::new(),
            }
        }
    }
}

pub fn execute_prompt_entry(app: &mut App, entry: PromptEntry) -> Task<Message> {
    match entry {
        PromptEntry::Command(command) => execute(app, command),
        PromptEntry::File(path) => {
            app.open_path(path, None, None);
            operation::focus(EDITOR_ID)
        }
        PromptEntry::Line(line) => {
            if let Some(buf) = app.buffers.active_mut() {
                buf.move_cursor_to_line(line);
            }
            app.pending_editor_reveal = Some(line);
            operation::focus(EDITOR_ID)
        }
    }
}

pub fn execute(app: &mut App, command: Command) -> Task<Message> {
    match command {
        Command::NewFile => app.new_untitled(),
        Command::OpenFile => Task::done(Message::OpenFileDialog),
        Command::OpenFolder => Task::done(Message::OpenFolderDialog),
        Command::Save => app.save_active(),
        Command::SaveAs => app.save_as_dialog(),
        Command::SaveAll => app.save_all(),
        Command::CloseTab => {
            if let Some(id) = app.buffers.active_id() {
                app.request_close_tab(id);
            } else {
                app.notify(ToastKind::Info, "No active editor to close");
            }
            Task::none()
        }
        Command::Find => app.open_find(false),
        Command::Replace => app.open_find(true),
        Command::GoToLine => app.open_prompt(PromptKind::GoToLine),
        Command::QuickOpen => app.open_prompt(PromptKind::QuickOpen),
        Command::CommandPalette => app.open_prompt(PromptKind::CommandPalette),

        Command::ShowExplorer => {
            app.activity = ActivityView::Explorer;
            app.sidebar_visible = true;
            Task::none()
        }
        Command::ShowSearch => {
            app.activity = ActivityView::Search;
            app.sidebar_visible = true;
            operation::focus(SEARCH_INPUT_ID)
        }
        Command::ShowRunDebug => {
            app.activity = ActivityView::RunDebug;
            app.sidebar_visible = true;
            Task::none()
        }
        Command::ToggleSidebar => {
            app.sidebar_visible = !app.sidebar_visible;
            Task::none()
        }
        Command::TogglePanel => {
            app.panel_visible = !app.panel_visible;
            Task::none()
        }
        Command::ToggleTerminal => {
            if app.panel_visible && app.panel_tab == PanelTab::Terminal {
                app.panel_visible = false;
                Task::none()
            } else {
                app.panel_visible = true;
                app.panel_tab = PanelTab::Terminal;
                app.ensure_terminal();
                operation::focus(TERMINAL_INPUT_ID)
            }
        }
        Command::ShowProblems => {
            app.panel_visible = true;
            app.panel_tab = PanelTab::Problems;
            Task::none()
        }
        Command::ShowDebugConsole => {
            app.panel_visible = true;
            app.panel_tab = PanelTab::DebugConsole;
            Task::none()
        }
        Command::ShowOutput => {
            app.panel_visible = true;
            app.panel_tab = PanelTab::Output;
            Task::none()
        }
        Command::ToggleTheme => Task::done(Message::ToggleTheme),

        Command::RunScript => Task::done(Message::RunScript),
        Command::DebugScript => Task::done(Message::DebugScript),
        Command::Continue => Task::done(Message::DebugCommand(
            crate::debugger::DebugCommand::Continue,
        )),
        Command::StepOver => Task::done(Message::DebugCommand(
            crate::debugger::DebugCommand::StepOver,
        )),
        Command::StepInto => Task::done(Message::DebugCommand(
            crate::debugger::DebugCommand::StepInto,
        )),
        Command::StepOut => Task::done(Message::DebugCommand(
            crate::debugger::DebugCommand::StepOut,
        )),
        Command::StopDebug => Task::done(Message::StopDebug),
        Command::ToggleBreakpoint => {
            if let Some(buf) = app.buffers.active() {
                if !buf.is_rune() {
                    app.notify(
                        ToastKind::Warning,
                        "Breakpoints are only supported in Rune scripts",
                    );
                    return Task::none();
                }
                let (line, _) = buf.cursor_position();
                let path = app.breakpoint_path(buf.id);
                app.toggle_breakpoint(path, line);
            } else {
                app.notify(ToastKind::Info, "Open a Rune script first");
            }
            Task::none()
        }
        Command::ClearBreakpoints => {
            app.clear_breakpoints();
            Task::none()
        }

        Command::ShowWelcome => {
            if app.buffers.has_dirty() {
                app.notify(
                    ToastKind::Warning,
                    "Save or close dirty editors before showing the Welcome page",
                );
            } else {
                let ids: Vec<_> = app.buffers.buffers().iter().map(|b| b.id).collect();
                for id in ids {
                    app.buffers.close(id);
                }
                app.diagnostics.clear();
                app.diagnostics_buffer = None;
            }
            Task::none()
        }
        Command::ShowShortcuts => {
            app.info_page = Some(InfoPage::Shortcuts);
            Task::none()
        }
        Command::ShowAbout => {
            app.info_page = Some(InfoPage::About);
            Task::none()
        }
    }
}

/// Whether a command can run right now (used to grey out menu entries).
pub fn is_enabled(app: &App, command: Command) -> bool {
    let has_buffer = app.buffers.active().is_some();
    let is_rune = app.buffers.active().map(|b| b.is_rune()).unwrap_or(false);
    let paused = matches!(app.run_state, DebugState::Paused { .. });
    let active_debug = !matches!(app.run_state, DebugState::Idle);
    match command {
        Command::Save
        | Command::SaveAs
        | Command::CloseTab
        | Command::Find
        | Command::Replace
        | Command::GoToLine => has_buffer,
        Command::SaveAll => app.buffers.has_dirty(),
        Command::RunScript | Command::DebugScript | Command::ToggleBreakpoint => is_rune,
        Command::Continue
        | Command::StepOver
        | Command::StepInto
        | Command::StepOut => paused,
        Command::StopDebug => active_debug,
        Command::ClearBreakpoints => !app.breakpoints.all().is_empty(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_command_is_reachable_from_a_menu() {
        let mut reachable: HashSet<Command> = HashSet::new();
        for menu in MenuKind::ALL {
            let commands = menu_commands(menu);
            assert!(!commands.is_empty(), "menu {menu:?} has no commands");
            let mut seen: HashSet<Command> = HashSet::new();
            for command in commands {
                assert!(
                    seen.insert(*command),
                    "command {command:?} appears twice in {menu:?}"
                );
                reachable.insert(*command);
            }
        }
        for command in Command::ALL {
            assert!(
                reachable.contains(command),
                "command {command:?} is not in any menu"
            );
            assert!(!command.title().is_empty());
            assert!(!command.category().is_empty());
        }
        assert_eq!(reachable.len(), Command::ALL.len());
        // Command::ALL must not contain duplicates.
        let unique: HashSet<Command> = Command::ALL.iter().copied().collect();
        assert_eq!(unique.len(), Command::ALL.len());
    }

    #[test]
    fn command_matching_uses_category_and_title_tokens() {
        assert!(command_matches(Command::ToggleTheme, "theme"));
        assert!(command_matches(Command::ToggleTheme, "view theme"));
        assert!(command_matches(Command::Save, "file save"));
        assert!(command_matches(Command::Save, "save file"));
        assert!(!command_matches(Command::ToggleTheme, "file"));
        assert!(!command_matches(Command::Save, "zzz"));
    }

    #[test]
    fn path_scoring_prefers_prefix_matches() {
        assert_eq!(score_path("examples/hello.rn", "hello.rn", ""), Some(0));
        assert_eq!(score_path("src/main.rs", "main.rs", "zzz"), None);
        let prefix = score_path("src/main.rs", "main.rs", "main").unwrap();
        let contained = score_path("src/domain.rs", "domain.rs", "main").unwrap();
        assert!(prefix > contained);
        assert!(score_path("src/app/actions.rs", "actions.rs", "act").is_some());
    }

    #[test]
    fn prompt_entries_expose_titles_and_shortcuts() {
        let command = PromptEntry::Command(Command::ToggleTheme);
        assert_eq!(command.title(), "Toggle Color Theme");
        assert_eq!(command.shortcut(), "");
        assert_eq!(PromptEntry::Line(42).title(), "Go to line 42");
        assert_eq!(PromptEntry::Line(42).shortcut(), "");
        assert_eq!(
            PromptEntry::File(PathBuf::from("/tmp/example/hello.rn")).title(),
            "hello.rn"
        );
    }
}
