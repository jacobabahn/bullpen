//! Reading a pane: `read_all` is the whole terminal, scrollback and all (`rex capture`);
//! `read_screen` is only its live screen, a `format` call with an `area` (Rex 1.0.2), or
//! None where Rex can't read part of a terminal. `read_enough` reads the live screen and
//! takes it when the reader's test says it holds what that reader looks at, else reads
//! all: what each reader of a pane reads, and why, is in docs/rex.md (Reading a pane).
//! A screen's text from either ends with a newline, as `rex capture` prints it.

use super::{features, rex_argv};
use bullpen_core::fail::Res;
use bullpen_core::proc::{run, Done};
use bullpen_core::text::strip;
use serde_json::{json, Value};

pub const LIVE_FIRST_UP_TO: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    Text,
    Vt,
}

impl Format {
    fn name(self) -> &'static str {
        match self {
            Format::Text => "text",
            Format::Vt => "vt",
        }
    }
}

pub fn read_all(session: &str, block: &str, format: Format, check: bool) -> Res<Done> {
    let mut after = vec!["-b", block];
    if format == Format::Vt {
        after.push("--format=vt");
    }
    run(&rex_argv(session, &["capture"], &after), check)
}

pub fn live_area_guess102() -> Value {
    json!({"from": {"tag": "active", "x": 0, "y": 0}})
}

pub fn read_screen(session: &str, block: &str, format: Format) -> Res<Option<String>> {
    if !features::partial_reads() {
        return Ok(None);
    }
    let args = json!({"format": format.name(), "area": live_area_guess102()});
    let args = bullpen_core::json::dumps_line(&args);
    let p = run(
        &rex_argv(session, &["block", "call"], &["-b", block, "format", &args]),
        false,
    )?;
    if !p.ok() {
        return Ok(None);
    }
    Ok(content_of(&p.stdout))
}

fn content_of(out: &str) -> Option<String> {
    let v: Value = serde_json::from_str(out).ok()?;
    if v.get("id").is_some_and(|id| !id.is_null()) {
        return None;
    }
    let mut text = v.get("content")?.as_str()?.to_string();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    Some(text)
}

pub struct Read {
    pub format: Format,
    pub check: bool,
}

pub fn read_enough(session: &str, block: &str, how: Read, enough: impl Fn(&str) -> bool) -> Res<Done> {
    let Read { format, check } = how;
    if let Some(live) = read_screen(session, block, format)?.filter(|l| enough(l)) {
        return Ok(Done {
            code: 0,
            stdout: live,
            stderr: String::new(),
        });
    }
    read_all(session, block, format, check)
}

pub fn has_lines(text: &str, n: usize) -> bool {
    lines_of(text, false).len() >= n
}

pub fn has_filled_lines(text: &str, n: usize) -> bool {
    text.lines().filter(|l| !strip(l).is_empty()).take(n).count() >= n
}

/// A pane's screen, as `rex capture --format=vt` gives it (its colours as escape codes).
pub fn capture_vt(session: &str, block: &str) -> Res<String> {
    Ok(read_all(session, block, Format::Vt, false)?.stdout)
}

pub fn capture_vt_enough(session: &str, block: &str, enough: impl Fn(&str) -> bool) -> Res<String> {
    let how = Read {
        format: Format::Vt,
        check: false,
    };
    Ok(read_enough(session, block, how, enough)?.stdout)
}

/// The last n lines of a pane's screen (Python's lines[-n:]), without the blank ones at
/// the end. vt keeps its colours, as escape codes; a gap the screen skips over (cursor
/// forward) is spaces, as a reader of the codes would otherwise run its words together.
pub fn screen_end(session: &str, block: &str, n: i64, vt: bool) -> Res<Vec<String>> {
    let format = if vt { Format::Vt } else { Format::Text };
    let p = match n > 0 && n <= LIVE_FIRST_UP_TO {
        true => read_enough(session, block, Read { format, check: true }, |t| {
            has_lines(t, n as usize)
        })?,
        false => read_all(session, block, format, true)?,
    };
    let mut lines = lines_of(&p.stdout, vt);
    let len = lines.len() as i64;
    let start = if n > 0 { len - n } else { -n }.clamp(0, len);
    Ok(lines.split_off(start as usize))
}

fn lines_of(out: &str, vt: bool) -> Vec<String> {
    let out = if vt { forward_as_spaces(out) } else { out.to_string() };
    let mut lines: Vec<String> = out.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
    while lines.last().is_some_and(|l| strip(&without_sgr(l)).is_empty()) {
        lines.pop();
    }
    lines
}

/// The escape sequences ESC [ <digits> C (cursor forward) as that many spaces (one for none).
pub fn forward_as_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("\x1b[") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if after[digits..].starts_with('C') {
            let n = if digits == 0 {
                1
            } else {
                after[..digits].parse().unwrap_or(usize::MAX)
            };
            out.push_str(&" ".repeat(n));
            rest = &after[digits + 1..];
        } else {
            out.push_str("\x1b[");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The text without its colour codes (ESC [ <digits ; :> m).
pub fn without_sgr(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("\x1b[") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let params = after.len()
            - after
                .trim_start_matches(|c: char| c.is_ascii_digit() || c == ';' || c == ':')
                .len();
        if after[params..].starts_with('m') {
            rest = &after[params + 1..];
        } else {
            out.push_str("\x1b[");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The text on a pane's screen, or "" if Rex can't say.
pub fn screen(session: &str, block: &str) -> Res<String> {
    let p = read_all(session, block, Format::Text, false)?;
    Ok(if p.ok() { p.stdout } else { String::new() })
}

pub fn screen_enough(session: &str, block: &str, enough: impl Fn(&str) -> bool) -> Res<String> {
    let how = Read {
        format: Format::Text,
        check: false,
    };
    let p = read_enough(session, block, how, enough)?;
    Ok(if p.ok() { p.stdout } else { String::new() })
}

#[cfg(test)]
#[path = "tests/test_read.rs"]
mod tests;
