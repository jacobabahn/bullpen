//! `chief`: the chief, one Claude Code agent for the machine that reads every
//! repository's state and delegates to each one's coordinator (docs/chief.md), in a Rex
//! session of its own (`chief`). `bullpen chief` goes to its pane, starting it when none
//! runs; `cmd+;` `h` runs it (lua/keys.lua). Its subcommands: `up` (`--here`), `tell`, `news`
//! (news/chief.rs), `guide`, and for its acts' safeguards (gate.rs) `asks`, `yes`, `no`, `log`
//! and `hold`.
//!
//! Where it runs is kept in <state>/chief.json (`record`: {"session", "block", "chat",
//! "chat_at", "started"}); its pane is in the pane index as ROLE, `chief`, and its label
//! is LABEL, which is its Claude Code name too. It runs in a folder of its own,
//! <state>/chief/. `ever` is a quick look, before `persons` reads the pane index, for
//! whether a chief was ever started with this state folder or the default one: when
//! neither has, no command is the chief's.

pub mod acts;
mod asks;
pub mod gate;
mod guide;
mod hold;
mod log;
pub mod rules;
mod start;
mod tell;

use crate::args::{pos, value, Arg, Args, Nargs};
use crate::commands::Run;
use crate::rex::{alive, rex_focus};
use bullpen_core::json::{dumps, read_obj, s, Obj};
use bullpen_core::paths::{default_state, state};
use bullpen_core::{fail, Res};
use std::path::PathBuf;

pub const SESSION: &str = "chief";
pub const LABEL: &str = "bullpen: chief";
pub const ROLE: &str = "chief";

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
];

const CHIEF: &[Arg] = &[
    pos(
        "command",
        Nargs::Maybe,
        "up: start it without going there (--here: make the agent in this pane the chief); tell: type a message to \
         it; guide: print its guide; news: its news, in its own pane; asks, yes A3, no A3: the acts it asks you \
         first about, and your answer; log: what it did and asked; hold (--release): stop its acts, and let them go \
         again",
    )
    .choices(&["up", "tell", "guide", "news", "asks", "yes", "no", "log", "hold"]),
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
    let (rec, made) = match running()? {
        Some(rec) => (rec, false),
        None => (start::start()?, true),
    };
    rex_focus(s(&rec, "session"), s(&rec, "block"))?;
    let what = if made { "started" } else { "focused" };
    println!("the chief {what}: {}", s(&rec, "block"));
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

pub fn runs() -> Res<bool> {
    Ok(ever() && running()?.is_some())
}

pub fn started_here() -> bool {
    record_path().exists()
}

/// Tell the chief something of its own acts and asks: typed into its pane, as
/// `bullpen · LINE`, when it's running and nothing is half-typed there or a menu up.
/// The chief's news digest (docs/prd/mission-web.md, M5) is where these belong; the log
/// has each of them meanwhile.
pub fn hear(line: &str) {
    let Ok(Some(rec)) = running() else { return };
    let agent = crate::host::Agent::on_rex(s(&rec, "session"), s(&rec, "block"));
    if matches!(agent.holds(), Ok(None)) {
        let _ = agent.tell(&format!("{}{line}", crate::news::NEWS_MARK));
    }
}

pub fn ever() -> bool {
    record_path().exists() || default_state().join("chief.json").exists()
}

#[cfg(test)]
#[path = "tests/test_chief.rs"]
mod tests;
