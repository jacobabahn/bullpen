//! `chief news --wake`: the waiter the chief's Stop hook parks, as a coordinator's is
//! (waiter.rs), across every repository. It looks at the news logs' sizes once a
//! second; when a line that wakes the chief is logged, it lets the batch settle (3 s with
//! no new line, 20 at most, a minute after the last wake; five after a turn that ended in
//! an API error; none before a known usage-limit reset), prints the digest to stderr,
//! moves the chief's cursors and exits 2, which starts a turn in the idle session.
//!
//! The newest waiter wins: each writes itself into <state>/chief/news.wait and goes
//! quietly once the file names another. It keeps the chief's conversation in chief.json
//! (`chat`, the newest after a `/clear`).

use super::chief_digest::{self as digest, first_wake};
use crate::news::read::news_size;
use crate::news::waiter::{
    catch_signals, hook_input, live, nap, reader_gone, settle, Step, FAILED_GAP, SETTLE_AT_MOST, STOPPED, WAKE_GAP,
};
use bullpen_core::fleet::chief::NUDGED;
use bullpen_core::json::{self, s, Obj};
use bullpen_core::marks::NEWS;
use bullpen_core::paths::state;
use bullpen_core::timeutil::{iso_micro, iso_now_micro, iso_seconds, now, seconds_since, Stamp};
use bullpen_core::Res;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

fn wait_path() -> PathBuf {
    super::chief::folder().join("news.wait")
}

pub(super) fn lock_path() -> PathBuf {
    super::chief::folder().join("news.lock")
}

pub(super) fn wait_file() -> Obj {
    json::read_obj(&wait_path()).ok().flatten().unwrap_or_default()
}

pub(crate) fn update_wait<T>(change: impl FnOnce(&mut Obj) -> T) -> Res<T> {
    std::fs::create_dir_all(super::chief::folder())?;
    let _held = bullpen_core::lock::lock(&super::chief::folder().join("news.wait.lock"))?;
    let mut w = wait_file();
    let before = w.clone();
    let out = change(&mut w);
    if w != before {
        json::write_obj(&wait_path(), &w)?;
    }
    Ok(out)
}

pub fn has_waiter() -> bool {
    live(&wait_file(), now())
}

pub struct Waiter {
    block: String,
    pid: u32,
    started_as: String,
    started: Stamp,
    failed: bool,
    lasts: f64,
    seen: Option<Vec<(String, u64)>>,
    changed: Stamp,
    batch: Option<Stamp>,
    limit_file: PathBuf,
    runs: bullpen_core::limit::Runs,
    say: fn(&str) -> bool,
}

impl Waiter {
    pub fn take(block: &str, event: &str, session: &str, timeout: f64, at: Stamp) -> Res<Waiter> {
        let lasts = (timeout - crate::news::waiter::EXPIRE_BEFORE).max(0.0);
        let me = Waiter {
            block: block.into(),
            pid: std::process::id(),
            started_as: iso_micro(&at),
            started: at,
            failed: event == "StopFailure",
            lasts,
            seen: None,
            changed: at,
            batch: None,
            limit_file: crate::limit::limit_file(),
            runs: crate::limit_scope::chief_runs(),
            say: say_on_stderr,
        };
        let until = at + chrono::Duration::milliseconds((lasts * 1000.0) as i64);
        update_wait(|w| {
            let waiter = json!({"pid": me.pid, "started": me.started_as, "until": iso_seconds(&until),
                                "event": event, "session": session});
            w.insert("waiter".into(), waiter);
            w.remove(NUDGED);
            if !me.failed {
                if let Some(woke) = w.get_mut("woke").and_then(Value::as_object_mut) {
                    woke.remove("from");
                }
            }
        })?;
        Ok(me)
    }

    fn named_in(&self, w: &Obj) -> bool {
        let waiter = json::obj(w, "waiter");
        waiter.get("pid").and_then(Value::as_u64) == Some(self.pid.into()) && s(waiter, "started") == self.started_as
    }

    pub fn leave(&self) -> Res<()> {
        update_wait(|w| {
            if self.named_in(w) {
                w.remove("waiter");
            }
        })
    }

    fn still_waits(&self) -> bool {
        s(&crate::chief::record(), "block") == self.block
    }

    pub fn step(&mut self, at: Stamp) -> Res<Step> {
        let w = wait_file();
        if !self.named_in(&w) {
            return Ok(Step::Quit);
        }
        let sizes = sizes()?;
        if self.seen.as_ref() != Some(&sizes) {
            self.seen = Some(sizes);
            self.changed = at;
            if !self.still_waits() {
                return Ok(Step::Quit);
            }
            let worth = first_wake(&digest::unread()?).is_some();
            self.batch = if worth { self.batch.or(Some(at)) } else { None };
        }
        let again = self.failed && json::obj(&w, "woke").contains_key("from");
        let expiring = since(self.started, at) >= self.lasts;
        if self.batch.is_none() && !again {
            return Ok(if expiring { Step::Quit } else { Step::Wait });
        }
        if !expiring && !(self.settled(at) && self.may_wake(&w, at)?) {
            return Ok(Step::Wait);
        }
        self.deliver(at, again)
    }

    fn settled(&self, at: Stamp) -> bool {
        self.batch
            .is_none_or(|b| since(self.changed, at) >= settle() || since(b, at) >= SETTLE_AT_MOST)
    }

    fn may_wake(&self, w: &Obj, at: Stamp) -> Res<bool> {
        let mut gap = if self.failed { FAILED_GAP } else { WAKE_GAP };
        if let Some((_, limit)) = bullpen_core::limit::holding(&self.limit_file, &self.runs, Some(at))? {
            if json::truthy(limit.get("resets")) {
                return Ok(false);
            }
            gap = FAILED_GAP;
        }
        let last = s(json::obj(w, "woke"), "at");
        Ok(last.is_empty() || seconds_since(last, Some(at)) >= gap)
    }

    fn deliver(&mut self, at: Stamp, again: bool) -> Res<Step> {
        if !self.still_waits() {
            return Ok(Step::Quit);
        }
        let Some(_lock) = bullpen_core::lock::try_lock(&lock_path())? else {
            self.seen = None;
            return Ok(Step::Wait);
        };
        let w = wait_file();
        if !self.named_in(&w) {
            return Ok(Step::Quit);
        }
        let read = digest::unread()?;
        let from = json::obj(json::obj(&w, "woke"), "from").clone();
        let lost = if again {
            digest::already_read(&from)?
        } else {
            Vec::new()
        };
        let new = digest::digest(&read, at).filter(|_| again || first_wake(&read).is_some());
        let mut said: Vec<String> = Vec::new();
        if let Some(old) = digest::digest(&lost, at) {
            said.push(format!("{NEWS}{AGAIN}"));
            said.push(old);
        }
        said.extend(new);
        if said.is_empty() {
            self.batch = None;
            if again {
                update_wait(|w| {
                    if let Some(woke) = w.get_mut("woke").and_then(Value::as_object_mut) {
                        woke.remove("from");
                    }
                })?;
            }
            return Ok(Step::Wait);
        }
        let guide = crate::chief::guide::change();
        said.extend(guide.as_ref().map(|g| g.said.clone()));
        let said = said.join("\n");
        crate::news::waiter::hold_signals();
        if STOPPED.load(Ordering::SeqCst) || !(self.say)(&said) {
            return Ok(Step::Quit);
        }
        digest::moved(&read)?;
        guide.iter().for_each(crate::chief::guide::given);
        let mut starts = if again { from } else { Obj::new() };
        for u in &read {
            let was = starts.get(&digest::key(&u.repo)).and_then(Value::as_u64);
            starts.insert(digest::key(&u.repo), json!(was.map_or(u.start, |w| w.min(u.start))));
        }
        let _ = update_wait(|w| {
            w.insert("woke".into(), json!({"at": iso_seconds(&at), "from": starts}));
            w.remove("waiter");
        });
        Ok(Step::Wake(said))
    }
}

const AGAIN: &str = "your last turn ended in an error, so here is its news again, in case it wasn't acted on:";

fn since(t: Stamp, at: Stamp) -> f64 {
    (at - t).num_milliseconds() as f64 / 1000.0
}

fn sizes() -> Res<Vec<(String, u64)>> {
    let repos = bullpen_core::fleet::repos(&state())?;
    Ok(repos.iter().map(|r| (digest::key(r), news_size(r))).collect())
}

fn say_on_stderr(lines: &str) -> bool {
    let mut err = std::io::stderr().lock();
    writeln!(err, "{lines}").and_then(|_| err.flush()).is_ok()
}

pub fn keep_chat(session: &str, transcript: &str) -> Res<()> {
    let mut rec = crate::chief::record();
    let same_transcript = transcript.is_empty() || s(&rec, "transcript") == transcript;
    if session.is_empty() || s(&rec, "chat") == session && same_transcript {
        return Ok(());
    }
    rec.insert("chat".into(), json!(session));
    rec.insert("chat_at".into(), json!(iso_now_micro()));
    if !transcript.is_empty() {
        rec.insert("transcript".into(), json!(transcript));
    }
    crate::chief::save(&rec)
}

pub fn cmd_wait(every: f64, timeout: f64) -> Res<i32> {
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    let again = "don't start `bullpen chief news --wait` again";
    if block.is_empty() || s(&crate::chief::record(), "block") != block {
        say_on_stdout(&format!(
            "{NEWS}this isn't the chief's pane, so it doesn't read the chief's news: {again}"
        ));
        return Ok(0);
    }
    keep_chat(&std::env::var("ANTIGRAVITY_CONVERSATION_ID").unwrap_or_default(), "")?;
    catch_signals();
    let mut waiter = Waiter::take(&block, "wait", "", timeout, now())?;
    waiter.say = say_on_stdout;
    loop {
        if STOPPED.load(Ordering::SeqCst) || reader_gone(1) {
            waiter.leave()?;
            return Ok(0);
        }
        match waiter.step(now()) {
            Ok(Step::Wait) => nap(every),
            Ok(Step::Wake(_)) => return Ok(0),
            Ok(Step::Quit) => {
                waiter.leave()?;
                let why = match s(&crate::chief::record(), "block") == block {
                    true if has_waiter() => {
                        "another `bullpen chief news --wait` waits for your news now: leave that one running".into()
                    }
                    true => "the wait is over with no news: start `bullpen chief news --wait` again".into(),
                    false => format!("this pane isn't the chief's any more: {again}"),
                };
                say_on_stdout(&format!("{NEWS}{why}"));
                return Ok(0);
            }
            Err(e) => {
                let _ = waiter.leave();
                return Err(e);
            }
        }
    }
}

fn say_on_stdout(lines: &str) -> bool {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{lines}").and_then(|_| out.flush()).is_ok()
}

pub fn cmd_wake(every: f64, timeout: f64) -> Res<i32> {
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    if block.is_empty() || s(&crate::chief::record(), "block") != block {
        return Ok(0);
    }
    let input = hook_input();
    let session = match s(&input, "session_id") {
        "" => std::env::var("CLAUDE_CODE_SESSION_ID").unwrap_or_default(),
        id => id.to_string(),
    };
    keep_chat(&session, s(&input, "transcript_path"))?;
    catch_signals();
    let mut waiter = Waiter::take(&block, s(&input, "hook_event_name"), &session, timeout, now())?;
    loop {
        if STOPPED.load(Ordering::SeqCst) || reader_gone(2) {
            waiter.leave()?;
            return Ok(0);
        }
        match waiter.step(now()) {
            Ok(Step::Wait) => nap(every),
            Ok(Step::Wake(_)) => {
                crate::acp::chief::soon();
                return Ok(2);
            }
            Ok(Step::Quit) => {
                waiter.leave()?;
                return Ok(0);
            }
            Err(e) => {
                let _ = waiter.leave();
                return Err(e);
            }
        }
    }
}
