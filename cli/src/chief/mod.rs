//! `chief`: the chief, one agent (Claude Code or Antigravity) for the machine that reads every
//! repository's state and delegates to each one's coordinator (docs/chief.md), in a Rex
//! session of its own (`chief`). `bullpen chief` goes to its pane, starting it when none
//! runs; `cmd+;` `h` runs it (lua/keys.lua). Its subcommands: `up` (`--here`), `tell`, `news`
//! (news/chief.rs), `guide`, and for its acts' safeguards (gate.rs) `asks`, `yes`, `no`, `log`
//! and `hold`.
//!
//! Where it runs is kept in <state>/chief.json (`record`: {"session", "block", "chat",
//! "chat_at", "started", "agent", "guide"}); its pane is in the pane index as ROLE, `chief`, and its label
//! is LABEL, which is its Claude Code name too. It runs in a folder of its own,
//! <state>/chief/. `ever` is a quick look, before `persons` reads the pane index, for
//! whether a chief was ever started with this state folder or the default one: when
//! neither has, no command is the chief's.

pub mod acts;
pub mod agy;
mod asks;
pub mod gate;
pub mod guide;
mod hold;
mod log;
pub mod replies;
pub mod rules;
mod start;
mod tell;
pub mod waits;
pub mod word;

use crate::args::{pos, value, Arg, Args, Nargs};
use crate::commands::Run;
use crate::rex::{alive, rex_focus, still_running};
use bullpen_core::json::{dumps, read_obj, s, Obj};
use bullpen_core::paths::{default_state, state};
use bullpen_core::{fail, Res};
use std::path::PathBuf;

pub const SESSION: &str = "chief";
pub const LABEL: &str = "bullpen: chief";
pub const ROLE: &str = "chief";
pub const FROM_CHIEF: &str = "Chief: ";

const SUBCOMMANDS: &[(&str, Run)] = &[
    ("up", start::cmd_up),
    ("tell", tell::cmd_tell),
    ("guide", guide::cmd_guide),
    ("news", crate::news::chief::cmd_news),
    ("asks", asks::cmd_asks),
    ("yes", asks::cmd_yes),
    ("no", asks::cmd_no),
    ("log", log::cmd_log),
    ("hold", hold::cmd_hold),
    ("replies", replies::cmd_replies),
];

const CHIEF: &[Arg] = &[
    pos(
        "command",
        Nargs::Maybe,
        "up: start it without going there (--here: make the agent in this pane the chief); tell: type a message to \
         it; guide: print its guide; news: its news, in its own pane; asks, yes A3, no A3: the acts it asks you \
         first about, and your answer; log: what it did and asked; hold (--release): stop its acts, and let them go \
         again; replies (R3): what the coordinators answered it",
    )
    .choices(&[
        "up", "tell", "guide", "news", "asks", "yes", "no", "log", "hold", "replies",
    ]),
    value(
        "--from",
        "BLOCK",
        "the pane the key was pressed in (lua/keys.lua passes it; not needed)",
    ),
    value(
        "--session",
        "SESSION",
        "the session the key was pressed in (not needed)",
    ),
];

pub fn cmd_chief(argv: &[String]) -> Res<i32> {
    if let Some((_, run)) = argv
        .first()
        .and_then(|w| SUBCOMMANDS.iter().find(|(name, _)| name == w))
    {
        return run(&argv[1..]);
    }
    Args::parse("chief", argv, CHIEF);
    let (rec, made) = match running_or_closed()? {
        Some(rec) => (rec, false),
        None => (start::start()?, true),
    };
    rex_focus(s(&rec, "session"), s(&rec, "block"))?;
    let what = if made { "started" } else { "focused" };
    println!("the chief {what}: {}", s(&rec, "block"));
    if made {
        start::say_unasked(&rec);
    }
    Ok(0)
}

pub fn folder() -> PathBuf {
    state().join("chief")
}

fn record_path() -> PathBuf {
    state().join("chief.json")
}

pub fn record() -> Obj {
    read_obj(&record_path()).ok().flatten().unwrap_or_default()
}

pub(crate) fn save(rec: &Obj) -> Res<()> {
    let _ = std::fs::create_dir_all(state());
    if let Err(e) = std::fs::write(record_path(), dumps(&serde_json::Value::Object(rec.clone())) + "\n") {
        return fail(format!("can't write {}: {e}", record_path().display()));
    }
    Ok(())
}

pub fn running() -> Res<Option<Obj>> {
    let rec = record();
    Ok(alive(s(&rec, "session"), s(&rec, "block"))?.then_some(rec))
}

/// running, before starting the chief: a pane of the chief's that a Rex restart brought
/// back as a bare shell (it didn't resume Claude Code) is closed, and it isn't running.
pub fn running_or_closed() -> Res<Option<Obj>> {
    let rec = record();
    Ok(still_running(s(&rec, "session"), s(&rec, "block"), LABEL)?.then_some(rec))
}

pub fn runs() -> Res<bool> {
    Ok(ever() && running()?.is_some())
}

pub fn started_here() -> bool {
    record_path().exists()
}

pub fn hear(repo: &bullpen_core::Repo, about: &str, kind: crate::news::kind::Kind, line: &str) {
    if let Err(e) = crate::news::chief::for_the_chief(repo, about, kind, line, &[]) {
        eprintln!("bullpen: the chief wasn't told ({e}): {line}");
    }
}

pub fn ever() -> bool {
    record_path().exists() || default_state().join("chief.json").exists()
}

#[cfg(test)]
#[path = "tests/test_chief.rs"]
mod tests;
