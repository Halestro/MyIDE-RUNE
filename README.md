# Rune Studio

A VS Code / JetBrains-inspired IDE for the [Rune](https://rune-rs.github.io/) scripting language, built entirely in Rust with [iced](https://iced.rs/) 0.14. It bundles an editor, file explorer, workspace search, an interactive PTY terminal, and a real Rune debugger with breakpoints, stepping, call stacks, and local variables.

![Rust](https://img.shields.io/badge/Rust-2024-orange) ![iced](https://img.shields.io/badge/iced-0.14-blue) ![rune](https://img.shields.io/badge/rune-0.14-purple)

## Features

- **Editor**
  - Tabbed editor with dirty markers, breadcrumbs, line numbers, active-line highlight, and Rune syntax highlighting.
  - Auto-indent, bracket/quote wrapping, smart Enter, undo/redo, clipboard shortcuts, and multi-line text editing.
  - Gutter markers for breakpoints, compile/runtime error lines, and the paused debug line.
  - Find bar (`Ctrl+F`) and Replace (`Ctrl+H`) with match counter, next/previous, and replace all.
  - Go to Line (`Ctrl+G`), Quick Open (`Ctrl+P`), and command palette (`Ctrl+Shift+P` / `F1`).
  - Unsaved-changes guard when closing tabs, plus Save As (`Ctrl+Shift+S`) and Save All.
- **Explorer & Workspace**
  - Lazy directory tree with file-type icons, expand/collapse, and refresh.
  - Open Editors list and an Outline view of functions, structs, impls, and constants with click-to-jump.
  - Workspace-wide search (`Ctrl+Shift+F`) with ranked results; click a hit to jump straight to the line.
- **Run & Debug (Rune VM)**
  - Run scripts with the Rune VM and see stdout/stderr, return value, timing, and diagnostics.
  - Debug mode with line breakpoints (toggle with `F9` or by clicking the gutter), conditional enable/disable, and hit counts.
  - Pause/continue (`F5`), step over (`F10`), step into (`F11`), step out (`Shift+F11`), stop (`Shift+F5`), and `Ctrl+F5` to run without debugging.
  - Live call stack and local variable inspector.
  - Debug Console stream with stdout, pause reasons, runtime errors with stack traces, and completion summaries.
  - Editor auto-scrolls to the paused line and updates the cursor position.
- **Integrated Terminal**
  - Real PTY-backed shell (`portable-pty` + `vte`) running in the workspace directory.
  - ANSI color and control-sequence support, resize handling, scrollback, clear, and restart.
  - Command input line with history traversal; `Ctrl+C` interrupts a running foreground command while the terminal input is focused.
- **UI / UX**
  - Three themes: **Obsidian Dark**, **Tokyo Night**, and **One Light** (cycle from the activity bar or command palette).
  - Custom menu bar (File, Edit, View, Run, Help) with context-aware enabled/disabled commands.
  - Draggable sidebar and bottom panel splitters, collapsible panels (`Ctrl+B`, `Ctrl+J`, ``Ctrl+` ``).
  - Problems panel with live compile linting, Output log, toast notifications, and status bar showing cursor position, language, encoding, and debug state.
  - Keyboard Shortcuts and About overlays, plus a Welcome page with quick actions and recent workspace context.

## Getting Started

### Prerequisites

- A recent Rust toolchain (edition 2024, Rust 1.85+)
- Linux desktop environment with X11/Wayland for the GUI (the PTY terminal uses a Unix shell such as `bash`)

### Build & Run

```bash
cargo run --release
```

The app opens with the repository as the workspace and loads `examples/hello.rn`. Press **Run** (`Ctrl+F5`) to execute it or **Debug** (`F5`) to start debugging.

### Try the Debugger

1. Open `examples/breakpoints.rn` from the Explorer.
2. Click the gutter next to line 8, 15, or 24 to set a breakpoint.
3. Click **Debug** (`F5`). Execution pauses at the breakpoint, the editor scrolls to the line, and the sidebar shows the call stack and variables.
4. Use `F10` (Step Over), `F11` (Step Into), `Shift+F11` (Step Out), and `F5` (Continue) to move through the program.

## Keyboard Shortcuts

| Action | Shortcut |
| --- | --- |
| Command palette | `F1` / `Ctrl+Shift+P` |
| Quick open file | `Ctrl+P` |
| Go to line | `Ctrl+G` |
| Find / Replace | `Ctrl+F` / `Ctrl+H` |
| Workspace search | `Ctrl+Shift+F` |
| New file | `Ctrl+N` |
| Open file | `Ctrl+O` |
| Save / Save As | `Ctrl+S` / `Ctrl+Shift+S` |
| Close tab | `Ctrl+W` |
| Previous / next tab | `Ctrl+Shift+Tab` / `Ctrl+Tab` |
| Toggle sidebar | `Ctrl+B` |
| Toggle bottom panel | `Ctrl+J` |
| Toggle terminal | ``Ctrl+` `` |
| Show Explorer | `Ctrl+Shift+E` |
| Show Run & Debug | `Ctrl+Shift+D` |
| Show Problems | `Ctrl+Shift+M` |
| Run without debugging | `Ctrl+F5` |
| Debug script / Continue | `F5` |
| Stop debugging | `Shift+F5` |
| Toggle breakpoint | `F9` |
| Step over | `F10` |
| Step into / Step out | `F11` / `Shift+F11` |
| Escape (close menus, prompts, overlays) | `Esc` |

## Project Structure

```
src/
├── main.rs                 # iced application entry point and window setup
├── app/
│   ├── mod.rs              # App state, Message enum, update loop, keyboard, ticks, debug events
│   ├── actions.rs          # Command registry, menus, prompts, command execution and enablement
│   ├── layout.rs           # Full UI view: menu bar, sidebar, tabs, editor frame, panels, overlays
│   ├── panels.rs           # Welcome page, terminal, problems, debug console, and output views
│   ├── icons.rs            # Inline SVG icon set
│   └── theme.rs            # Color themes and widget styles
├── editor/
│   ├── mod.rs              # Editor module
│   ├── gutter.rs           # Line-number gutter rendering (breakpoints, errors, paused line)
│   └── highlight.rs        # Rune syntax highlighting helpers
├── workspace/
│   ├── mod.rs
│   ├── buffers.rs          # Open document buffers, symbols/outline, save, search/replace selection
│   └── tree.rs             # Workspace directory tree and file search
├── debugger/
│   ├── mod.rs
│   ├── engine.rs           # Rune VM run/debug engine (threaded), stepping, events, tests
│   ├── breakpoints.rs      # Breakpoint store with hit counts
│   └── frames.rs           # Call stack and local variable capture
└── terminal/
    ├── mod.rs
    ├── pty.rs              # PTY session management (portable-pty)
    └── ansi.rs             # ANSI terminal screen buffer and escape-sequence parser (vte)
```

### Architecture Notes

- **Elm-style iced application**: `App` owns all state; UI interactions produce `Message` values handled in `App::update`. Long-running work (VM execution, PTY I/O) runs on background threads and is drained into the UI on a 40 ms tick subscription.
- **Debug engine**: A worker thread compiles the source with Rune, installs a VM execution hook, and steps through instructions while consulting the breakpoint store. When it pauses it snapshots the call stack and local slots and sends a `DebugEvent` to the UI. Commands (continue, step over/into/out, stop, update breakpoints) are sent back over a channel, so breakpoints can be changed while paused.
- **Terminal**: The PTY master is read on a background thread and its bytes are fed to a `vte`-based `TerminalBuffer` that tracks styled spans, cursor position, and scrollback. The UI renders the visible tail of the buffer and scrolls to the end as new output arrives.
- **Global shortcuts**: A single `event::listen_with` subscription captures key presses so shortcuts work regardless of which widget has focus, while text inputs handle their own character input and submit events.

## Testing

```bash
cargo test
```

The test suite covers 33 cases across the app and its subsystems:

- Rune engine: compile checking, run mode output/return value, runtime error reporting, breakpoint pause and step-over, stop while paused, and live breakpoint updates while paused.
- Terminal: PTY command execution and output streaming; ANSI color/control-sequence parsing and prompt rendering.
- Workspace: directory tree expansion/collapse/reveal, ignored and hidden directory filtering, ranked workspace search; buffer symbol extraction, find/replace, cursor navigation, save/save-as, and tab lifecycle; breakpoint toggling, normalization, hit counts, and migration after Save As.
- Application (headless state tests): startup loading, menu/overlay control, command palette filtering and theme cycling, Quick Open and Go to Line prompts, Find/Replace stepping and wrapping, workspace search jumps, Rune-only breakpoint enablement, and the unsaved-close guard.

## Known Limitations

- Rune diagnostics come from compiling and running scripts; there is no full LSP-style completion/hover engine.
- The debugger pauses at Rune bytecode instruction boundaries mapped to source lines, so some lines with no executable bytecode are skipped while stepping.
- File icons are a lightweight built-in set rather than full VS Code icon themes.
- Workspace search caps displayed results at 100 matches.

## License

This project is provided as-is for educational and personal use.
