//! What the chief may run from its pane: the commands that read every repository's
//! state, `say` to delegate to a coordinator, its own `chief` (READS), and the acts on
//! what waits on the person (ACTS), each held to its safeguards by gate.rs. Any other
//! command run there is refused before it does anything (`check`, from main.rs), and so
//! is each of the person's acts that `persons::check` guards outside ACTS (`refuse`).
//! bullpen's own internal commands (`_...`) are never refused.
//!
//! A command that only reads may still have a flag that changes something (`doctor
//! --fix`, `issues --now`, `issue --score`, `rules --edit`, `diff --pane`): those flags
//! are refused (`never`). A `later` that adds an item is refused by backlog's `add`, and
//! one that changes an item by `persons::check`. `news` reads a
//! coordinator's news and moves its cursor, so only `news --recent` is the chief's.

use bullpen_core::{fail, Res};

struct Read {
    name: &'static str,
    needs: Option<&'static str>,
    never: &'static [&'static str],
}

const fn read(name: &'static str) -> Read {
    Read {
        name,
        needs: None,
        never: &[],
    }
}

const READS: &[Read] = &[
    read("repos"),
    read("ls"),
    read("show"),
    Read {
        never: &["--pane", "--session"],
        ..read("diff")
    },
    read("prompt"),
    read("peek"),
    read("stats"),
    read("later"),
    Read {
        never: &["--score", "--why", "--area", "--brief-file"],
        ..read("issue")
    },
    Read {
        never: &["--edit"],
        ..read("rules")
    },
    read("guide"),
    read("say"),
    read("chief"),
    Read {
        never: &["--now"],
        ..read("issues")
    },
    Read {
        never: &["--fix"],
        ..read("doctor")
    },
    Read {
        needs: Some("--recent"),
        ..read("news")
    },
];

/// The chief's acts: what waits on the person, done on the person's word.
pub const ACTS: &[&str] = &[
    "accept", "close", "drop", "revert", "answer", "reply", "start", "resume",
];

pub fn may(name: &str, argv: &[String]) -> bool {
    let Some(r) = READS.iter().find(|r| r.name == name) else {
        return false;
    };
    let given = |flag: &str| argv.iter().take_while(|a| *a != "--").any(|a| names(a, flag));
    r.needs.is_none_or(given) && !r.never.iter().any(|f| given(f))
}

fn names(arg: &str, flag: &str) -> bool {
    let arg = arg.split('=').next().unwrap_or("");
    arg.len() > 2 && arg.starts_with("--") && flag.starts_with(arg)
}

pub fn check(name: &str, argv: &[String]) -> Res<()> {
    if name.starts_with('_') || may(name, argv) || ACTS.contains(&name) || !crate::persons::chief_here() {
        return Ok(());
    }
    super::gate::refused_outright(name, argv, NOT_ITS);
    refuse(&format!("running `bullpen {name}`"))
}

const NOT_ITS: &str = "that isn't the chief's to do";

pub fn refuse(doing: &str) -> Res<()> {
    fail(format!(
        "not {doing}: this is the chief's pane, and {NOT_ITS}. It reads every repository, delegates work to \
         their coordinators with `bullpen say --repo REPO`, and acts only on what waits on the person ({}), \
         on the person's word",
        ACTS.join(", ")
    ))
}

#[cfg(test)]
#[path = "tests/test_acts.rs"]
mod tests;
