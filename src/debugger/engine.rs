use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use rune::alloc::clone::TryClone;
use rune::ast::Spanned;
use rune::compile::Options;
use rune::diagnostics::{Diagnostic, FatalDiagnosticKind};
use rune::modules::capture_io::{self, CaptureIo};
use rune::termcolor::Buffer;
use rune::{Context, Diagnostics, Source, Sources, Vm};

use crate::debugger::frames::{capture_frames, capture_locals, format_value, ip_to_line_col};
use crate::debugger::{LocalSlot, StackFrameInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct DiagnosticItem {
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub path: Option<PathBuf>,
    pub line: usize, // 1-indexed
    pub col: usize,  // 1-indexed
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebugState {
    Idle,
    Running,
    Paused {
        path: Option<PathBuf>,
        line: usize,
        col: usize,
    },
}

#[derive(Debug, Clone)]
pub enum DebugCommand {
    Continue,
    StepOver,
    StepInto,
    StepOut,
    Stop,
    UpdateBreakpoints(HashSet<usize>),
}

#[derive(Debug, Clone)]
pub enum DebugEvent {
    Output(String),
    Diagnostics(Vec<DiagnosticItem>),
    Paused {
        path: Option<PathBuf>,
        line: usize,
        col: usize,
        frames: Vec<StackFrameInfo>,
        locals: Vec<LocalSlot>,
        hit_breakpoint: bool,
    },
    Finished {
        return_value: String,
        elapsed_ms: u128,
    },
    RuntimeError {
        message: String,
        frames: Vec<StackFrameInfo>,
    },
    Stopped,
}

pub struct DebugEngineHandle {
    cmd_tx: Sender<DebugCommand>,
    evt_rx: Receiver<DebugEvent>,
}

impl DebugEngineHandle {
    pub fn start(
        source_text: String,
        script_path: Option<PathBuf>,
        breakpoints: HashSet<usize>,
        debug_mode: bool,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();

        thread::spawn(move || {
            run_session(source_text, script_path, breakpoints, debug_mode, cmd_rx, evt_tx);
        });

        Self { cmd_tx, evt_rx }
    }

    pub fn send(&self, cmd: DebugCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn drain_events(&self) -> Vec<DebugEvent> {
        let mut events = Vec::new();
        while let Ok(evt) = self.evt_rx.try_recv() {
            events.push(evt);
        }
        events
    }
}

/// Compile-check a Rune buffer without executing it, returning structured diagnostics.
pub fn compile_check_rune(source_text: &str, script_path: Option<PathBuf>) -> Vec<DiagnosticItem> {
    let io = CaptureIo::new();
    let Ok(context) = build_context(&io) else {
        return Vec::new();
    };
    let name = script_path
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("buffer.rn");

    let Ok(source) = Source::memory(source_text) else {
        return Vec::new();
    };
    let Ok(source_copy) = source.try_clone() else {
        return Vec::new();
    };
    let mut sources = Sources::new();
    if sources.insert(source_copy).is_err() {
        return Vec::new();
    }
    let mut diagnostics = Diagnostics::new();
    let mut options = Options::default();
    options.debug_info(true);

    let _ = rune::prepare(&mut sources)
        .with_context(&context)
        .with_diagnostics(&mut diagnostics)
        .with_options(&options)
        .build();

    let _ = name;
    extract_diagnostics(&diagnostics, &sources, &source, script_path.as_ref())
}

fn build_context(io: &CaptureIo) -> Result<Context, rune::ContextError> {
    // `with_config(false)` installs the standard library without the default
    // `std::io` print functions so the capture hooks can define them instead.
    let mut context = Context::with_config(false)?;
    context.install(capture_io::module(io)?)?;
    Ok(context)
}

fn extract_diagnostics(
    diagnostics: &Diagnostics,
    sources: &Sources,
    source: &Source,
    script_path: Option<&PathBuf>,
) -> Vec<DiagnosticItem> {
    let mut items = Vec::new();
    for diag in diagnostics.diagnostics() {
        match diag {
            Diagnostic::Fatal(fatal) => {
                let (line, col) = match fatal.kind() {
                    FatalDiagnosticKind::CompileError(err) => {
                        let (l, c) = source.pos_to_utf8_linecol(err.span().start.into_usize());
                        (l + 1, c + 1)
                    }
                    _ => (1, 1),
                };
                items.push(DiagnosticItem {
                    severity: DiagnosticSeverity::Error,
                    message: fatal.kind().to_string(),
                    path: script_path.cloned(),
                    line,
                    col,
                });
            }
            Diagnostic::Warning(warn) => {
                items.push(DiagnosticItem {
                    severity: DiagnosticSeverity::Warning,
                    message: format!("{warn:?}"),
                    path: script_path.cloned(),
                    line: 1,
                    col: 1,
                });
            }
            Diagnostic::RuntimeWarning(warn) => {
                items.push(DiagnosticItem {
                    severity: DiagnosticSeverity::Warning,
                    message: format!("{warn:?}"),
                    path: script_path.cloned(),
                    line: 1,
                    col: 1,
                });
            }
            _ => {}
        }
    }

    // If diagnostics has rich formatted output via emit and we only got a generic Debug warning,
    // keep the parsed items; also append nothing noisy.
    if items.is_empty() && diagnostics.has_error() {
        let mut buf = Buffer::no_color();
        let _ = diagnostics.emit(&mut buf, sources);
        let msg = String::from_utf8_lossy(buf.as_slice()).trim().to_string();
        if !msg.is_empty() {
            items.push(DiagnosticItem {
                severity: DiagnosticSeverity::Error,
                message: msg,
                path: script_path.cloned(),
                line: 1,
                col: 1,
            });
        }
    }

    items
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StepMode {
    RunToBreakpoint,
    StepInto,
    StepOver { start_depth: usize, start_line: usize },
    StepOut { start_depth: usize },
}

fn run_session(
    source_text: String,
    script_path: Option<PathBuf>,
    mut breakpoints: HashSet<usize>,
    debug_mode: bool,
    cmd_rx: Receiver<DebugCommand>,
    evt_tx: Sender<DebugEvent>,
) {
    let io = CaptureIo::new();
    let context = match build_context(&io) {
        Ok(c) => c,
        Err(err) => {
            let _ = evt_tx.send(DebugEvent::RuntimeError {
                message: format!("Failed to initialize Rune context: {err}"),
                frames: Vec::new(),
            });
            return;
        }
    };

    let source = match Source::memory(&source_text) {
        Ok(s) => s,
        Err(err) => {
            let _ = evt_tx.send(DebugEvent::RuntimeError {
                message: format!("Failed to load source: {err}"),
                frames: Vec::new(),
            });
            return;
        }
    };

    let Ok(source_copy) = source.try_clone() else {
        let _ = evt_tx.send(DebugEvent::RuntimeError {
            message: "Failed to clone source.".to_string(),
            frames: Vec::new(),
        });
        return;
    };
    let mut sources = Sources::new();
    if let Err(err) = sources.insert(source_copy) {
        let _ = evt_tx.send(DebugEvent::RuntimeError {
            message: format!("Failed to insert source: {err}"),
            frames: Vec::new(),
        });
        return;
    }

    let mut diagnostics = Diagnostics::new();
    let mut options = Options::default();
    options.debug_info(true);

    let result = rune::prepare(&mut sources)
        .with_context(&context)
        .with_diagnostics(&mut diagnostics)
        .with_options(&options)
        .build();

    let diag_items = extract_diagnostics(&diagnostics, &sources, &source, script_path.as_ref());
    let _ = evt_tx.send(DebugEvent::Diagnostics(diag_items));

    let unit = match result {
        Ok(u) => Arc::new(u),
        Err(_) => {
            let mut buf = Buffer::no_color();
            let _ = diagnostics.emit(&mut buf, &sources);
            let msg = String::from_utf8_lossy(buf.as_slice()).to_string();
            let _ = evt_tx.send(DebugEvent::RuntimeError {
                message: if msg.trim().is_empty() {
                    "Compilation failed.".to_string()
                } else {
                    msg
                },
                frames: Vec::new(),
            });
            return;
        }
    };

    let runtime = match context.runtime() {
        Ok(r) => Arc::new(r),
        Err(err) => {
            let _ = evt_tx.send(DebugEvent::RuntimeError {
                message: format!("Failed to create Rune runtime: {err}"),
                frames: Vec::new(),
            });
            return;
        }
    };

    let mut vm = Vm::new(runtime, unit.clone());
    let start = Instant::now();

    let mut execution = match vm.execute(["main"], ()) {
        Ok(exec) => exec,
        Err(err) => {
            let _ = evt_tx.send(DebugEvent::RuntimeError {
                message: format!("Could not find entry point `pub fn main()`: {err}"),
                frames: Vec::new(),
            });
            return;
        }
    };

    // Fast non-debug execution path.
    if !debug_mode {
        const MAX_STEPS: usize = 2_000_000;
        for step_num in 0..MAX_STEPS {
            // Check for stop requests periodically.
            if step_num % 2048 == 0 {
                if let Ok(DebugCommand::Stop) = cmd_rx.try_recv() {
                    flush_io(&io, &evt_tx);
                    let _ = evt_tx.send(DebugEvent::Stopped);
                    return;
                }
                flush_io(&io, &evt_tx);
            }

            match execution.step().into_result() {
                Ok(Some(value)) => {
                    flush_io(&io, &evt_tx);
                    let _ = evt_tx.send(DebugEvent::Finished {
                        return_value: format_value(&value),
                        elapsed_ms: start.elapsed().as_millis(),
                    });
                    return;
                }
                Ok(None) => {}
                Err(err) => {
                    flush_io(&io, &evt_tx);
                    let frames = capture_frames(execution.vm(), &unit, &source, script_path.as_ref());
                    let _ = evt_tx.send(DebugEvent::RuntimeError {
                        message: format!("{err}"),
                        frames,
                    });
                    return;
                }
            }
        }
        flush_io(&io, &evt_tx);
        let _ = evt_tx.send(DebugEvent::RuntimeError {
            message: "Execution exceeded step limit (possible infinite loop).".to_string(),
            frames: capture_frames(execution.vm(), &unit, &source, script_path.as_ref()),
        });
        return;
    }

    // Full interactive step-by-step debugger path.
    let mut mode = StepMode::RunToBreakpoint;
    let mut last_line: Option<usize> = None;
    let mut steps = 0usize;

    loop {
        // Drain pending non-blocking commands (stop / breakpoint updates).
        loop {
            match cmd_rx.try_recv() {
                Ok(DebugCommand::Stop) => {
                    flush_io(&io, &evt_tx);
                    let _ = evt_tx.send(DebugEvent::Stopped);
                    return;
                }
                Ok(DebugCommand::UpdateBreakpoints(bps)) => {
                    breakpoints = bps;
                }
                Ok(DebugCommand::Continue) => {
                    mode = StepMode::RunToBreakpoint;
                }
                Ok(DebugCommand::StepInto) => {
                    mode = StepMode::StepInto;
                }
                Ok(DebugCommand::StepOver) => {
                    let depth = execution.vm().call_frames().len();
                    let cur = last_line.unwrap_or(0);
                    mode = StepMode::StepOver {
                        start_depth: depth,
                        start_line: cur,
                    };
                }
                Ok(DebugCommand::StepOut) => {
                    mode = StepMode::StepOut {
                        start_depth: execution.vm().call_frames().len(),
                    };
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        // Inspect instruction pointer *before* executing the instruction.
        let ip = execution.vm().ip();
        let depth = execution.vm().call_frames().len();
        let loc = ip_to_line_col(unit.debug_info(), &source, ip);

        if let Some((line, col)) = loc {
            let line_changed = last_line != Some(line);
            if line_changed {
                let is_bp = breakpoints.contains(&line);
                let should_pause = match mode {
                    StepMode::RunToBreakpoint => is_bp,
                    StepMode::StepInto => true,
                    StepMode::StepOver {
                        start_depth,
                        start_line,
                    } => is_bp || (depth <= start_depth && line != start_line),
                    StepMode::StepOut { start_depth } => is_bp || depth < start_depth,
                };

                if should_pause {
                    flush_io(&io, &evt_tx);
                    let frames =
                        capture_frames(execution.vm(), &unit, &source, script_path.as_ref());
                    let locals = capture_locals(execution.vm(), 32);
                    let _ = evt_tx.send(DebugEvent::Paused {
                        path: script_path.clone(),
                        line,
                        col,
                        frames,
                        locals,
                        hit_breakpoint: is_bp && matches!(mode, StepMode::RunToBreakpoint),
                    });

                    // Wait synchronously for the user's next debugger command.
                    loop {
                        match cmd_rx.recv() {
                            Ok(DebugCommand::Continue) => {
                                mode = StepMode::RunToBreakpoint;
                                last_line = Some(line);
                                break;
                            }
                            Ok(DebugCommand::StepInto) => {
                                mode = StepMode::StepInto;
                                last_line = Some(line);
                                break;
                            }
                            Ok(DebugCommand::StepOver) => {
                                mode = StepMode::StepOver {
                                    start_depth: depth,
                                    start_line: line,
                                };
                                last_line = Some(line);
                                break;
                            }
                            Ok(DebugCommand::StepOut) => {
                                mode = StepMode::StepOut { start_depth: depth };
                                last_line = Some(line);
                                break;
                            }
                            Ok(DebugCommand::UpdateBreakpoints(bps)) => {
                                breakpoints = bps;
                            }
                            Ok(DebugCommand::Stop) | Err(_) => {
                                flush_io(&io, &evt_tx);
                                let _ = evt_tx.send(DebugEvent::Stopped);
                                return;
                            }
                        }
                    }
                } else {
                    last_line = Some(line);
                }
            }
        }

        match execution.step().into_result() {
            Ok(Some(value)) => {
                flush_io(&io, &evt_tx);
                let _ = evt_tx.send(DebugEvent::Finished {
                    return_value: format_value(&value),
                    elapsed_ms: start.elapsed().as_millis(),
                });
                return;
            }
            Ok(None) => {
                steps += 1;
                if steps % 1024 == 0 {
                    flush_io(&io, &evt_tx);
                }
                if steps > 5_000_000 {
                    flush_io(&io, &evt_tx);
                    let _ = evt_tx.send(DebugEvent::RuntimeError {
                        message: "Debug session exceeded step limit.".to_string(),
                        frames: capture_frames(execution.vm(), &unit, &source, script_path.as_ref()),
                    });
                    return;
                }
            }
            Err(err) => {
                flush_io(&io, &evt_tx);
                let frames = capture_frames(execution.vm(), &unit, &source, script_path.as_ref());
                let _ = evt_tx.send(DebugEvent::RuntimeError {
                    message: format!("{err}"),
                    frames,
                });
                return;
            }
        }
    }
}

fn flush_io(io: &CaptureIo, evt_tx: &Sender<DebugEvent>) {
    if !io.is_empty() {
        let bytes = io.drain();
        let text = String::from_utf8_lossy(&bytes).to_string();
        if !text.is_empty() {
            let _ = evt_tx.send(DebugEvent::Output(text));
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Drain events for up to `timeout` until `done` returns true.
    fn collect_until(
        handle: &DebugEngineHandle,
        timeout: Duration,
        mut done: impl FnMut(&DebugEvent) -> bool,
    ) -> Vec<DebugEvent> {
        let deadline = Instant::now() + timeout;
        let mut events = Vec::new();
        while Instant::now() < deadline {
            let batch = handle.drain_events();
            let mut finished = false;
            for event in batch {
                if done(&event) {
                    finished = true;
                }
                events.push(event);
            }
            if finished {
                return events;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("timed out waiting for debug event; collected: {events:#?}");
    }

    fn output_of(events: &[DebugEvent]) -> String {
        events
            .iter()
            .filter_map(|e| match e {
                DebugEvent::Output(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn compile_check_valid_and_invalid_sources() {
        let ok = compile_check_rune("pub fn main() {\n    1 + 1\n}\n", None);
        assert!(
            ok.iter().all(|d| d.severity != DiagnosticSeverity::Error),
            "expected no errors, got: {ok:#?}"
        );

        let bad = compile_check_rune("pub fn main() {\n    let x = ;\n}\n", None);
        assert!(
            bad.iter().any(|d| d.severity == DiagnosticSeverity::Error),
            "expected an error diagnostic, got: {bad:#?}"
        );
        let error = bad
            .iter()
            .find(|d| d.severity == DiagnosticSeverity::Error)
            .unwrap();
        assert!(error.line >= 1, "diagnostic should carry a line number");
    }

    #[test]
    fn run_mode_executes_main_and_returns_value() {
        let source = "pub fn main() {\n    println(\"hello from rune\");\n    40 + 2\n}\n";
        let handle = DebugEngineHandle::start(source.to_string(), None, HashSet::new(), false);
        let events = collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(e, DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. })
        });
        let out = output_of(&events);
        assert!(out.contains("hello from rune"), "stdout was: {out:?}");
        let finished = events
            .iter()
            .find_map(|e| match e {
                DebugEvent::Finished { return_value, .. } => Some(return_value.clone()),
                _ => None,
            })
            .expect("expected Finished event");
        assert_eq!(finished, "42");
    }

    #[test]
    fn runtime_error_is_reported() {
        let source = "pub fn main() {\n    let x = [1, 2];\n    x[10]\n}\n";
        let handle = DebugEngineHandle::start(source.to_string(), None, HashSet::new(), false);
        let events = collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(e, DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. })
        });
        assert!(
            events
                .iter()
                .any(|e| matches!(e, DebugEvent::RuntimeError { .. })),
            "expected a runtime error, got: {events:#?}"
        );
    }

    #[test]
    fn debug_mode_pauses_on_breakpoint_and_steps_over() {
        let source = "pub fn main() {\n    let a = 1;\n    let b = 2;\n    let c = a + b;\n    println(`c = ${c}`);\n    c\n}\n";
        let mut breakpoints = HashSet::new();
        breakpoints.insert(3usize);
        let handle = DebugEngineHandle::start(source.to_string(), None, breakpoints, true);

        let events = collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(
                e,
                DebugEvent::Paused { .. } | DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. }
            )
        });
        let paused = events
            .iter()
            .find_map(|e| match e {
                DebugEvent::Paused {
                    line,
                    hit_breakpoint,
                    frames,
                    locals,
                    ..
                } => Some((*line, *hit_breakpoint, frames, locals)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected a Paused event, got: {events:#?}"));
        assert_eq!(paused.0, 3, "should pause on breakpoint line 3");
        assert!(paused.1, "pause should be flagged as a breakpoint hit");
        assert!(!paused.2.is_empty(), "call stack should not be empty");
        let _ = paused.3;

        // Step over -> should pause on the next line (line 4).
        handle.send(DebugCommand::StepOver);
        let events = collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(
                e,
                DebugEvent::Paused { .. } | DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. }
            )
        });
        let line = events
            .iter()
            .find_map(|e| match e {
                DebugEvent::Paused { line, .. } => Some(*line),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected a second Paused event, got: {events:#?}"));
        assert_eq!(line, 4, "step over should land on line 4");

        // Continue -> should run to completion.
        handle.send(DebugCommand::Continue);
        let events = collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(e, DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. })
        });
        let out = output_of(&events);
        assert!(out.contains("c = 3"), "stdout was: {out:?}");
        let finished = events.iter().find_map(|e| match e {
            DebugEvent::Finished { return_value, .. } => Some(return_value.clone()),
            _ => None,
        });
        assert_eq!(finished.as_deref(), Some("3"));
    }

    #[test]
    fn debug_mode_stop_terminates_paused_session() {
        let source = "pub fn main() {\n    let a = 1;\n    println(\"never\");\n    a\n}\n";
        let mut breakpoints = HashSet::new();
        breakpoints.insert(2usize);
        let handle = DebugEngineHandle::start(source.to_string(), None, breakpoints, true);
        collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(
                e,
                DebugEvent::Paused { .. } | DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. }
            )
        });
        handle.send(DebugCommand::Stop);
        let events = collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(
                e,
                DebugEvent::Stopped | DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. }
            )
        });
        assert!(
            events.iter().any(|e| matches!(e, DebugEvent::Stopped)),
            "expected Stopped, got: {events:#?}"
        );
        assert!(
            !output_of(&events).contains("never"),
            "program should not keep running after Stop"
        );
    }

    #[test]
    fn update_breakpoints_while_paused_takes_effect() {
        let source = "pub fn main() {\n    let a = 1;\n    let b = 2;\n    let c = 3;\n    a + b + c\n}\n";
        let mut breakpoints = HashSet::new();
        breakpoints.insert(2usize);
        let handle = DebugEngineHandle::start(source.to_string(), None, breakpoints, true);
        collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(
                e,
                DebugEvent::Paused { .. } | DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. }
            )
        });

        // Replace the breakpoint set with line 4 and continue.
        let mut updated = HashSet::new();
        updated.insert(4usize);
        handle.send(DebugCommand::UpdateBreakpoints(updated));
        handle.send(DebugCommand::Continue);
        let events = collect_until(&handle, Duration::from_secs(10), |e| {
            matches!(
                e,
                DebugEvent::Paused { .. } | DebugEvent::Finished { .. } | DebugEvent::RuntimeError { .. }
            )
        });
        let line = events.iter().find_map(|e| match e {
            DebugEvent::Paused { line, .. } => Some(*line),
            _ => None,
        });
        assert_eq!(line, Some(4), "expected pause on the new breakpoint line 4: {events:#?}");
    }
}
