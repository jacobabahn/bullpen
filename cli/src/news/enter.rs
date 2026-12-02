//! A line of news typed into a coordinator's input whose Enter failed (Rex types the text and
//! presses Enter in two steps). It is never typed again: it waits at the head of the
//! coordinator's outbox, marked, and the next delivery presses Enter if the input box holds
//! that line and nothing else, or else leaves the box alone and drops it (docs/news.md).

use super::{add_lines, take_lines, LINE_BREAK};
use crate::host::Agent;
use bullpen_core::text::splitlines;
use bullpen_core::Res;
use std::path::Path;

const WAITS_ON_ENTER: char = '\x15';

pub fn mark(line: &str) -> String {
    format!("{WAITS_ON_ENTER}{line}")
}

pub fn unentered(line: &str) -> Option<&str> {
    line.strip_prefix(WAITS_ON_ENTER)
}

pub fn box_holds_just(typed: &str, line: &str) -> bool {
    let bare = |t: &str| t.split_whitespace().collect::<String>();
    !bare(line).is_empty() && bare(typed) == bare(&line.replace(LINE_BREAK, "\n"))
}

pub fn line_still_waits_on_enter(agent: &Agent, outbox: &Path) -> Res<bool> {
    let text = match std::fs::read_to_string(outbox) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let Some(line) = splitlines(&text).first().and_then(|l| unentered(l)) else {
        return Ok(false);
    };
    if agent.typed_in_box()?.is_some_and(|t| box_holds_just(&t, line)) && agent.enter().is_err() {
        return Ok(true);
    }
    let rest: Vec<String> = take_lines(outbox)?
        .into_iter()
        .filter(|l| unentered(l).is_none())
        .collect();
    add_lines(outbox, &rest)?;
    Ok(false)
}

#[cfg(test)]
#[path = "tests/test_enter.rs"]
mod tests;
