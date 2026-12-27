pub mod actions;
pub mod icons;
pub mod layout;
pub mod panels;
pub mod theme;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::keyboard::key::Named;
use iced::widget::{operation, text_editor};
use iced::{event, keyboard, mouse, window, Point, Size, Subscription, Task};

use crate::debugger::{
    compile_check_rune, BreakpointStore, DebugCommand, DebugEngineHandle, DebugEvent, DebugState,
    DiagnosticItem, DiagnosticSeverity, LocalSlot, StackFrameInfo,
};
use crate::editor::{EDITOR_LINE_HEIGHT, EDITOR_TOP_PAD};
use crate::terminal::{PtySession, TerminalBuffer};
use crate::workspace::{BufferId, BufferStore, SearchHit, WorkspaceTree};

use self::actions::Command;
use self::theme::{IdeThemeKind, Palette};

pub const MENUBAR_HEIGHT: f32 = 34.0;
pub const ACTIVITY_WIDTH: f32 = 46.0;
pub const SPLITTER_SIZE: f32 = 5.0;
pub const TABSTRIP_HEIGHT: f32 = 36.0;
pub const BREADCRUMB_HEIGHT: f32 = 24.0;
pub const PANEL_HEADER_HEIGHT: f32 = 32.0;
pub const STATUSBAR_HEIGHT: f32 = 24.0;

pub const EDITOR_ID: &str = "rune-studio-editor";
pub const EDITOR_SCROLL_ID: &str = "rune-studio-editor-scroll";
pub const TERMINAL_SCROLL_ID: &str = "rune-studio-terminal-scroll";
pub const DEBUG_CONSOLE_SCROLL_ID: &str = "rune-studio-debug-console-scroll";
pub const OUTPUT_SCROLL_ID: &str = "rune-studio-output-scroll";
pub const PROMPT_INPUT_ID: &str = "rune-studio-prompt-input";
pub const FIND_INPUT_ID: &str = "rune-studio-find-input";
pub const REPLACE_INPUT_ID: &str = "rune-studio-replace-input";
pub const TERMINAL_INPUT_ID: &str = "rune-studio-terminal-input";
pub const SEARCH_INPUT_ID: &str = "rune-studio-search-input";

const TICK_INTERVAL_MS: u64 = 40;
const TOAST_LIFETIME: Duration = Duration::from_secs(4);
const LINT_DEBOUNCE: Duration = Duration::from_millis(450);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityView {
    Explorer,
    Search,
    RunDebug,
}

impl ActivityView {
    pub fn title(self) -> &'static str {
        match self {
            Self::Explorer => "EXPLORER",
            Self::Search => "SEARCH",
            Self::RunDebug => "RUN AND DEBUG",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Terminal,
    Problems,
    DebugConsole,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    File,
    Edit,
    View,
    Run,
    Help,
}

impl MenuKind {
    pub const ALL: [MenuKind; 5] = [
        MenuKind::File,
        MenuKind::Edit,
        MenuKind::View,
        MenuKind::Run,
        MenuKind::Help,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Run => "Run",
            Self::Help => "Help",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
    CommandPalette,
    QuickOpen,
    GoToLine,
}

impl PromptKind {
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::CommandPalette => "Type the name of a command to run…",
            Self::QuickOpen => "Search files by name…",
            Self::GoToLine => "Type a line number and press Enter…",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoPage {
    Shortcuts,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Stdout,
    Stderr,
    Info,
    Success,
    System,
}

#[derive(Debug, Clone)]
pub struct LogLine {
    pub kind: LogKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub born: Instant,
}

#[derive(Debug, Clone)]
pub struct PromptState {
    pub kind: PromptKind,
    pub query: String,
    pub selected: usize,
}

#[derive(Debug, Clone)]
pub struct PausedState {
    pub line: usize,
    pub col: usize,
    pub frames: Vec<StackFrameInfo>,
    pub locals: Vec<LocalSlot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragTarget {
    Sidebar,
    Panel,
}

pub struct TerminalState {
    pub buffer: TerminalBuffer,
    pub session: Option<PtySession>,
    pub cols: u16,
    pub rows: u16,
    pub shell: String,
    pub error: Option<String>,
}

impl TerminalState {
    pub fn spawn(cwd: &Path, cols: u16, rows: u16, palette: Palette) -> Self {
        let mut state = Self {
            buffer: TerminalBuffer::new(cols as usize, rows as usize),
            session: None,
            cols,
            rows,
            shell: String::from("shell"),
            error: None,
        };
        state.try_spawn(cwd, palette);
        state
    }

    pub fn respawn(&mut self, cwd: &Path, palette: Palette) {
        self.session = None;
        self.buffer = TerminalBuffer::new(self.cols as usize, self.rows as usize);
        self.error = None;
        self.try_spawn(cwd, palette);
    }

    fn try_spawn(&mut self, cwd: &Path, palette: Palette) {
        match PtySession::spawn(cwd, self.cols, self.rows) {
            Ok(session) => {
                self.shell = session.shell_name().to_string();
                self.buffer.append_system_line(
                    &format!(
                        " Rune Studio terminal · {} · {}",
                        self.shell,
                        cwd.display()
                    ),
                    palette.info,
                );
                self.session = Some(session);
                self.error = None;
            }
            Err(err) => {
                self.error = Some(format!("Could not start terminal: {err}"));
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    Key(keyboard::Event),
    CursorMoved(Point),
    MouseReleased,
    WindowResized(Size),

    ToggleMenu(MenuKind),
    CloseMenu,
    MenuAction(Command),
    ActivitySelected(ActivityView),
    PanelTabSelected(PanelTab),
    ClosePanel,

    StartDragSidebar,
    StartDragPanel,

    TreeToggle(PathBuf),
    TreeOpenFile(PathBuf),
    RefreshWorkspace,
    CollapseAll,
    OpenFolderDialog,
    OpenFolderPicked(Option<PathBuf>),
    OpenFileDialog,
    OpenFilePicked(Option<PathBuf>),

    TabSelected(BufferId),
    RequestCloseTab(BufferId),
    ConfirmCloseSave,
    ConfirmCloseDiscard,
    ConfirmCloseCancel,
    EditorAction(text_editor::Action),
    SaveActive,
    SaveAsDialog,
    SaveAsPicked(Option<PathBuf>),

    FindQueryChanged(String),
    ReplaceQueryChanged(String),
    FindNext,
    FindPrev,
    ReplaceAll,
    CloseFind,

    SearchQueryChanged(String),

    PromptQueryChanged(String),
    PromptSubmit,
    PromptClosed,
    PromptPrev,
    PromptNext,
    PromptClicked(usize),

    TerminalInputChanged(String),
    TerminalSubmit,
    TerminalInterrupt(bool),
    TerminalClear,
    TerminalRestart,

    RunScript,
    DebugScript,
    DebugCommand(DebugCommand),
    StopDebug,
    ToggleBreakpoint(PathBuf, usize),
    ToggleBreakpointEnabled(PathBuf, usize),
    RemoveBreakpoint(PathBuf, usize),
    ClearBreakpoints,
    JumpToLocation(Option<PathBuf>, usize, usize),

    ClearOutput,
    ClearDebugConsole,
    ToastDismiss,
    OpenRecent(PathBuf),
    ToggleTheme,
    CloseInfo,
}

pub struct App {
    pub theme: IdeThemeKind,
    pub workspace: WorkspaceTree,
    pub all_files: Vec<PathBuf>,
    pub buffers: BufferStore,

    pub activity: ActivityView,
    pub sidebar_visible: bool,
    pub sidebar_width: f32,
    pub panel_visible: bool,
    pub panel_height: f32,
    pub panel_tab: PanelTab,
    pub window_size: Size,

    pub search_query: String,
    pub search_hits: Vec<SearchHit>,

    pub terminal: Option<TerminalState>,
    pub terminal_input: String,

    pub debug_lines: Vec<LogLine>,
    pub output_lines: Vec<LogLine>,
    pub breakpoints: BreakpointStore,
    pub debug: Option<DebugEngineHandle>,
    pub run_state: DebugState,
    pub paused: Option<PausedState>,
    pub debug_buffer: Option<BufferId>,
    debug_stream_buf: String,
    seen_debug_lines: usize,
    seen_output_lines: usize,

    pub diagnostics: Vec<DiagnosticItem>,
    pub diagnostics_buffer: Option<BufferId>,
    lint_due: Option<Instant>,

    pub prompt: Option<PromptState>,
    pub open_menu: Option<MenuKind>,
    pub info_page: Option<InfoPage>,
    pub confirm_close: Option<BufferId>,
    pub close_after_save: Option<BufferId>,

    pub find_open: bool,
    pub find_query: String,
    pub replace_query: String,
    pub find_status: Option<(usize, usize)>,

    pub toast: Option<Toast>,
    pub recent: Vec<PathBuf>,
    pub dragging: Option<DragTarget>,
    pending_editor_reveal: Option<usize>,
}

impl App {
    pub fn new() -> Self {
        let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::with_root(root, true)
    }

    #[cfg(test)]
    pub(crate) fn for_test(root: PathBuf) -> Self {
        Self::with_root(root, false)
    }

    fn with_root(root: PathBuf, spawn_terminal: bool) -> Self {
        let workspace = WorkspaceTree::open(root.clone());
        let all_files = workspace.all_files();
        let palette = IdeThemeKind::default().palette();

        let terminal = if spawn_terminal {
            Some(TerminalState::spawn(&root, 120, 26, palette))
        } else {
            None
        };

        let mut app = Self {
            theme: IdeThemeKind::default(),
            workspace,
            all_files,
            buffers: BufferStore::new(),
            activity: ActivityView::Explorer,
            sidebar_visible: true,
            sidebar_width: 282.0,
            panel_visible: true,
            panel_height: 226.0,
            panel_tab: PanelTab::Terminal,
            window_size: Size::new(1440.0, 900.0),
            search_query: String::new(),
            search_hits: Vec::new(),
            terminal,
            terminal_input: String::new(),
            debug_lines: Vec::new(),
            output_lines: Vec::new(),
            breakpoints: BreakpointStore::new(),
            debug: None,
            run_state: DebugState::Idle,
            paused: None,
            debug_buffer: None,
            debug_stream_buf: String::new(),
            seen_debug_lines: 0,
            seen_output_lines: 0,
            diagnostics: Vec::new(),
            diagnostics_buffer: None,
            lint_due: None,
            prompt: None,
            open_menu: None,
            info_page: None,
            confirm_close: None,
            close_after_save: None,
            find_open: false,
            find_query: String::new(),
            replace_query: String::new(),
            find_status: None,
            toast: None,
            recent: Vec::new(),
            dragging: None,
            pending_editor_reveal: None,
        };

        // Open the bundled Rune example on first launch when available.
        let hello = root.join("examples").join("hello.rn");
        if hello.is_file() {
            app.open_path(hello, None, None);
        }

        app.log_output(
            LogKind::System,
            format!("Rune Studio ready · workspace {}", app.workspace.root.display()),
        );
        app
    }

    pub fn palette(&self) -> Palette {
        self.theme.palette()
    }

    pub fn title(&self) -> String {
        let dirty_mark = |id: BufferId| -> &'static str {
            self.buffers
                .find_by_id(id)
                .map(|b| if b.dirty { "● " } else { "" })
                .unwrap_or("")
        };
        if let Some(id) = self.buffers.active_id() {
            if let Some(buf) = self.buffers.find_by_id(id) {
                return format!("{}{} — Rune Studio", dirty_mark(id), buf.title);
            }
        }
        format!("Rune Studio — {}", self.workspace.root_name())
    }

    pub fn theme_iced(&self) -> iced::Theme {
        self.theme.to_iced_theme()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(Duration::from_millis(TICK_INTERVAL_MS)).map(|_| Message::Tick),
            event::listen_with(global_event),
        ])
    }

    // ---------------------------------------------------------------------------------------------
    // Notifications & logging
    // ---------------------------------------------------------------------------------------------

    pub fn notify(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.toast = Some(Toast {
            text: text.into(),
            kind,
            born: Instant::now(),
        });
    }

    pub fn log_output(&mut self, kind: LogKind, text: impl Into<String>) {
        push_log(&mut self.output_lines, kind, &text.into());
    }

    pub fn log_debug(&mut self, kind: LogKind, text: impl Into<String>) {
        push_log(&mut self.debug_lines, kind, &text.into());
    }

    pub fn breakpoint_path(&self, id: BufferId) -> PathBuf {
        match self.buffers.find_by_id(id).and_then(|b| b.path.clone()) {
            Some(path) => path,
            None => PathBuf::from(format!("rune-untitled://{id}")),
        }
    }

    pub fn display_path(&self, path: &Path) -> String {
        if path.starts_with("rune-untitled://") {
            return "untitled".to_string();
        }
        let relative = path
            .strip_prefix(&self.workspace.root)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| path.to_string_lossy().to_string());
        if relative.is_empty() {
            self.workspace.root_name()
        } else {
            relative
        }
    }

    pub fn paused_line_for(&self, id: BufferId) -> Option<usize> {
        if self.debug_buffer == Some(id) {
            self.paused.as_ref().map(|p| p.line)
        } else {
            None
        }
    }

    pub fn diagnostics_for(&self, id: BufferId) -> &[DiagnosticItem] {
        if self.diagnostics_buffer == Some(id) {
            &self.diagnostics
        } else {
            &[]
        }
    }

    pub fn error_lines_for(&self, id: BufferId) -> HashSet<usize> {
        self.diagnostics_for(id)
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .map(|d| d.line)
            .collect()
    }

    pub fn diagnostic_count(&self, severity: DiagnosticSeverity) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count()
    }

    // ---------------------------------------------------------------------------------------------
    // Linting
    // ---------------------------------------------------------------------------------------------

    pub fn lint_buffer(&mut self, id: BufferId) {
        let Some(buf) = self.buffers.find_by_id(id) else {
            self.diagnostics.clear();
            self.diagnostics_buffer = None;
            return;
        };
        if !buf.is_rune() {
            self.diagnostics.clear();
            self.diagnostics_buffer = Some(id);
            return;
        }
        let result = compile_check_rune(&buf.text(), buf.path.clone());
        self.diagnostics = result;
        self.diagnostics_buffer = Some(id);
    }

    fn lint_active(&mut self) {
        if let Some(id) = self.buffers.active_id() {
            self.lint_buffer(id);
        }
    }

    // ---------------------------------------------------------------------------------------------
    // Files & buffers
    // ---------------------------------------------------------------------------------------------

    pub fn open_path(&mut self, path: PathBuf, line: Option<usize>, col: Option<usize>) -> bool {
        match self.buffers.open_file(path.clone()) {
            Ok(id) => {
                if let Some(buf) = self.buffers.find_by_id_mut(id) {
                    match (line, col) {
                        (Some(l), Some(c)) => buf.move_cursor_to_line_col(l, c),
                        (Some(l), None) => buf.move_cursor_to_line(l),
                        _ => {}
                    }
                }
                self.workspace.reveal(&path);
                self.push_recent(path.clone());
                self.lint_buffer(id);
                self.find_status = None;
                if let Some(l) = line {
                    self.pending_editor_reveal = Some(l);
                }
                let relative = self.workspace.relative_display(&path);
                self.log_output(LogKind::Info, format!("Opened {relative}"));
                true
            }
            Err(err) => {
                self.notify(
                    ToastKind::Error,
                    format!("Could not open {}: {err}", path.display()),
                );
                false
            }
        }
    }

    fn push_recent(&mut self, path: PathBuf) {
        self.recent.retain(|p| p != &path);
        self.recent.insert(0, path);
        self.recent.truncate(8);
    }

    pub fn new_untitled(&mut self) -> Task<Message> {
        let id = self.buffers.new_untitled();
        self.lint_buffer(id);
        self.find_status = None;
        self.log_output(LogKind::Info, "Created new Rune script");
        operation::focus(EDITOR_ID)
    }

    fn close_buffer_now(&mut self, id: BufferId) {
        self.buffers.close(id);
        if self.confirm_close == Some(id) {
            self.confirm_close = None;
        }
        if self.diagnostics_buffer == Some(id) {
            self.diagnostics.clear();
            self.diagnostics_buffer = None;
        }
        self.find_status = None;
        self.lint_active();
    }

    pub fn request_close_tab(&mut self, id: BufferId) {
        let dirty = self
            .buffers
            .find_by_id(id)
            .map(|b| b.dirty)
            .unwrap_or(false);
        if dirty {
            self.confirm_close = Some(id);
        } else {
            self.close_buffer_now(id);
        }
    }

    fn select_tab(&mut self, id: BufferId) {
        self.buffers.activate(id);
        self.lint_buffer(id);
        self.find_status = None;
    }

    fn cycle_tab(&mut self, forward: bool) {
        let buffers = self.buffers.buffers();
        if buffers.len() < 2 {
            return;
        }
        let Some(active) = self.buffers.active_id() else {
            return;
        };
        let Some(pos) = buffers.iter().position(|b| b.id == active) else {
            return;
        };
        let next = if forward {
            (pos + 1) % buffers.len()
        } else {
            (pos + buffers.len() - 1) % buffers.len()
        };
        let id = buffers[next].id;
        self.select_tab(id);
    }

    pub fn save_active(&mut self) -> Task<Message> {
        let Some(id) = self.buffers.active_id() else {
            self.notify(ToastKind::Info, "No active editor to save");
            return Task::none();
        };
        let (path, title) = match self.buffers.find_by_id(id) {
            Some(buf) => (buf.path.clone(), buf.title.clone()),
            None => return Task::none(),
        };
        if path.is_none() {
            return self.save_as_dialog();
        }
        let Some(buf) = self.buffers.find_by_id_mut(id) else {
            return Task::none();
        };
        match buf.save() {
            Ok(saved) => {
                self.workspace.refresh();
                self.all_files = self.workspace.all_files();
                self.workspace.reveal(&saved);
                self.lint_buffer(id);
                let relative = self.workspace.relative_display(&saved);
                self.notify(ToastKind::Success, format!("Saved {relative}"));
                self.log_output(LogKind::Success, format!("Saved {relative}"));
            }
            Err(err) => {
                self.notify(ToastKind::Error, format!("Save failed for {title}: {err}"));
            }
        }
        Task::none()
    }

    pub fn save_all(&mut self) -> Task<Message> {
        let targets: Vec<BufferId> = self
            .buffers
            .buffers()
            .iter()
            .filter(|b| b.dirty && b.path.is_some())
            .map(|b| b.id)
            .collect();
        let mut saved = 0usize;
        let mut errors = Vec::new();
        for id in &targets {
            if let Some(buf) = self.buffers.find_by_id_mut(*id) {
                match buf.save() {
                    Ok(_) => saved += 1,
                    Err(err) => errors.push(format!("{}: {err}", buf.title)),
                }
            }
        }
        if saved > 0 {
            self.workspace.refresh();
            self.all_files = self.workspace.all_files();
            self.lint_active();
            self.log_output(LogKind::Success, format!("Saved {saved} file(s)"));
        }
        if errors.is_empty() {
            if saved == 0 {
                self.notify(ToastKind::Info, "No dirty files to save");
            } else {
                self.notify(ToastKind::Success, format!("Saved {saved} file(s)"));
            }
        } else {
            self.notify(ToastKind::Error, format!("Save errors: {}", errors.join("; ")));
        }
        Task::none()
    }

    pub fn save_as_dialog(&mut self) -> Task<Message> {
        let Some(buf) = self.buffers.active() else {
            self.notify(ToastKind::Info, "No active editor to save");
            return Task::none();
        };
        let directory = buf
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.workspace.root.clone());
        let picked = rfd::FileDialog::new()
            .set_title("Save As")
            .set_directory(directory)
            .set_file_name(&buf.title)
            .add_filter("Rune scripts", &["rn"])
            .add_filter("All files", &["*"])
            .save_file();
        Task::done(Message::SaveAsPicked(picked))
    }

    fn apply_save_as(&mut self, path: PathBuf, buffer_id: BufferId) {
        let old_bp_key = self.breakpoint_path(buffer_id);
        let title = match self.buffers.find_by_id(buffer_id) {
            Some(buf) => buf.title.clone(),
            None => return,
        };
        let Some(buf) = self.buffers.find_by_id_mut(buffer_id) else {
            return;
        };
        match buf.save_as(path.clone()) {
            Ok(()) => {
                self.breakpoints.migrate(&old_bp_key, &path);
                self.workspace.refresh();
                self.all_files = self.workspace.all_files();
                self.workspace.reveal(&path);
                self.push_recent(path.clone());
                self.lint_buffer(buffer_id);
                let relative = self.workspace.relative_display(&path);
                self.notify(ToastKind::Success, format!("Saved {relative}"));
                self.log_output(LogKind::Success, format!("Saved {relative}"));
                self.sync_breakpoints_for(&path);
            }
            Err(err) => {
                self.notify(ToastKind::Error, format!("Save failed for {title}: {err}"));
            }
        }
    }

    fn apply_open_folder(&mut self, root: PathBuf) {
        if !root.is_dir() {
            self.notify(
                ToastKind::Error,
                format!("{} is not a directory", root.display()),
            );
            return;
        }
        self.workspace = WorkspaceTree::open(root.clone());
        self.all_files = self.workspace.all_files();
        self.search_query.clear();
        self.search_hits.clear();
        self.activity = ActivityView::Explorer;
        self.sidebar_visible = true;
        let palette = self.palette();
        let (cols, rows) = self.terminal_target_size();
        self.terminal = Some(TerminalState::spawn(&root, cols, rows, palette));
        self.log_output(LogKind::Info, format!("Opened folder {}", root.display()));
        self.notify(ToastKind::Info, format!("Opened folder {}", root.display()));
    }

    fn apply_open_file(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.apply_open_folder(path);
        } else {
            self.open_path(path, None, None);
        }
    }

    // ---------------------------------------------------------------------------------------------
    // Find & replace
    // ---------------------------------------------------------------------------------------------

    pub(crate) fn open_find(&mut self, focus_replace: bool) -> Task<Message> {
        self.find_open = true;
        if self.find_query.is_empty() {
            if let Some(buf) = self.buffers.active() {
                if let Some(selection) = buf.content.selection() {
                    let trimmed = selection.trim();
                    if !trimmed.is_empty() && !trimmed.contains('\n') {
                        self.find_query = trimmed.to_string();
                    }
                }
            }
        }
        if focus_replace {
            operation::focus(REPLACE_INPUT_ID)
        } else {
            operation::focus(FIND_INPUT_ID)
        }
    }

    fn find_in_buffer(&mut self, forward: bool) -> Task<Message> {
        let query = self.find_query.clone();
        if query.is_empty() {
            self.notify(ToastKind::Info, "Type something to search for");
            return Task::none();
        }
        let Some(buf) = self.buffers.active_mut() else {
            return Task::none();
        };
        let (index, total) = buf.select_next_match(&query, forward);
        if total == 0 {
            self.find_status = Some((0, 0));
            self.notify(ToastKind::Info, format!("No results for \"{query}\""));
        } else {
            self.find_status = Some((index, total));
            self.pending_editor_reveal = Some(buf.cursor_position().0);
        }
        Task::none()
    }

    fn replace_all(&mut self) -> Task<Message> {
        let find = self.find_query.clone();
        let replace = self.replace_query.clone();
        if find.is_empty() {
            self.notify(ToastKind::Info, "Type something to replace");
            return Task::none();
        }
        let Some(buf) = self.buffers.active_mut() else {
            return Task::none();
        };
        let count = buf.replace_all(&find, &replace);
        if count > 0 {
            self.lint_due = Some(Instant::now());
            self.find_status = Some((0, 0));
            self.notify(ToastKind::Success, format!("Replaced {count} occurrence(s)"));
            self.log_output(LogKind::Info, format!("Replaced {count} occurrence(s)"));
        } else {
            self.notify(ToastKind::Info, format!("No matches for \"{find}\""));
        }
        Task::none()
    }

    // ---------------------------------------------------------------------------------------------
    // Prompts (command palette / quick open / go to line)
    // ---------------------------------------------------------------------------------------------

    pub(crate) fn open_prompt(&mut self, kind: PromptKind) -> Task<Message> {
        self.prompt = Some(PromptState {
            kind,
            query: String::new(),
            selected: 0,
        });
        self.open_menu = None;
        self.info_page = None;
        operation::focus(PROMPT_INPUT_ID)
    }

    fn close_prompt(&mut self) -> Task<Message> {
        self.prompt = None;
        operation::focus(EDITOR_ID)
    }

    fn submit_prompt(&mut self, index: Option<usize>) -> Task<Message> {
        let Some(prompt) = self.prompt.clone() else {
            return Task::none();
        };
        let entries = actions::prompt_entries(self, &prompt);
        let target = index.unwrap_or(prompt.selected);
        self.prompt = None;
        match entries.get(target).cloned() {
            Some(entry) => actions::execute_prompt_entry(self, entry),
            None => operation::focus(EDITOR_ID),
        }
    }

    fn move_prompt_selection(&mut self, delta: isize) {
        let Some(prompt) = self.prompt.clone() else {
            return;
        };
        let len = actions::prompt_entries(self, &prompt).len();
        let Some(state) = self.prompt.as_mut() else {
            return;
        };
        if len == 0 {
            state.selected = 0;
            return;
        }
        let selected = state.selected as isize + delta;
        state.selected = selected.rem_euclid(len as isize) as usize;
    }

    // ---------------------------------------------------------------------------------------------
    // Terminal
    // ---------------------------------------------------------------------------------------------

    pub fn terminal_target_size(&self) -> (u16, u16) {
        let left = ACTIVITY_WIDTH
            + if self.sidebar_visible {
                self.sidebar_width + SPLITTER_SIZE
            } else {
                0.0
            };
        let width = (self.window_size.width - left - 34.0).max(240.0);
        let height = if self.panel_visible {
            (self.panel_height - PANEL_HEADER_HEIGHT - 42.0).max(60.0)
        } else {
            300.0
        };
        let cols = (width / 7.8).floor().clamp(30.0, 240.0) as u16;
        let rows = (height / 17.0).floor().clamp(4.0, 90.0) as u16;
        (cols, rows)
    }

    fn toggle_terminal_panel(&mut self) -> Task<Message> {
        if self.panel_visible && self.panel_tab == PanelTab::Terminal {
            self.panel_visible = false;
            Task::none()
        } else {
            self.panel_visible = true;
            self.panel_tab = PanelTab::Terminal;
            self.ensure_terminal();
            operation::focus(TERMINAL_INPUT_ID)
        }
    }

    pub fn ensure_terminal(&mut self) {
        if self.terminal.is_none() {
            let palette = self.palette();
            let (cols, rows) = self.terminal_target_size();
            self.terminal = Some(TerminalState::spawn(&self.workspace.root, cols, rows, palette));
            return;
        }
        if let Some(term) = &self.terminal {
            if term.session.is_none() {
                let palette = self.palette();
                let root = self.workspace.root.clone();
                if let Some(term) = self.terminal.as_mut() {
                    term.respawn(&root, palette);
                }
            }
        }
    }

    fn terminal_submit(&mut self) -> Task<Message> {
        let line = std::mem::take(&mut self.terminal_input);
        if let Some(term) = self.terminal.as_mut() {
            if let Some(session) = term.session.as_mut() {
                session.send_line(&line);
            } else {
                self.notify(ToastKind::Warning, "Terminal is not running");
            }
        }
        operation::focus(TERMINAL_INPUT_ID)
    }

    fn terminal_restart(&mut self) {
        let palette = self.palette();
        let root = self.workspace.root.clone();
        if let Some(term) = self.terminal.as_mut() {
            term.respawn(&root, palette);
        } else {
            let (cols, rows) = self.terminal_target_size();
            self.terminal = Some(TerminalState::spawn(&root, cols, rows, palette));
        }
        self.log_output(LogKind::System, "Terminal restarted");
    }

    // ---------------------------------------------------------------------------------------------
    // Debugger
    // ---------------------------------------------------------------------------------------------

    pub fn start_run(&mut self, debug: bool) -> Task<Message> {
        let Some(buf) = self.buffers.active() else {
            self.notify(ToastKind::Info, "Open a Rune script first");
            return Task::none();
        };
        if !buf.is_rune() {
            self.notify(
                ToastKind::Warning,
                "Only Rune (.rn) scripts can be run or debugged",
            );
            return Task::none();
        }
        let id = buf.id;
        let title = buf.title.clone();
        let source = buf.text();
        let path = buf.path.clone();
        let key = self.breakpoint_path(id);
        let breakpoints = self.breakpoints.enabled_lines_for(&key);

        if self.debug.is_some() {
            self.stop_debug_session(false);
        }

        let handle = DebugEngineHandle::start(source, path, breakpoints, debug);
        self.debug = Some(handle);
        self.debug_buffer = Some(id);
        self.run_state = DebugState::Running;
        self.paused = None;
        self.debug_stream_buf.clear();
        self.panel_visible = true;
        self.panel_tab = PanelTab::DebugConsole;
        if debug {
            self.activity = ActivityView::RunDebug;
            self.sidebar_visible = true;
        }
        self.log_output(
            LogKind::System,
            format!("{} {}", if debug { "Debugging" } else { "Running" }, title),
        );
        self.log_debug(
            LogKind::Info,
            format!("── {} {} ──", if debug { "Debug" } else { "Run" }, title),
        );
        Task::none()
    }

    fn stop_debug_session(&mut self, notify_user: bool) {
        if let Some(engine) = self.debug.take() {
            engine.send(DebugCommand::Stop);
        }
        self.flush_debug_stream();
        let was_active = !matches!(self.run_state, DebugState::Idle);
        self.run_state = DebugState::Idle;
        self.paused = None;
        if was_active {
            self.log_debug(LogKind::System, "Debug session stopped.");
        }
        if notify_user {
            self.notify(ToastKind::Info, "Debugging stopped");
        }
    }

    fn send_debug_command(&mut self, command: DebugCommand) {
        match &command {
            DebugCommand::Continue => {
                if !matches!(self.run_state, DebugState::Paused { .. }) {
                    if matches!(self.run_state, DebugState::Idle) {
                        self.notify(ToastKind::Info, "Nothing is being debugged");
                    }
                    return;
                }
                self.paused = None;
                self.run_state = DebugState::Running;
            }
            DebugCommand::StepInto | DebugCommand::StepOver | DebugCommand::StepOut => {
                if !matches!(self.run_state, DebugState::Paused { .. }) {
                    self.notify(ToastKind::Info, "Pause on a breakpoint before stepping");
                    return;
                }
                self.paused = None;
                self.run_state = DebugState::Running;
            }
            DebugCommand::Stop => {
                self.stop_debug_session(true);
                return;
            }
            DebugCommand::UpdateBreakpoints(_) => {}
        }
        if let Some(engine) = &self.debug {
            engine.send(command);
        }
    }

    fn flush_debug_stream(&mut self) {
        if !self.debug_stream_buf.is_empty() {
            let text = std::mem::take(&mut self.debug_stream_buf);
            self.debug_lines.push(LogLine {
                kind: LogKind::Stdout,
                text,
            });
        }
    }

    fn push_debug_output(&mut self, text: &str) {
        self.debug_stream_buf.push_str(text);
        while let Some(pos) = self.debug_stream_buf.find('\n') {
            let line: String = self.debug_stream_buf.drain(..=pos).collect();
            let line = line.trim_end_matches(['\n', '\r']).to_string();
            self.debug_lines.push(LogLine {
                kind: LogKind::Stdout,
                text: line.clone(),
            });
            push_log(&mut self.output_lines, LogKind::Stdout, &line);
        }
    }

    fn handle_debug_event(&mut self, event: DebugEvent) {
        match event {
            DebugEvent::Output(text) => {
                self.push_debug_output(&text);
            }
            DebugEvent::Diagnostics(items) => {
                if let Some(id) = self.debug_buffer {
                    if self.buffers.active_id() == Some(id) {
                        self.diagnostics = items.clone();
                        self.diagnostics_buffer = Some(id);
                    }
                }
            }
            DebugEvent::Paused {
                path,
                line,
                col,
                frames,
                locals,
                hit_breakpoint,
            } => {
                self.flush_debug_stream();
                self.run_state = DebugState::Paused {
                    path: path.clone(),
                    line,
                    col,
                };
                if hit_breakpoint {
                    if let Some(id) = self.debug_buffer {
                        let key = self.breakpoint_path(id);
                        self.breakpoints.record_hit(&key, line);
                    }
                }
                let mut reason = if hit_breakpoint {
                    "Breakpoint hit".to_string()
                } else {
                    "Step".to_string()
                };
                if let Some(frame) = frames.first() {
                    reason.push_str(&format!(" in {}", frame.function));
                }
                self.log_debug(
                    LogKind::Info,
                    format!("⏸ Paused at line {line}:{col} — {reason}"),
                );
                self.log_output(
                    LogKind::Info,
                    format!("Paused at line {line}:{col} ({reason})"),
                );
                self.paused = Some(PausedState {
                    line,
                    col,
                    frames,
                    locals,
                });
                if self.debug_buffer == self.buffers.active_id() {
                    if let Some(id) = self.debug_buffer {
                        if let Some(buf) = self.buffers.find_by_id_mut(id) {
                            buf.move_cursor_to_line_col(line, col);
                        }
                    }
                    self.pending_editor_reveal = Some(line);
                }
                self.activity = ActivityView::RunDebug;
                self.sidebar_visible = true;
            }
            DebugEvent::Finished {
                return_value,
                elapsed_ms,
            } => {
                self.flush_debug_stream();
                self.run_state = DebugState::Idle;
                self.paused = None;
                self.debug = None;
                self.log_debug(
                    LogKind::Success,
                    format!("✓ Finished in {elapsed_ms} ms · returned {return_value}"),
                );
                self.log_output(
                    LogKind::Success,
                    format!("Finished in {elapsed_ms} ms · returned {return_value}"),
                );
                self.notify(ToastKind::Success, format!("Finished in {elapsed_ms} ms"));
            }
            DebugEvent::RuntimeError { message, frames } => {
                self.flush_debug_stream();
                self.run_state = DebugState::Idle;
                self.paused = None;
                self.debug = None;
                self.log_debug(LogKind::Stderr, "✕ Runtime / compile error");
                for line in message.lines() {
                    self.log_debug(LogKind::Stderr, line);
                    self.log_output(LogKind::Stderr, line);
                }
                for frame in frames.iter().skip(1) {
                    self.log_debug(
                        LogKind::System,
                        format!("    at {} ({}:{})", frame.function, frame.line, frame.col),
                    );
                }
                let first_line = message
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("Execution failed")
                    .to_string();
                self.notify(ToastKind::Error, first_line);
            }
            DebugEvent::Stopped => {
                self.flush_debug_stream();
                self.run_state = DebugState::Idle;
                self.paused = None;
                self.debug = None;
                self.log_debug(LogKind::System, "■ Execution stopped");
            }
        }
    }

    pub fn toggle_breakpoint(&mut self, path: PathBuf, line: usize) {
        self.breakpoints.toggle(&path, line);
        self.sync_breakpoints_for(&path);
    }

    pub fn toggle_breakpoint_enabled(&mut self, path: PathBuf, line: usize) {
        self.breakpoints.toggle_enabled(&path, line);
        self.sync_breakpoints_for(&path);
    }

    pub fn remove_breakpoint(&mut self, path: PathBuf, line: usize) {
        self.breakpoints.remove(&path, line);
        self.sync_breakpoints_for(&path);
    }

    pub fn clear_breakpoints(&mut self) {
        self.breakpoints.clear_all();
        if let Some(id) = self.debug_buffer {
            let key = self.breakpoint_path(id);
            let bps = self.breakpoints.enabled_lines_for(&key);
            if let Some(engine) = &self.debug {
                engine.send(DebugCommand::UpdateBreakpoints(bps));
            }
        }
    }

    fn sync_breakpoints_for(&mut self, path: &Path) {
        let Some(id) = self.debug_buffer else {
            return;
        };
        let key = self.breakpoint_path(id);
        if normalize_path(&key) != normalize_path(path) {
            return;
        }
        let bps = self.breakpoints.enabled_lines_for(&key);
        if let Some(engine) = &self.debug {
            engine.send(DebugCommand::UpdateBreakpoints(bps));
        }
    }

    fn toggle_breakpoint_at_cursor(&mut self) -> Task<Message> {
        let Some(buf) = self.buffers.active() else {
            self.notify(ToastKind::Info, "Open a Rune script first");
            return Task::none();
        };
        if !buf.is_rune() {
            self.notify(ToastKind::Warning, "Breakpoints are only supported in Rune scripts");
            return Task::none();
        }
        let (line, _) = buf.cursor_position();
        let path = self.breakpoint_path(buf.id);
        self.toggle_breakpoint(path, line);
        Task::none()
    }

    pub fn jump_to_location(&mut self, path: Option<PathBuf>, line: usize, col: usize) {
        if let Some(path) = path {
            if path.as_os_str().is_empty() || !path.exists() {
                // The buffer may be open but the file may have been moved; fall back to the
                // active / debug buffer when the on-disk path no longer exists.
                if self.buffers.find_by_path(&path).is_none() {
                    if let Some(id) = self.debug_buffer.or(self.buffers.active_id()) {
                        if let Some(buf) = self.buffers.find_by_id_mut(id) {
                            buf.move_cursor_to_line_col(line, col);
                        }
                        self.buffers.activate(id);
                        self.lint_buffer(id);
                        self.pending_editor_reveal = Some(line);
                    }
                    return;
                }
            }
            self.open_path(path, Some(line), Some(col));
            return;
        }
        let target = self.debug_buffer.or_else(|| self.buffers.active_id());
        if let Some(id) = target {
            if let Some(buf) = self.buffers.find_by_id_mut(id) {
                buf.move_cursor_to_line_col(line, col);
            }
            self.buffers.activate(id);
            self.lint_buffer(id);
            self.pending_editor_reveal = Some(line);
        }
    }

    /// Relative scroll offset that brings `line` (1-based) into an editor viewport
    /// positioned a few lines below the top edge.
    fn editor_reveal_ratio(&self, line: usize) -> f32 {
        let Some(buf) = self.buffers.active() else {
            return 0.0;
        };
        let line_count = buf.content.line_count().max(1) as f32;
        let content_height = line_count * EDITOR_LINE_HEIGHT + EDITOR_TOP_PAD * 2.0;
        let mut viewport = self.window_size.height
            - MENUBAR_HEIGHT
            - STATUSBAR_HEIGHT
            - TABSTRIP_HEIGHT
            - BREADCRUMB_HEIGHT;
        if self.panel_visible {
            viewport -= self.panel_height + SPLITTER_SIZE;
        }
        if self.find_open {
            viewport -= 44.0;
        }
        let range = content_height - viewport.max(80.0);
        if range <= 1.0 {
            return 0.0;
        }
        let target_top = (line.saturating_sub(1) as f32 - 3.5).max(0.0) * EDITOR_LINE_HEIGHT;
        (target_top / range).clamp(0.0, 1.0)
    }

    // ---------------------------------------------------------------------------------------------
    // Keyboard
    // ---------------------------------------------------------------------------------------------

    fn handle_key(&mut self, event: keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            repeat,
            ..
        } = event
        else {
            return Task::none();
        };

        let named = match &key {
            keyboard::Key::Named(named) => Some(*named),
            _ => None,
        };
        let ch = key.to_latin(physical_key).map(|c| c.to_ascii_lowercase());
        let command_mod = modifiers.command();

        // Prompt overlays grab navigation keys first.
        if self.prompt.is_some() {
            match named {
                Some(Named::Escape) => return Task::done(Message::PromptClosed),
                Some(Named::ArrowDown) => return Task::done(Message::PromptNext),
                Some(Named::ArrowUp) => return Task::done(Message::PromptPrev),
                // Enter is delivered through the prompt text_input's `on_submit`.
                _ => return Task::none(),
            }
        }

        if self.info_page.is_some() {
            if matches!(named, Some(Named::Escape) | Some(Named::Enter)) {
                self.info_page = None;
            }
            return Task::none();
        }

        if self.confirm_close.is_some() {
            match named {
                Some(Named::Escape) => self.confirm_close = None,
                Some(Named::Enter) => return Task::done(Message::ConfirmCloseSave),
                _ => {}
            }
            return Task::none();
        }

        if named == Some(Named::Escape) {
            if self.find_open {
                self.find_open = false;
            } else if self.open_menu.is_some() {
                self.open_menu = None;
            }
            return Task::none();
        }

        if repeat {
            return Task::none();
        }

        if let Some(named_key) = named {
            match named_key {
                Named::F1 => return self.open_prompt(PromptKind::CommandPalette),
                Named::F5 => {
                    if modifiers.shift() {
                        return Task::done(Message::StopDebug);
                    }
                    if modifiers.control() {
                        return self.start_run(false);
                    }
                    if matches!(self.run_state, DebugState::Paused { .. }) {
                        self.send_debug_command(DebugCommand::Continue);
                        return Task::none();
                    }
                    return self.start_run(true);
                }
                Named::F9 => return self.toggle_breakpoint_at_cursor(),
                Named::F10 => {
                    self.send_debug_command(DebugCommand::StepOver);
                    return Task::none();
                }
                Named::F11 => {
                    if modifiers.shift() {
                        self.send_debug_command(DebugCommand::StepOut);
                    } else {
                        self.send_debug_command(DebugCommand::StepInto);
                    }
                    return Task::none();
                }
                Named::Tab if command_mod => {
                    self.cycle_tab(!modifiers.shift());
                    return operation::focus(EDITOR_ID);
                }
                _ => {}
            }
        }

        if command_mod {
            match ch {
                Some('c') if !modifiers.shift() && self.panel_visible && self.panel_tab == PanelTab::Terminal => {
                    return operation::is_focused(TERMINAL_INPUT_ID).map(Message::TerminalInterrupt);
                }
                Some('s') => {
                    if modifiers.shift() {
                        return Task::done(Message::SaveAsDialog);
                    }
                    return Task::done(Message::SaveActive);
                }
                Some('n') => return Task::done(Message::MenuAction(Command::NewFile)),
                Some('o') => return Task::done(Message::OpenFileDialog),
                Some('w') => {
                    if let Some(id) = self.buffers.active_id() {
                        self.request_close_tab(id);
                    }
                    return Task::none();
                }
                Some('b') => {
                    self.sidebar_visible = !self.sidebar_visible;
                    return Task::none();
                }
                Some('j') => {
                    self.panel_visible = !self.panel_visible;
                    return Task::none();
                }
                Some('p') => {
                    let kind = if modifiers.shift() {
                        PromptKind::CommandPalette
                    } else {
                        PromptKind::QuickOpen
                    };
                    return self.open_prompt(kind);
                }
                Some('g') => return self.open_prompt(PromptKind::GoToLine),
                Some('f') => {
                    if modifiers.shift() {
                        self.activity = ActivityView::Search;
                        self.sidebar_visible = true;
                        return operation::focus(SEARCH_INPUT_ID);
                    }
                    return self.open_find(false);
                }
                Some('h') => return self.open_find(true),
                Some('e') if modifiers.shift() => {
                    self.activity = ActivityView::Explorer;
                    self.sidebar_visible = true;
                }
                Some('d') if modifiers.shift() => {
                    self.activity = ActivityView::RunDebug;
                    self.sidebar_visible = true;
                }
                Some('m') if modifiers.shift() => {
                    self.panel_visible = true;
                    self.panel_tab = PanelTab::Problems;
                }
                Some('`') => return self.toggle_terminal_panel(),
                _ => {}
            }
        }

        Task::none()
    }

    // ---------------------------------------------------------------------------------------------
    // Tick
    // ---------------------------------------------------------------------------------------------

    fn on_tick(&mut self) -> Task<Message> {
        let now = Instant::now();
        let mut tasks: Vec<Task<Message>> = Vec::new();

        if let Some(toast) = &self.toast {
            if now.duration_since(toast.born) > TOAST_LIFETIME {
                self.toast = None;
            }
        }

        // Debugger events
        let events = self
            .debug
            .as_ref()
            .map(|engine| engine.drain_events())
            .unwrap_or_default();
        for event in events {
            self.handle_debug_event(event);
        }

        // Terminal output & resize
        let visible = self.panel_visible;
        let mut terminal_updated = false;
        let (target_cols, target_rows) = self.terminal_target_size();
        if let Some(term) = self.terminal.as_mut() {
            if visible && term.session.is_some() && (term.cols != target_cols || term.rows != target_rows)
            {
                term.cols = target_cols;
                term.rows = target_rows;
                term.buffer.resize(target_cols as usize, target_rows as usize);
                if let Some(session) = &term.session {
                    session.resize(target_cols, target_rows);
                }
            }
            let output = term
                .session
                .as_ref()
                .map(|session| session.drain_output())
                .unwrap_or_default();
            if !output.is_empty() {
                term.buffer.feed(&output);
                terminal_updated = true;
            }
        }
        if terminal_updated && self.panel_visible && self.panel_tab == PanelTab::Terminal {
            tasks.push(operation::snap_to_end(TERMINAL_SCROLL_ID));
        }

        // Reveal jumped-to / paused lines by scrolling the editor viewport.
        if let Some(line) = self.pending_editor_reveal.take() {
            if self.buffers.active().is_some() {
                let ratio = self.editor_reveal_ratio(line);
                tasks.push(operation::snap_to(
                    EDITOR_SCROLL_ID,
                    operation::RelativeOffset { x: 0.0, y: ratio },
                ));
            }
        }

        // Keep the debug console and output log pinned to the newest line.
        if self.debug_lines.len() != self.seen_debug_lines {
            self.seen_debug_lines = self.debug_lines.len();
            if self.panel_visible && self.panel_tab == PanelTab::DebugConsole {
                tasks.push(operation::snap_to_end(DEBUG_CONSOLE_SCROLL_ID));
            }
        }
        if self.output_lines.len() != self.seen_output_lines {
            self.seen_output_lines = self.output_lines.len();
            if self.panel_visible && self.panel_tab == PanelTab::Output {
                tasks.push(operation::snap_to_end(OUTPUT_SCROLL_ID));
            }
        }

        // Debounced lint
        if let Some(due) = self.lint_due {
            if now.duration_since(due) >= LINT_DEBOUNCE {
                self.lint_due = None;
                self.lint_active();
            }
        }

        Task::batch(tasks)
    }

    // ---------------------------------------------------------------------------------------------
    // Update
    // ---------------------------------------------------------------------------------------------

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => self.on_tick(),
            Message::Key(event) => self.handle_key(event),
            Message::CursorMoved(position) => {
                if let Some(drag) = self.dragging {
                    match drag {
                        DragTarget::Sidebar => {
                            let max_width = (self.window_size.width * 0.45).max(220.0);
                            self.sidebar_width =
                                (position.x - ACTIVITY_WIDTH - SPLITTER_SIZE / 2.0)
                                    .clamp(180.0, max_width);
                        }
                        DragTarget::Panel => {
                            let max_height = (self.window_size.height * 0.72).max(160.0);
                            self.panel_height = (self.window_size.height
                                - STATUSBAR_HEIGHT
                                - position.y
                                - SPLITTER_SIZE / 2.0)
                                .clamp(90.0, max_height);
                        }
                    }
                }
                Task::none()
            }
            Message::MouseReleased => {
                self.dragging = None;
                Task::none()
            }
            Message::WindowResized(size) => {
                self.window_size = size;
                let max_sidebar = (size.width * 0.45).max(180.0);
                self.sidebar_width = self.sidebar_width.clamp(180.0, max_sidebar);
                let max_panel = (size.height * 0.72).max(90.0);
                self.panel_height = self.panel_height.clamp(90.0, max_panel);
                Task::none()
            }
            Message::ToggleMenu(kind) => {
                if self.open_menu == Some(kind) {
                    self.open_menu = None;
                } else {
                    self.prompt = None;
                    self.open_menu = Some(kind);
                }
                Task::none()
            }
            Message::CloseMenu => {
                self.open_menu = None;
                Task::none()
            }
            Message::MenuAction(command) => {
                self.open_menu = None;
                actions::execute(self, command)
            }
            Message::ActivitySelected(view) => {
                if self.sidebar_visible && self.activity == view {
                    self.sidebar_visible = false;
                    Task::none()
                } else {
                    self.activity = view;
                    self.sidebar_visible = true;
                    if view == ActivityView::Search {
                        operation::focus(SEARCH_INPUT_ID)
                    } else {
                        Task::none()
                    }
                }
            }
            Message::PanelTabSelected(tab) => {
                self.panel_tab = tab;
                if tab == PanelTab::Terminal {
                    self.ensure_terminal();
                }
                Task::none()
            }
            Message::ClosePanel => {
                self.panel_visible = false;
                Task::none()
            }
            Message::StartDragSidebar => {
                self.dragging = Some(DragTarget::Sidebar);
                Task::none()
            }
            Message::StartDragPanel => {
                self.dragging = Some(DragTarget::Panel);
                Task::none()
            }

            Message::TreeToggle(path) => {
                self.workspace.toggle_dir(&path);
                Task::none()
            }
            Message::TreeOpenFile(path) => {
                self.open_path(path, None, None);
                Task::none()
            }
            Message::RefreshWorkspace => {
                self.workspace.refresh();
                self.all_files = self.workspace.all_files();
                if !self.search_query.trim().is_empty() {
                    self.search_hits = self.workspace.search_text(&self.search_query, 100);
                }
                self.notify(ToastKind::Info, "Workspace refreshed");
                Task::none()
            }
            Message::CollapseAll => {
                self.workspace.collapse_all();
                Task::none()
            }
            Message::OpenFolderDialog => {
                let picked = rfd::FileDialog::new()
                    .set_title("Open Folder")
                    .set_directory(&self.workspace.root)
                    .pick_folder();
                Task::done(Message::OpenFolderPicked(picked))
            }
            Message::OpenFolderPicked(Some(root)) => {
                self.apply_open_folder(root);
                Task::none()
            }
            Message::OpenFolderPicked(None) => Task::none(),
            Message::OpenFileDialog => {
                let picked = rfd::FileDialog::new()
                    .set_title("Open File")
                    .set_directory(&self.workspace.root)
                    .add_filter("Rune scripts", &["rn"])
                    .add_filter("All files", &["*"])
                    .pick_file();
                Task::done(Message::OpenFilePicked(picked))
            }
            Message::OpenFilePicked(Some(path)) => {
                self.apply_open_file(path);
                Task::none()
            }
            Message::OpenFilePicked(None) => Task::none(),

            Message::TabSelected(id) => {
                self.select_tab(id);
                operation::focus(EDITOR_ID)
            }
            Message::RequestCloseTab(id) => {
                self.request_close_tab(id);
                Task::none()
            }
            Message::ConfirmCloseSave => {
                let Some(id) = self.confirm_close.take() else {
                    return Task::none();
                };
                let has_path = self
                    .buffers
                    .find_by_id(id)
                    .map(|b| b.path.is_some())
                    .unwrap_or(false);
                if has_path {
                    self.close_after_save = None;
                    if let Some(buf) = self.buffers.find_by_id_mut(id) {
                        let saved = buf.save().map_err(|e| e.to_string());
                        match saved {
                            Ok(_) => {
                                self.workspace.refresh();
                                self.all_files = self.workspace.all_files();
                                self.log_output(LogKind::Success, "Saved changes before closing");
                                self.close_buffer_now(id);
                            }
                            Err(err) => {
                                self.confirm_close = Some(id);
                                self.notify(ToastKind::Error, format!("Save failed: {err}"));
                            }
                        }
                    }
                    Task::none()
                } else {
                    self.buffers.activate(id);
                    self.close_after_save = Some(id);
                    self.save_as_dialog()
                }
            }
            Message::ConfirmCloseDiscard => {
                if let Some(id) = self.confirm_close.take() {
                    self.close_buffer_now(id);
                }
                Task::none()
            }
            Message::ConfirmCloseCancel => {
                self.confirm_close = None;
                self.close_after_save = None;
                Task::none()
            }
            Message::EditorAction(action) => {
                let is_edit = action.is_edit();
                if let Some(buf) = self.buffers.active_mut() {
                    buf.content.perform(action);
                    if is_edit {
                        buf.dirty = true;
                        buf.refresh_symbols();
                    }
                }
                if is_edit {
                    self.find_status = None;
                    self.lint_due = Some(Instant::now());
                }
                Task::none()
            }
            Message::SaveActive => self.save_active(),
            Message::SaveAsDialog => self.save_as_dialog(),
            Message::SaveAsPicked(Some(path)) => {
                let pending_close = self.close_after_save.take();
                let target = pending_close.or_else(|| self.buffers.active_id());
                if let Some(id) = target {
                    self.apply_save_as(path, id);
                    if pending_close == Some(id) {
                        self.close_buffer_now(id);
                    }
                }
                Task::none()
            }
            Message::SaveAsPicked(None) => {
                self.close_after_save = None;
                Task::none()
            }

            Message::FindQueryChanged(query) => {
                self.find_query = query;
                self.find_status = None;
                Task::none()
            }
            Message::ReplaceQueryChanged(query) => {
                self.replace_query = query;
                Task::none()
            }
            Message::FindNext => self.find_in_buffer(true),
            Message::FindPrev => self.find_in_buffer(false),
            Message::ReplaceAll => self.replace_all(),
            Message::CloseFind => {
                self.find_open = false;
                operation::focus(EDITOR_ID)
            }

            Message::SearchQueryChanged(query) => {
                self.search_query = query;
                self.activity = ActivityView::Search;
                self.sidebar_visible = true;
                self.search_hits = self.workspace.search_text(&self.search_query, 100);
                Task::none()
            }

            Message::PromptQueryChanged(query) => {
                if let Some(prompt) = self.prompt.as_mut() {
                    prompt.query = query;
                    prompt.selected = 0;
                }
                Task::none()
            }
            Message::PromptSubmit => self.submit_prompt(None),
            Message::PromptClosed => self.close_prompt(),
            Message::PromptPrev => {
                self.move_prompt_selection(-1);
                Task::none()
            }
            Message::PromptNext => {
                self.move_prompt_selection(1);
                Task::none()
            }
            Message::PromptClicked(index) => self.submit_prompt(Some(index)),

            Message::TerminalInputChanged(input) => {
                self.terminal_input = input;
                Task::none()
            }
            Message::TerminalSubmit => self.terminal_submit(),
            Message::TerminalInterrupt(focused) => {
                if focused {
                    if let Some(term) = self.terminal.as_mut() {
                        if let Some(session) = term.session.as_mut() {
                            session.send_ctrl_c();
                        }
                    }
                }
                Task::none()
            }
            Message::TerminalClear => {
                if let Some(term) = self.terminal.as_mut() {
                    term.buffer.clear();
                }
                Task::none()
            }
            Message::TerminalRestart => {
                self.terminal_restart();
                operation::focus(TERMINAL_INPUT_ID)
            }

            Message::RunScript => self.start_run(false),
            Message::DebugScript => self.start_run(true),
            Message::DebugCommand(command) => {
                self.send_debug_command(command);
                Task::none()
            }
            Message::StopDebug => {
                self.stop_debug_session(true);
                Task::none()
            }
            Message::ToggleBreakpoint(path, line) => {
                self.toggle_breakpoint(path, line);
                Task::none()
            }
            Message::ToggleBreakpointEnabled(path, line) => {
                self.toggle_breakpoint_enabled(path, line);
                Task::none()
            }
            Message::RemoveBreakpoint(path, line) => {
                self.remove_breakpoint(path, line);
                Task::none()
            }
            Message::ClearBreakpoints => {
                self.clear_breakpoints();
                Task::none()
            }
            Message::JumpToLocation(path, line, col) => {
                self.jump_to_location(path, line, col);
                operation::focus(EDITOR_ID)
            }

            Message::ClearOutput => {
                self.output_lines.clear();
                Task::none()
            }
            Message::ClearDebugConsole => {
                self.debug_lines.clear();
                self.debug_stream_buf.clear();
                Task::none()
            }
            Message::ToastDismiss => {
                self.toast = None;
                Task::none()
            }
            Message::OpenRecent(path) => {
                self.open_path(path, None, None);
                Task::none()
            }
            Message::ToggleTheme => {
                self.theme = self.theme.next();
                let name = self.theme.name();
                self.notify(ToastKind::Info, format!("Color theme: {name}"));
                self.log_output(LogKind::Info, format!("Color theme changed to {name}"));
                Task::none()
            }
            Message::CloseInfo => {
                self.info_page = None;
                Task::none()
            }
        }
    }

    pub fn view(&self) -> iced::Element<'_, Message> {
        layout::view(self)
    }
}

fn push_log(lines: &mut Vec<LogLine>, kind: LogKind, text: &str) {
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r');
        lines.push(LogLine {
            kind,
            text: line.to_string(),
        });
    }
    if lines.len() > 3000 {
        let overflow = lines.len() - 3000;
        lines.drain(..overflow);
    }
}

pub fn normalize_path(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn global_event(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard_event) => Some(Message::Key(keyboard_event)),
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
            Some(Message::CursorMoved(position))
        }
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Some(Message::MouseReleased)
        }
        iced::Event::Window(window::Event::Resized(size)) => Some(Message::WindowResized(size)),
        _ => None,
    }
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
            "rune-studio-app-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("examples")).unwrap();
        fs::write(
            root.join("examples/hello.rn"),
            "fn fibonacci(n) {\n    if n <= 1 {\n        return n;\n    }\n    n\n}\n\npub fn main() {\n    println(fibonacci(10));\n}\n",
        )
        .unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        fs::write(
            root.join("README.md"),
            "# Rune Studio\nworkspace search token\n",
        )
        .unwrap();
        root
    }

    fn open_temp(label: &str) -> (PathBuf, App) {
        let root = temp_workspace(label);
        let app = App::for_test(root.clone());
        (root, app)
    }

    #[test]
    fn startup_loads_example_and_menus_control_overlays() {
        let (root, mut app) = open_temp("startup");
        let active = app.buffers.active().expect("example opened");
        assert_eq!(active.title, "hello.rn");
        assert_eq!(active.language, "rn");
        assert_eq!(app.buffers.buffers().len(), 1);
        assert_eq!(app.workspace.root, root);
        assert!(app.diagnostics.is_empty());
        assert_eq!(app.title(), "hello.rn — Rune Studio");
        assert_eq!(app.activity, ActivityView::Explorer);
        assert!(app.sidebar_visible);

        let _ = app.update(Message::ToggleMenu(MenuKind::View));
        assert_eq!(app.open_menu, Some(MenuKind::View));
        let _ = app.update(Message::ToggleMenu(MenuKind::View));
        assert_eq!(app.open_menu, None);

        let _ = app.update(Message::ToggleMenu(MenuKind::Help));
        let _ = app.update(Message::MenuAction(Command::ShowShortcuts));
        assert!(app.open_menu.is_none());
        assert_eq!(app.info_page, Some(InfoPage::Shortcuts));
        let _ = app.update(Message::CloseInfo);
        assert_eq!(app.info_page, None);

        let _ = app.update(Message::MenuAction(Command::ShowAbout));
        assert_eq!(app.info_page, Some(InfoPage::About));
        let _ = app.update(Message::CloseInfo);
        assert_eq!(app.info_page, None);

        // Menu check marks follow sidebar/panel visibility.
        assert!(actions::is_checked(&app, Command::ToggleSidebar));
        let _ = app.update(Message::MenuAction(Command::ToggleSidebar));
        assert!(!app.sidebar_visible);
        assert!(!actions::is_checked(&app, Command::ToggleSidebar));
        let _ = app.update(Message::MenuAction(Command::ToggleSidebar));
        assert!(app.sidebar_visible);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn command_palette_filters_and_switches_theme() {
        let (root, mut app) = open_temp("palette");
        assert_eq!(app.theme.name(), "Obsidian Dark");

        let _ = app.update(Message::MenuAction(Command::CommandPalette));
        assert_eq!(
            app.prompt.as_ref().map(|p| p.kind),
            Some(PromptKind::CommandPalette)
        );
        let _ = app.update(Message::PromptQueryChanged("theme".into()));
        let entries = actions::prompt_entries(&app, app.prompt.as_ref().unwrap());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title(), "Toggle Color Theme");

        let _ = app.update(Message::PromptSubmit);
        assert!(app.prompt.is_none());
        // The palette returns a Task::done(ToggleTheme); apply it like the runtime does.
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.theme.name(), "Tokyo Night");
        assert_eq!(app.toast.as_ref().map(|t| t.kind), Some(ToastKind::Info));

        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.theme.name(), "One Light");
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.theme.name(), "Obsidian Dark");

        // Empty palette lists every command; unknown query lists none.
        let _ = app.update(Message::MenuAction(Command::CommandPalette));
        let all = actions::prompt_entries(&app, app.prompt.as_ref().unwrap());
        assert_eq!(all.len(), Command::ALL.len());
        let _ = app.update(Message::PromptQueryChanged("zzzz".into()));
        assert!(actions::prompt_entries(&app, app.prompt.as_ref().unwrap()).is_empty());
        let _ = app.update(Message::PromptClosed);
        assert!(app.prompt.is_none());

        // Commands that are only available for Rune buffers / paused debug
        // sessions are gated in the menu.
        assert!(actions::is_enabled(&app, Command::RunScript));
        assert!(!actions::is_enabled(&app, Command::Continue));
        assert!(!actions::is_enabled(&app, Command::SaveAll));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn quick_open_switches_tabs_and_go_to_line_moves_cursor() {
        let (root, mut app) = open_temp("prompts");

        let _ = app.update(Message::MenuAction(Command::QuickOpen));
        let _ = app.update(Message::PromptQueryChanged("main".into()));
        let entries = actions::prompt_entries(&app, app.prompt.as_ref().unwrap());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title(), "main.rs");
        let _ = app.update(Message::PromptSubmit);
        assert!(app.prompt.is_none());
        assert_eq!(app.buffers.active().unwrap().title, "main.rs");
        assert_eq!(app.buffers.buffers().len(), 2);

        // Re-opening an already open file reuses its tab.
        let _ = app.update(Message::MenuAction(Command::QuickOpen));
        let _ = app.update(Message::PromptQueryChanged("hello".into()));
        let _ = app.update(Message::PromptSubmit);
        assert_eq!(app.buffers.active().unwrap().title, "hello.rn");
        assert_eq!(app.buffers.buffers().len(), 2);

        let _ = app.update(Message::MenuAction(Command::GoToLine));
        let _ = app.update(Message::PromptQueryChanged("9".into()));
        let entries = actions::prompt_entries(&app, app.prompt.as_ref().unwrap());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title(), "Go to line 9");
        let _ = app.update(Message::PromptSubmit);
        assert!(app.prompt.is_none());
        assert_eq!(app.buffers.active().unwrap().cursor_position(), (9, 1));
        assert_eq!(app.pending_editor_reveal, Some(9));

        // Non-numeric input produces no go-to-line entry.
        let _ = app.update(Message::MenuAction(Command::GoToLine));
        let _ = app.update(Message::PromptQueryChanged("abc".into()));
        assert!(actions::prompt_entries(&app, app.prompt.as_ref().unwrap()).is_empty());
        let _ = app.update(Message::PromptClosed);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn find_steps_through_matches_and_replace_updates_buffer() {
        let (root, mut app) = open_temp("find");
        let _ = app.open_find(false);
        assert!(app.find_open);
        assert_eq!(
            app.find_status, None
        );

        let _ = app.update(Message::FindQueryChanged("fibonacci".into()));
        let _ = app.update(Message::FindNext);
        assert_eq!(app.find_status, Some((1, 2)));
        assert_eq!(app.buffers.active().unwrap().cursor_position().0, 1);
        assert_eq!(app.pending_editor_reveal, Some(1));

        let _ = app.update(Message::FindNext);
        assert_eq!(app.find_status, Some((2, 2)));
        assert_eq!(app.buffers.active().unwrap().cursor_position().0, 9);

        let _ = app.update(Message::FindNext);
        assert_eq!(app.find_status, Some((1, 2)));
        let _ = app.update(Message::FindPrev);
        assert_eq!(app.find_status, Some((2, 2)));
        assert_eq!(app.buffers.active().unwrap().cursor_position().0, 9);

        let _ = app.update(Message::CloseFind);
        assert!(!app.find_open);

        // Missing query reports "no results" instead of moving the cursor.
        let _ = app.update(Message::FindQueryChanged("no_such_symbol".into()));
        let _ = app.update(Message::FindNext);
        assert_eq!(app.find_status, Some((0, 0)));

        // New untitled buffer, then replace all.
        let _ = app.update(Message::MenuAction(Command::NewFile));
        assert_eq!(app.buffers.active().unwrap().title, "untitled_1.rn");
        let _ = app.update(Message::FindQueryChanged("Hello".into()));
        let _ = app.update(Message::ReplaceQueryChanged("Greetings".into()));
        let _ = app.update(Message::ReplaceAll);
        let active = app.buffers.active().unwrap();
        assert!(active.text().contains("Greetings from new Rune script!"));
        assert!(active.dirty);
        assert_eq!(app.toast.as_ref().map(|t| t.kind), Some(ToastKind::Success));
        assert!(actions::is_enabled(&app, Command::SaveAll));

        // Replacing an unmatched query leaves the buffer untouched.
        let _ = app.update(Message::FindQueryChanged("absent".into()));
        let _ = app.update(Message::ReplaceAll);
        assert!(app.buffers.active().unwrap().text().contains("Greetings"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn workspace_search_activity_toggles_and_jump_opens_file() {
        let (root, mut app) = open_temp("search");

        let _ = app.update(Message::ActivitySelected(ActivityView::Search));
        assert_eq!(app.activity, ActivityView::Search);
        assert!(app.sidebar_visible);

        let _ = app.update(Message::SearchQueryChanged("search token".into()));
        let hit = app
            .search_hits
            .iter()
            .find(|h| h.relative == "README.md")
            .expect("README hit");
        assert_eq!(hit.line, 2);

        let _ = app.update(Message::JumpToLocation(
            Some(root.join("README.md")),
            2,
            1,
        ));
        let active = app.buffers.active().unwrap();
        assert_eq!(active.title, "README.md");
        assert_eq!(active.cursor_position(), (2, 1));
        assert!(!active.is_rune());
        assert_eq!(app.pending_editor_reveal, Some(2));

        // Non-Rune files cannot run or be debugged.
        assert!(!actions::is_enabled(&app, Command::RunScript));
        assert!(!actions::is_enabled(&app, Command::ToggleBreakpoint));

        // Selecting the already-active activity collapses the sidebar.
        let _ = app.update(Message::ActivitySelected(ActivityView::Search));
        assert!(!app.sidebar_visible);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn breakpoints_and_dirty_close_guard() {
        let (root, mut app) = open_temp("guard");
        let id = app.buffers.active_id().unwrap();
        assert_eq!(app.buffers.active().unwrap().cursor_position(), (1, 1));

        let _ = app.update(Message::MenuAction(Command::ToggleBreakpoint));
        let bp_path = app.breakpoint_path(id);
        assert_eq!(
            app.breakpoints.enabled_lines_for(&bp_path),
            HashSet::from([1])
        );
        assert!(actions::is_enabled(&app, Command::ClearBreakpoints));
        let _ = app.update(Message::ClearBreakpoints);
        assert!(app.breakpoints.all().is_empty());
        assert!(!actions::is_enabled(&app, Command::ClearBreakpoints));

        // Dirty buffers prompt before closing and respect each choice.
        app.buffers.active_mut().unwrap().dirty = true;
        assert_eq!(app.title(), "● hello.rn — Rune Studio");
        let _ = app.update(Message::RequestCloseTab(id));
        assert_eq!(app.confirm_close, Some(id));
        let _ = app.update(Message::ConfirmCloseCancel);
        assert_eq!(app.confirm_close, None);
        assert!(app.buffers.find_by_id(id).is_some());

        // Saving clears the dirty marker (and the title dot).
        let _ = app.update(Message::SaveActive);
        assert!(!app.buffers.find_by_id(id).unwrap().dirty);
        assert_eq!(app.title(), "hello.rn — Rune Studio");
        assert_eq!(app.toast.as_ref().map(|t| t.kind), Some(ToastKind::Success));

        // A clean buffer closes immediately; a dirty one can be discarded.
        let _ = app.update(Message::RequestCloseTab(id));
        assert_eq!(app.confirm_close, None);
        assert!(app.buffers.find_by_id(id).is_none());
        assert!(app.buffers.active().is_none());

        let new_id = app.buffers.new_untitled();
        let _ = app.update(Message::RequestCloseTab(new_id));
        assert_eq!(app.confirm_close, Some(new_id));
        let _ = app.update(Message::ConfirmCloseDiscard);
        assert!(app.buffers.find_by_id(new_id).is_none());
        assert!(app.buffers.active().is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}
