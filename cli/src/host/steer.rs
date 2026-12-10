//! Sending now what an agent has queued in a Rex pane (`tell --now`, `say --now`): the key its
//! own screen names is pressed, once, and only when one screen shows all of it: the message is
//! queued there, nothing is half-typed (the key sends that too), no prompt and no compaction is
//! in the way, and no other message would go with it unasked. It types nothing. Claude Code's
//! queue is queue.rs's, Antigravity's agy_queue.rs's (its key sends them once its current step
//! ends: "Sending to agent..." is as good as taken in). What the key does is in docs/web.md
//! (Send now) and docs/antigravity.md (Sending now). OpenCode keeps no queue: the Enter that
//! typed it sends it into the running turn, so nothing is pressed (`opencode_now`); it's
//! taken once its session has it, at its next step (docs/opencode.md, Sending now).

use super::rex::is_claude;
use super::Agent;
use crate::rex;
use crate::screen::compacting_in;
use crate::screen::prompt::read_prompt;
use crate::screen::queue::{has_input_box, queue_in, Queue};
use crate::screen::{agy, agy_queue, opencode};
use bullpen_core::chat::opencode::{db, session_path, typed_since};
use bullpen_core::json::{s, Obj};
use bullpen_core::task::AgentKind;
use bullpen_core::Res;
use std::time::{Duration, Instant};

/// How it went.
#[derive(Debug, Clone, PartialEq)]
pub enum Now {
    /// it was pressed, and the message was taken in
    Taken,
    /// the pane doesn't show it as queued, so nothing was pressed; and why that says little,
    /// when it does (a prompt, or the transcript view, covers the queue)
    NotQueued(Option<String>),
    /// its pane showed it queued, and it's still there, and why; pressed says whether the
    /// key was
    Left { why: String, pressed: bool },
}

/// What to send now, of what's queued.
pub struct Ask<'a> {
    /// the message, as it was typed
    pub words: &'a str,
    /// how many other messages queued there may go with it
    pub others: usize,
    /// it was typed just now, so it may take a moment to show as queued
    pub fresh: bool,
}

const LOOK: Duration = Duration::from_millis(120);
/// How long one just typed may take to show as queued, in an agent that works and in one
/// that doesn't (its Rex record may be behind).
const SHOWS: Duration = Duration::from_millis(1500);
const SHOWS_IDLE: Duration = Duration::from_millis(400);
/// How long after the press a message is looked for to be gone.
const TAKES: Duration = Duration::from_secs(3);
const TYPED: i64 = 10_000;
const OPENCODE_STEP: &str = "OpenCode takes it in at its next step, once what it runs now ends";

/// What one look at the pane says.
enum Look {
    Press(Vec<String>),
    /// whether the agent works, and why this look says little, when it does
    NotQueued(bool, Option<String>),
    /// it's queued, and why it isn't sent now
    Left(String),
}

/// Send the message now, if its pane shows that it's queued.
pub fn send_now(a: &Agent, ask: &Ask) -> Res<Now> {
    if a.kind == AgentKind::OpenCode {
        return opencode_now(a, ask);
    }
    let from = Instant::now();
    let keys = loop {
        match look(a, ask)? {
            Look::Press(keys) => break keys,
            Look::Left(why) => return Ok(Now::Left { why, pressed: false }),
            Look::NotQueued(works, why) => {
                let shows = if works && ask.fresh { SHOWS } else { SHOWS_IDLE };
                if from.elapsed() >= shows {
                    return Ok(Now::NotQueued(why));
                }
                std::thread::sleep(LOOK);
            }
        }
    };
    if let Some(why) = rex::press(&a.within, &a.id, &keys)? {
        return Ok(Now::Left { why, pressed: false });
    }
    Ok(taken(a, ask.words))
}

fn opencode_now(a: &Agent, ask: &Ask) -> Res<Now> {
    let at = chrono::Utc::now().timestamp_millis();
    let screen = rex::capture_vt(&a.within, &a.id)?;
    if opencode::shows_menu(&screen) {
        return Ok(Now::Left {
            why: "it's at a prompt, which comes first".into(),
            pressed: false,
        });
    }
    if a.chat.is_empty() {
        return Ok(Now::NotQueued(Some(
            "its session isn't recorded, so whether it took it in can't be read".into(),
        )));
    }
    let session = session_path(&db(), &a.chat);
    let since = ask.fresh.then_some(at - TYPED);
    if !ask.fresh {
        let status = rex::program_status(&a.within, &a.id)?.unwrap_or_default();
        let plain = rex::without_sgr(&rex::forward_as_spaces(&screen));
        if s(&status, "state") != "working" || typed_since(&session, ask.words, None) || !shows(&plain, ask.words) {
            return Ok(Now::NotQueued(None));
        }
    }
    let from = Instant::now();
    loop {
        if typed_since(&session, ask.words, since) {
            return Ok(Now::Taken);
        }
        if from.elapsed() >= TAKES {
            return Ok(Now::Left {
                why: OPENCODE_STEP.into(),
                pressed: true,
            });
        }
        std::thread::sleep(LOOK);
    }
}

fn shows(plain: &str, words: &str) -> bool {
    let first: String = words.trim().lines().next().unwrap_or("").chars().take(40).collect();
    !first.trim().is_empty() && plain.contains(first.trim())
}

/// Was it taken in, once the key is pressed? Gone in two looks, as one may come while the
/// screen is drawn. From the press on, a look that fails is no failure.
fn taken(a: &Agent, words: &str) -> Now {
    let from = Instant::now();
    let mut gone = 0;
    let mut seen = true;
    while from.elapsed() < TAKES {
        match queue(a) {
            Ok(Some(q)) if !q.as_ref().is_some_and(|q| q.has(words) && !q.sending) => {
                gone += 1;
                if gone == 2 {
                    return Now::Taken;
                }
            }
            q => (gone, seen) = (0, matches!(q, Ok(Some(_)))),
        }
        std::thread::sleep(LOOK);
    }
    let why = match seen {
        true => "its key was pressed, and it's still there: it's taken in once what's running ends",
        false => "its key was pressed, and its screen doesn't show whether it was taken in",
    };
    Now::Left {
        why: why.into(),
        pressed: true,
    }
}

/// The queue its screen shows (Some(None): none), None when the screen can't be read for it
/// (a prompt or a dialog covers it).
fn queue(a: &Agent) -> Res<Option<Option<Queue>>> {
    let seen = seen(a)?;
    if !seen.boxed || seen.prompt {
        return Ok(None);
    }
    Ok(Some(seen.queue))
}

struct Seen {
    queue: Option<Queue>,
    boxed: bool,
    prompt: bool,
    plain: String,
}

fn seen(a: &Agent) -> Res<Seen> {
    let screen = rex::capture_vt(&a.within, &a.id)?;
    let plain = rex::without_sgr(&rex::forward_as_spaces(&screen));
    Ok(match a.kind {
        AgentKind::Agy => Seen {
            queue: agy_queue::queue_in(&screen),
            boxed: agy::typed_in(&screen).is_some(),
            prompt: agy::shows_menu(&screen),
            plain,
        },
        AgentKind::Claude | AgentKind::OpenCode => Seen {
            queue: queue_in(&screen),
            boxed: has_input_box(&screen),
            prompt: read_prompt(&plain).is_some(),
            plain,
        },
    })
}

/// One look: all of it is read off one screen, the last thing before the press.
fn look(a: &Agent, ask: &Ask) -> Res<Look> {
    let status = rex::program_status(&a.within, &a.id)?.unwrap_or_default();
    let seen = seen(a)?;
    let why = in_the_way(a, &status, &seen);
    let q = match seen.queue {
        Some(q) if q.has(ask.words) && !q.sending => q,
        q => {
            // what's queued there may be it, all the same
            let part = if !seen.boxed {
                Some("its pane doesn't show its input box, or what's queued over it")
            } else if q.is_some_and(|q| q.unsure) {
                Some("its pane doesn't show all that's queued")
            } else {
                None
            };
            return Ok(Look::NotQueued(
                s(&status, "state") == "working",
                why.or(part.map(String::from)),
            ));
        }
    };
    if let Some(why) = why.or_else(|| not_to_press(&q, ask)) {
        return Ok(Look::Left(why));
    }
    Ok(match q.keys {
        Some(keys) => Look::Press(keys),
        None => Look::Left("its pane names no key for it that's safe to press".into()),
    })
}

/// What's in the way in the pane, whatever is queued there.
fn in_the_way(a: &Agent, status: &Obj, seen: &Seen) -> Option<String> {
    let why = if a.kind != AgentKind::Agy && !is_claude(status) {
        "Rex doesn't say that Claude Code runs in its pane"
    } else if s(status, "state") == "blocked" || seen.prompt {
        "it's at a prompt, which comes first"
    } else if a.kind != AgentKind::Agy && compacting_in(s(status, "msg"), &seen.plain) {
        "it's compacting its conversation: it's taken in once that's done"
    } else {
        return None;
    };
    Some(why.into())
}

/// Why this queue, with the message in it, isn't to be sent now: the press sends all of it.
fn not_to_press(q: &Queue, ask: &Ask) -> Option<String> {
    if q.draft {
        return Some("something is half-typed in its pane, which would go along".into());
    }
    if q.other_kind() {
        return Some("a ! command is queued there, which would go too, and stop what's running".into());
    }
    if q.unsure {
        return Some("its pane doesn't show all that's queued, and all of it would go".into());
    }
    let others = q.messages.len() - 1;
    if others <= ask.others {
        return None;
    }
    let (n, them) = match others {
        1 => ("another message is".to_string(), "it"),
        n => (format!("{n} other messages are"), "they"),
    };
    Some(format!("{n} queued in its pane, and {them} would go too"))
}

#[cfg(test)]
#[path = "tests/test_steer.rs"]
mod tests;
