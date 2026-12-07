//! Typing into a pane: text with no Enter (`rex_send`, an answer's key), keys
//! (`press`), and a message that's sent (`submit`): pasted and entered as one input by
//! `rex send --submit` where Rex has it, else typed and then entered; ENTER_AFTER apart
//! when Claude Code takes the text for a paste (`pastes`: a line break in it, or LONG
//! bytes or more), as it takes an Enter in the same burst for part of the paste.
//! Neither path sends the line breaks a message ends with. docs/rex.md (Typing into a
//! pane) says why each is so.

use super::{features, rex_argv};
use bullpen_core::fail::Res;
use bullpen_core::proc::{run, Done};
use std::time::Duration;

pub const ENTER_AFTER: Duration = Duration::from_millis(100);
pub const LONG: usize = 1024;

/// Type text into a terminal (no Enter).
pub fn rex_send(session: &str, block: &str, text: &str) -> Res<()> {
    run(&rex_argv(session, &["send"], &["-b", block, "--", text]), true)?;
    Ok(())
}

/// Press keys in a pane, one after another. None if it went through, else why not.
pub fn press(session: &str, block: &str, keys: &[String]) -> Res<Option<String>> {
    let mut after = vec!["-b", block];
    after.extend(keys.iter().map(String::as_str));
    let p = run(&rex_argv(session, &["send-key"], &after), false)?;
    Ok((!p.ok()).then(|| why_not(&p, "")))
}

fn said(p: &Done) -> String {
    bullpen_core::text::squash(if p.stderr.is_empty() { &p.stdout } else { &p.stderr })
}

/// Why typing into a pane failed, in a line, never with what was typed.
fn why_not(p: &Done, msg: &str) -> String {
    let said = said(p);
    let quotes = msg
        .lines()
        .map(bullpen_core::text::squash)
        .any(|l| l.len() >= 4 && said.contains(&l));
    let why = if said.is_empty() {
        "typing into its pane failed".into()
    } else if quotes {
        "rex refused it (what it said quotes the message)".into()
    } else {
        said
    };
    bullpen_core::task::clip(&why, 160)
}

/// Type msg into a pane and press Enter. None if it went through, else why not.
pub fn type_into(session: &str, block: &str, msg: &str) -> Res<Option<String>> {
    Ok(match submit(session, block, msg)? {
        Typing::Entered => None,
        Typing::NotTyped(why) | Typing::NotEntered(why) => Some(why),
    })
}

#[derive(Debug, PartialEq)]
pub enum Typing {
    Entered,
    NotTyped(String),
    NotEntered(String),
}

pub fn pastes(text: &str) -> bool {
    text.contains(['\n', '\r']) || text.len() >= LONG
}

pub fn without_end_breaks(msg: &str) -> &str {
    msg.trim_end_matches(['\r', '\n'])
}

pub fn submit(session: &str, block: &str, msg: &str) -> Res<Typing> {
    let text = without_end_breaks(msg);
    if features::submits() {
        let p = run(
            &rex_argv(session, &["send"], &["--submit", "-b", block, "--", text]),
            false,
        )?;
        if p.ok() {
            return Ok(Typing::Entered);
        }
        if !features::is_refusal(&said(&p)) {
            return Ok(Typing::NotTyped(why_not(&p, msg)));
        }
        features::note_refused();
    }
    type_then_enter(session, block, text)
}

fn type_then_enter(session: &str, block: &str, text: &str) -> Res<Typing> {
    let p = run(&rex_argv(session, &["send"], &["-b", block, "--", text]), false)?;
    if !p.ok() {
        return Ok(Typing::NotTyped(why_not(&p, text)));
    }
    if pastes(text) {
        std::thread::sleep(ENTER_AFTER);
    }
    Ok(match press(session, block, &["enter".into()]) {
        Ok(None) => Typing::Entered,
        Ok(Some(why)) => Typing::NotEntered(why),
        Err(e) => Typing::NotEntered(e.to_string()),
    })
}

#[cfg(test)]
#[path = "tests/test_input.rs"]
mod tests;
