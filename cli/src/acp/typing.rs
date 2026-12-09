//! What the person types in a T3 thread, given to its agent in Rex (docs/acp.md, Typing in
//! a T3 thread): `Agent::tell`, as `bullpen say` and `tell` type it, never where it would
//! run as a command (the chief through `bullpen chief tell`), and not at all, with why,
//! when the agent's pane is gone, at a question or a menu, or has something half-typed. The
//! turn it starts is that prompt's run. The agent's lock (`t3-ID.lock`) is held while it's
//! typed and `sent` is noted at where that turn starts, so the mirror, which takes the same
//! lock, sends no run of its own for it; once the run ends, a note no turn came of is taken
//! back, so the next turn gets its own. `Panes` is how a run reaches the panes (typing, and
//! Escape for a run stopped in T3), so the tests can stand in for Rex.

use super::map;
use super::marker;
use super::stream::{self, Run, Stop};
use crate::host::{self, Hold};
use serde_json::json;

pub trait Panes: Send + Sync {
    fn tell(&self, pane: &host::Agent, words: &str) -> Result<(), String>;
    fn interrupt(&self, pane: &host::Agent) -> Result<(), String>;
}

pub struct InRex;

impl Panes for InRex {
    fn tell(&self, pane: &host::Agent, words: &str) -> Result<(), String> {
        let said = |e: bullpen_core::fail::Fail| e.to_string();
        if !pane.alive().map_err(said)? {
            return Err("its pane in Rex is gone".into());
        }
        if pane.question().map_err(said)?.is_some() {
            return Err("it's waiting on an answer in Rex: answer it there first".into());
        }
        match pane.holds().map_err(said)? {
            Some(Hold::Draft) => return Err("something is half-typed in its pane in Rex".into()),
            Some(Hold::Menu) => return Err("it's at a menu in Rex: answer it there first".into()),
            None => {}
        }
        match pane.tell(words).map_err(said)? {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    fn interrupt(&self, pane: &host::Agent) -> Result<(), String> {
        pane.interrupt().map_err(|e| e.to_string())
    }
}

pub fn typed(run: &mut Run, prompt: &str) -> Stop {
    let Some(id) = map::by_session(run.repo, run.session) else {
        run.note(
            "unbound",
            "_This thread isn't one of bullpen's agents: nothing was sent._",
        );
        return Stop::EndTurn;
    };
    let Some(a) = run.agent(&id) else {
        return Stop::EndTurn;
    };
    let words = marker::words(prompt);
    if words.is_empty() {
        run.note("empty", "_Nothing to send._");
        return Stop::EndTurn;
    }
    let noted = match deliver(run, &a, &words) {
        Ok(noted) => noted,
        Err(why) => {
            run.note("unsent", &format!("_Not sent to {id}: {why}._"));
            return Stop::EndTurn;
        }
    };
    let stop = stream::live(run, &a, true);
    if let Some((path, at)) = noted {
        forget_unstarted(run, &id, &path, at);
    }
    stop
}

fn forget_unstarted(run: &Run, id: &str, path: &str, at: u64) {
    let _held = map::hold(run.repo, id);
    let file = std::path::Path::new(path);
    let past = map::Cursor::of(&map::entry(run.repo, id)).in_file(file) > at;
    if past || !run.from_cursor(id, file).turns.is_empty() {
        return;
    }
    map::change(run.repo, id, |e| {
        let ours = e.get("sent") == Some(&json!(at)) && e.get("sent_in") == Some(&json!(path));
        if ours {
            e.shift_remove("sent");
            e.shift_remove("sent_in");
        }
    });
}

fn deliver(run: &Run, a: &super::agent::Agent, words: &str) -> Result<Option<(String, u64)>, String> {
    let pane = a.pane(run.repo).ok_or("it has no pane in Rex")?;
    let _held = map::hold(run.repo, &a.id);
    let starts = a.transcript(run.homes).map(|path| {
        let at = run.from_cursor(&a.id, &path).ended_at();
        (path.display().to_string(), at)
    });
    match a.whose {
        bullpen_core::chat::Agent::Chief => super::chief::tell(run, words)?,
        _ => run.panes.tell(&pane, words)?,
    }
    if let Some((path, at)) = &starts {
        map::change(run.repo, &a.id, |e| {
            e.insert("sent".into(), json!(at));
            e.insert("sent_in".into(), json!(path));
        });
    }
    Ok(starts)
}

#[cfg(test)]
#[path = "tests/test_typing.rs"]
mod tests;
