//! What `bullpen acp` answers each prompt with (docs/prd/acp.md, How it works): an attach
//! binds the session to its agent and replays the newest turns that have ended, as many
//! as fit TURN_ITEMS items (at least the last), under a line counting those left in Rex,
//! and moves the cursor past them all; a mirrored turn shows what T3 missed (folded in
//! front, under a heading) and then streams the agent's turn live from its transcript
//! until the turn ends; a catch-up shows only what T3 missed. Each starts at the thread's
//! cursor, so a late or repeated send shows nothing twice, and moves the cursor to the
//! end of the last turn shown in full. A run the person stops in T3 (`session/cancel`)
//! interrupts the agent (`Panes::interrupt`: Escape, on Rex) and shows its turn on to the
//! esc that ends it, for `grace`; a run cancelled otherwise (T3 went away), or one whose
//! turn didn't end, leaves its live turn behind the cursor, for the next run to show, and
//! takes back the mirror's note that the turn was sent (`sent`), so a catch-up can. A
//! missed turn of more than TURN_ITEMS items is shown short: its opener, its tool lines,
//! its last words and "Full turn in Rex". A live turn's opener is left out when it is one
//! line: T3 shows the run's message, which quotes it. A send that finds no turn waits
//! `grace` for one to start. A turn the transcript never shows ending (a pane closed
//! mid-turn) ends once the agent's Stop hook noted an end after the run began and the
//! transcript stayed quiet for `quiet`. A coordinator's handoff the thread hasn't shown
//! comes first in any of them (handoff.rs).

use super::agent::{self, Agent, Homes};
use super::map::{self, Cursor};
use super::ready::Commands;
use super::server::{Asked, Out};
use super::turns::{newest_within, Reader, Turn};
use super::typing::Panes;
use super::updates::Emitter;
use bullpen_core::chat::{Item, Kind};
use bullpen_core::timeutil::{clock, now, parse};
use bullpen_core::Repo;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const TURN_ITEMS: usize = 200;

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub poll: Duration,
    pub grace: Duration,
    pub quiet: Duration,
}

pub const PACE: Pace = Pace {
    poll: Duration::from_millis(300),
    grace: Duration::from_secs(10),
    quiet: Duration::from_secs(5),
};

#[derive(Default)]
pub struct Halt {
    cancelled: AtomicBool,
    stopped: AtomicBool,
}

impl Halt {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.cancel();
    }

    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop {
    EndTurn,
    Cancelled,
}

impl Stop {
    pub fn reason(self) -> &'static str {
        match self {
            Stop::EndTurn => "end_turn",
            Stop::Cancelled => "cancelled",
        }
    }
}

pub struct Run<'a> {
    pub repo: &'a Repo,
    pub homes: &'a Homes,
    pub session: &'a str,
    pub send: &'a dyn Fn(Value),
    pub halt: &'a Halt,
    pub panes: &'a dyn Panes,
    pub pace: Pace,
    pub out: Emitter,
    pub rpc: &'a Out,
    pub commands: &'a dyn Commands,
}

impl Run<'_> {
    pub fn ask(&self, method: &str, mut params: Value) -> Asked {
        params["sessionId"] = Value::from(self.session);
        self.rpc.ask(method, params)
    }

    pub fn emit(&self, updates: Vec<Value>) {
        for u in updates {
            (self.send)(u);
        }
    }

    pub fn note(&mut self, key: &str, text: &str) {
        let u = self.out.note(key, text);
        self.emit(u);
    }

    pub fn cancelled(&self) -> bool {
        self.halt.cancelled()
    }

    pub fn traced(&self, id: &str, action: &str) {
        super::spock::step(self.repo, id, action, self.homes);
    }

    pub fn ended(&self) -> Stop {
        match self.cancelled() {
            true => Stop::Cancelled,
            false => Stop::EndTurn,
        }
    }

    pub fn agent(&mut self, id: &str) -> Option<Agent> {
        let found = agent::named(self.repo, id);
        if found.is_none() {
            let name = self.repo.name();
            self.note(
                "none",
                &format!("bullpen has no agent {id} in {name} that T3 can show."),
            );
        }
        found
    }

    fn transcript(&self, a: &Agent, wait: bool) -> Option<PathBuf> {
        let until = Instant::now() + if wait { self.pace.grace } else { Duration::ZERO };
        loop {
            if let Some(path) = a.transcript(self.homes) {
                return Some(path);
            }
            if Instant::now() >= until || self.cancelled() {
                return None;
            }
            std::thread::sleep(self.pace.poll);
        }
    }

    pub fn from_cursor(&self, id: &str, path: &Path) -> Reader {
        let cursor = Cursor::of(&map::entry(self.repo, id));
        let mut r = Reader::new(path, cursor.in_file(path));
        let _ = r.read();
        r
    }

    pub fn advance(&self, id: &str, path: &Path, offset: u64) {
        map::advance(self.repo, id, &Cursor::at(path, offset));
    }

    pub fn missed(&mut self, t: &Turn) {
        let short = t.items.len() > TURN_ITEMS;
        let last_said = t.items.iter().rposition(|i| matches!(i.kind, Kind::Said { .. }));
        for (n, item) in t.items.iter().enumerate() {
            let keep = n == 0 || matches!(item.kind, Kind::Tools { .. }) || Some(n) == last_said;
            if !short || keep {
                let u = self.out.item(item);
                self.emit(u);
            }
        }
        if short {
            let key = t.items.first().map_or("", |i| i.id.as_str()).to_string();
            self.note(&format!("short-{key}"), "_Full turn in Rex._");
        }
    }
}

pub fn attach(run: &mut Run, id: &str) -> Stop {
    let Some(a) = run.agent(id) else {
        return Stop::EndTurn;
    };
    map::bind(run.repo, id, run.session);
    super::handoff::flush(run, id);
    let Some(path) = run.transcript(&a, false) else {
        run.note(
            "attached",
            &format!(
                "Attached to **{}**, which runs in Rex. It has taken no turns yet.",
                a.id
            ),
        );
        run.traced(id, "t3_run");
        return Stop::EndTurn;
    };
    let mut r = Reader::new(&path, 0);
    let _ = r.read();
    let (done, _) = r.split();
    let first = newest_within(done, TURN_ITEMS);
    let heading = match (done.len(), first) {
        (0, _) => format!(
            "Attached to **{}**, which runs in Rex. No turn of its own has ended yet.",
            a.id
        ),
        (_, 0) => format!("Attached to **{}**, which runs in Rex. Its turns so far:", a.id),
        (n, _) if n - first == 1 => format!("Attached to **{}**, which runs in Rex. Its last turn:", a.id),
        (n, _) => format!(
            "Attached to **{}**, which runs in Rex. Its last {} turns:",
            a.id,
            n - first
        ),
    };
    run.note("attached", &heading);
    if first > 0 {
        let since = started_at(&done[0]);
        run.note(
            "earlier",
            &format!("_{} before these, since {since}, are in Rex._", turns(first)),
        );
    }
    for t in &done[first..] {
        run.missed(t);
    }
    run.advance(id, &path, r.ended_at());
    run.traced(id, "t3_run");
    Stop::EndTurn
}

pub fn catch_up(run: &mut Run, id: &str) -> Stop {
    let Some(a) = run.agent(id) else {
        return Stop::EndTurn;
    };
    let handed = super::handoff::flush(run, id);
    let path = run.transcript(&a, false);
    let r = path.as_deref().map(|p| run.from_cursor(id, p));
    let done = r.as_ref().map_or(&[][..], |r| r.split().0);
    if done.is_empty() && handed {
        run.traced(id, "t3_run");
        return Stop::EndTurn;
    }
    if done.is_empty() {
        run.note("caught-up", "_Nothing missed._");
        run.traced(id, "t3_run");
        return Stop::EndTurn;
    }
    run.note(
        "caught-up",
        &format!("_Caught up: {} ran in Rex while T3 was away._", turns(done.len())),
    );
    for t in done {
        run.missed(t);
    }
    if let (Some(p), Some(r)) = (path, r.as_ref()) {
        run.advance(id, &p, r.ended_at());
    }
    run.traced(id, "t3_run");
    Stop::EndTurn
}

pub fn mirror(run: &mut Run, id: &str) -> Stop {
    let Some(a) = run.agent(id) else {
        return Stop::EndTurn;
    };
    if map::by_session(run.repo, run.session).is_none() {
        map::bind(run.repo, id, run.session);
    }
    live(run, &a, false)
}

pub fn live(run: &mut Run, a: &Agent, typed: bool) -> Stop {
    let id = a.id.as_str();
    let traced = |run: &mut Run, action: &str| {
        if !typed {
            run.traced(id, action);
        }
    };
    super::handoff::flush(run, id);
    let Some(path) = run.transcript(a, true) else {
        run.note("nothing", "_Nothing to show yet: it has no conversation._");
        traced(run, "t3_run");
        return Stop::EndTurn;
    };
    let mut r = run.from_cursor(id, &path);
    let until = Instant::now() + run.pace.grace;
    while r.turns.is_empty() && Instant::now() < until && !run.cancelled() {
        std::thread::sleep(run.pace.poll);
        let _ = r.read();
    }
    let (done, open) = r.split();
    let (missed, live) = match (done, open) {
        (_, Some(_)) => (done.len(), done.len()),
        ([], None) if typed => {
            run.note(
                "nothing",
                "_It hasn't started a turn on this yet: that turn gets a run of its own._",
            );
            return run.ended();
        }
        ([], None) => {
            run.note("nothing", "_Nothing new: this turn is in the thread already._");
            traced(run, "t3_run");
            return run.ended();
        }
        (_, None) => (done.len() - 1, done.len() - 1),
    };
    if missed > 0 {
        run.note("missed", &format!("_Missed while T3 was away ({}):_", turns(missed)));
        for t in r.turns[..missed].to_vec() {
            run.missed(&t);
        }
        run.note("divider", "---");
    }
    let seen = r.turns[..missed].iter().rev().find_map(|t| t.end).unwrap_or(r.from);
    let typed_here = |o: &&Item| typed && matches!(o.kind, Kind::You { .. });
    if let Some(opener) = r.turns[live].opener().filter(|o| typed_here(o) || one_line(o)) {
        run.out.skip(&opener.clone());
    }
    let following = open.is_some();
    if following {
        traced(run, "t3_run");
    }
    let end = follow(run, a, &mut r, live);
    run.advance(id, &path, end.unwrap_or(seen));
    if end.is_none() {
        unsend(run.repo, id, &path, seen);
    }
    match end {
        _ if !following => traced(run, "t3_run"),
        Some(at) if r.turns.get(live).and_then(|t| t.end) == Some(at) => traced(run, "follow_end"),
        Some(_) => traced(run, "follow_quiet"),
        None => {}
    }
    run.ended()
}

fn follow(run: &mut Run, a: &Agent, r: &mut Reader, live: usize) -> Option<u64> {
    let began = now();
    let mut quiet_since = Instant::now();
    let mut grew = true;
    let mut stopping: Option<Instant> = None;
    loop {
        if grew {
            let items: Vec<Item> = r.turns.get(live).map(|t| t.items.clone()).unwrap_or_default();
            for item in &items {
                let u = run.out.item(item);
                run.emit(u);
            }
        }
        if let Some(end) = r.turns.get(live).and_then(|t| t.end) {
            return Some(end);
        }
        if run.cancelled() {
            match stopping {
                _ if !run.halt.stopped() => return None,
                None => {
                    if !interrupt(run, a.pane(run.repo).as_ref()) {
                        return None;
                    }
                    stopping = Some(Instant::now() + run.pace.grace);
                }
                Some(until) if Instant::now() >= until => return None,
                Some(_) => {}
            }
        }
        std::thread::sleep(run.pace.poll);
        grew = r.read().unwrap_or(false);
        if grew {
            quiet_since = Instant::now();
        } else if quiet_since.elapsed() >= run.pace.quiet && a.hook_ended_since(run.repo, began) {
            return Some(r.offset);
        }
    }
}

fn unsend(repo: &Repo, id: &str, path: &Path, at: u64) {
    let here = Value::from(path.display().to_string());
    map::change(repo, id, |e| {
        if e.get("sent") == Some(&Value::from(at)) && e.get("sent_in") == Some(&here) {
            e.shift_remove("sent");
            e.shift_remove("sent_in");
        }
    });
}

pub fn interrupt(run: &mut Run, pane: Option<&crate::host::Agent>) -> bool {
    let why = match pane {
        Some(p) => match run.panes.interrupt(p) {
            Ok(()) => return true,
            Err(why) => why,
        },
        None => "it has no pane in Rex".into(),
    };
    run.note("unstopped", &format!("_Not stopped in Rex: {why}._"));
    false
}

fn one_line(item: &Item) -> bool {
    let text = match &item.kind {
        Kind::You { text } | Kind::Coordinator { text } | Kind::Chief { text } | Kind::News { text, .. } => text,
        _ => return false,
    };
    text.trim().lines().count() <= 1
}

pub fn turns(n: usize) -> String {
    match n {
        1 => "1 turn".into(),
        n => format!("{n} turns"),
    }
}

pub fn opened_by(t: &Turn) -> (&'static str, String) {
    let Some(item) = t.opener() else {
        return ("itself", String::new());
    };
    let (who, text) = match &item.kind {
        Kind::You { text } => ("you, in Rex", text.as_str()),
        Kind::Coordinator { text } => ("coordinator", text.as_str()),
        Kind::Chief { text } => ("chief", text.as_str()),
        Kind::News { text, .. } => ("bullpen", text.as_str()),
        _ => ("bullpen", "start from the brief"),
    };
    let first = text.trim().lines().next().unwrap_or("");
    (who, bullpen_core::task::clip(first, 120))
}

pub fn started_at(t: &Turn) -> String {
    t.items
        .first()
        .and_then(|i| parse(&i.at))
        .map_or(String::new(), |at| clock(at, None))
}

#[cfg(test)]
#[path = "tests/test_stream.rs"]
mod tests;
