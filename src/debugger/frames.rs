use std::path::PathBuf;

use rune::runtime::{InstAddress, Unit, Vm};
use rune::Source;

#[derive(Debug, Clone)]
pub struct StackFrameInfo {
    pub index: usize,
    pub function: String,
    pub path: Option<PathBuf>,
    pub line: usize, // 1-indexed
    pub col: usize,  // 1-indexed
}

#[derive(Debug, Clone)]
pub struct LocalSlot {
    pub slot: usize,
    pub type_name: String,
    pub value: String,
}

pub fn capture_frames(
    vm: &Vm,
    unit: &Unit,
    source: &Source,
    script_path: Option<&PathBuf>,
) -> Vec<StackFrameInfo> {
    let debug_info = unit.debug_info();
    let mut frames = Vec::new();

    // Current active top frame at vm.ip()
    let current_ip = vm.ip();
    let (cur_line, cur_col) = ip_to_line_col(debug_info, source, current_ip).unwrap_or((1, 1));
    let cur_fn = debug_info
        .and_then(|d| d.function_at(current_ip))
        .map(|(_, sig)| sig.to_string())
        .unwrap_or_else(|| "main".to_string());

    frames.push(StackFrameInfo {
        index: 0,
        function: cur_fn,
        path: script_path.cloned(),
        line: cur_line,
        col: cur_col,
    });

    // Caller frames in reverse call order (most recent caller first)
    for (idx, frame) in vm.call_frames().iter().rev().enumerate() {
        let ip = frame.ip.saturating_sub(1);
        let (line, col) = ip_to_line_col(debug_info, source, ip).unwrap_or((1, 1));
        let func = debug_info
            .and_then(|d| d.function_at(ip))
            .map(|(_, sig)| sig.to_string())
            .unwrap_or_else(|| format!("frame#{}", idx + 1));

        frames.push(StackFrameInfo {
            index: idx + 1,
            function: func,
            path: script_path.cloned(),
            line,
            col,
        });
    }

    frames
}

pub fn capture_locals(vm: &Vm, max_slots: usize) -> Vec<LocalSlot> {
    let stack = vm.stack();
    let mut count = 0usize;
    for len in 1..=max_slots {
        if stack.slice_at(InstAddress::ZERO, len).is_ok() {
            count = len;
        } else {
            break;
        }
    }

    let Ok(values) = stack.slice_at(InstAddress::ZERO, count) else {
        return Vec::new();
    };

    values
        .iter()
        .enumerate()
        .filter_map(|(idx, val)| {
            let formatted = format_value(val);
            if formatted == "<empty>" {
                return None;
            }
            let type_name = format!("{}", val.type_info());
            Some(LocalSlot {
                slot: idx,
                type_name,
                value: formatted,
            })
        })
        .collect()
}

pub fn ip_to_line_col(
    debug_info: Option<&rune::runtime::DebugInfo>,
    source: &Source,
    ip: usize,
) -> Option<(usize, usize)> {
    let inst = debug_info?.instruction_at(ip)?;
    let (line, col) = source.pos_to_utf8_linecol(inst.span.start.into_usize());
    Some((line + 1, col + 1))
}

pub fn format_value(value: &rune::Value) -> String {
    if !value.is_readable() {
        return "<empty>".to_string();
    }
    if value.into_unit().is_ok() {
        return "()".to_string();
    }
    if let Ok(b) = value.as_bool() {
        return b.to_string();
    }
    if let Ok(i) = value.as_integer::<i64>() {
        return i.to_string();
    }
    if let Ok(f) = value.as_float() {
        return format!("{f}");
    }
    if let Ok(c) = value.as_char() {
        return format!("{c:?}");
    }
    let dbg = format!("{value:?}");
    if dbg.chars().count() > 120 {
        format!("{}…", dbg.chars().take(120).collect::<String>())
    } else {
        dbg
    }
}
