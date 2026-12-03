//! What the chief may run from its pane: the commands that read every repository's
//! state, `say` to delegate to a coordinator, and its own `chief` (READS). Any other
//! command run there is refused before it does anything (`check`, from main.rs), and so
//! is each of the person's acts that `persons::check` guards (`refuse`): the chief can't
//! act yet. bullpen's own internal commands (`_...`) are never refused.
//!
//! A command that only reads may still have a flag that changes something (`doctor
//! --fix`, `issues --now`, `issue --score`, `rules --edit`, `diff --pane`): those flags
//! are refused (`never`). A `later` that adds an item is refused by backlog's `add`, and
//! one that changes an item by `persons::check`. `news` reads a
//! coordinator's news and moves its cursor, so only `news --recent` is the chief's.
//! The chief's acts and their safeguards (docs/prd/mission-web.md, M6) take the place of
//! `refuse` for the acts it will be let do.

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
    if name.starts_with('_') || may(name, argv) || !crate::persons::chief_here() {
        return Ok(());
    }
    refuse(&format!("running `bullpen {name}`"))
}

pub fn refuse(doing: &str) -> Res<()> {
    fail(format!(
        "not {doing}: this is the chief's pane, and the chief can't act yet. It reads every repository and \
         delegates work to their coordinators with `bullpen say --repo REPO`; what only the person decides, it \
         says in its chat for the person to do"
    ))
}

#[cfg(test)]
#[path = "tests/test_acts.rs"]
mod tests;
