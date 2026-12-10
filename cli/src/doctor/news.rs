//! doctor's `news`: with news by `wake`, the hook that parks the waiter is in place
//! (news/hook.rs) and has what it needs; with any other news, none of it is left over.

use super::{Check, DoctorCheck, Fix, Fixer};
use crate::agy_hooks::{self, Hooks};
use crate::coordinators::{alive, coordinators};
use crate::news::hook::{self, FILE};
use crate::news::wake::{has_waiter, paused};
use crate::opencode_plugin::OPENCODE;
use bullpen_core::json::{s, Obj};
use bullpen_core::proc::run;
use bullpen_core::{Repo, Res};

pub(super) const CHECKS: &[DoctorCheck] = &[NEWS];

/// The Claude Code version the hook was checked on (asyncRewake on Stop and StopFailure).
pub const CLAUDE_AT_LEAST: (u64, u64, u64) = (2, 1, 325);

/// The first `x.y.z` in what `claude --version` says ("2.1.325 (Claude Code)").
pub fn version_in(text: &str) -> Option<(u64, u64, u64)> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find_map(|word| {
            let mut parts = word.split('.').map(str::parse::<u64>);
            match (parts.next()?, parts.next()?, parts.next()?) {
                (Ok(a), Ok(b), Ok(c)) => Some((a, b, c)),
                _ => None,
            }
        })
}

/// "Claude Code 2.1.300 is older than ...", if the coordinator's program says a version
/// and it is. One that can't be asked isn't a problem of the hook's.
fn too_old(repo: &Repo) -> Option<String> {
    if !hook::claude(repo) {
        return None; // another program's version says nothing
    }
    let said = run(&[hook::program(repo)?.as_str(), "--version"], false).ok()?;
    let v = version_in(&said.stdout).filter(|v| *v < CLAUDE_AT_LEAST)?;
    let (a, b, c) = CLAUDE_AT_LEAST;
    Some(format!(
        "Claude Code {}.{}.{} is older than {a}.{b}.{c}, the version the hook was checked on: update it",
        v.0, v.1, v.2
    ))
}

/// Seconds after a turn's end before a missing waiter counts: the hook is just starting.
const PARKS_WITHIN: f64 = 10.0;

/// Has the coordinator been idle a moment, by its host's status of it (as `check` asks
/// it)? With no status it isn't known, so not said. The host is asked, not the watcher's
/// `doing/` note, which may lag it by a few seconds.
fn idle(c: &bullpen_core::json::Obj) -> bool {
    let Some(status) = crate::host::Agent::of(c).status().ok().flatten() else {
        return false;
    };
    let since = s(&status, "updated_at");
    matches!(s(&status, "state"), "idle" | "done")
        && (since.is_empty() || bullpen_core::timeutil::seconds_since(since, None) >= PARKS_WITHIN)
}

/// The running, idle coordinators with no waiter (and no pause): each hears its news by
/// typing until its next turn ends.
fn unwatched(repo: &Repo) -> Vec<String> {
    let mut out = Vec::new();
    for c in coordinators(repo) {
        let cid = s(c, "id");
        let is_idle = || idle(c);
        if !paused(repo, cid) && !has_waiter(repo, cid) && alive(Some(c)).unwrap_or(false) && is_idle() {
            out.push(cid.to_string());
        }
    }
    out
}

const NEWS: DoctorCheck = DoctorCheck {
    name: "news",
    slow: true,
    run: |c| check_news(c.repo, c.why_not),
    fix: Some(Fix {
        help: "the news hook in .claude/settings.local.json (written with `config --news wake`, removed with \
               any other news)",
        run: Fixer::InRepo {
            left: "the news hook as it was",
            run: |repo| Ok(hook::sync(repo)?.into_iter().collect()),
        },
    }),
    ..DoctorCheck::NEW
};

/// What's wrong with the hook in Claude Code's settings.
fn claudes_wrong(repo: &Repo, settings: Res<Option<Obj>>) -> Res<Vec<String>> {
    let mut wrong = Vec::new();
    match settings {
        Err(e) => wrong.push(format!("{e}: fix the file, then `bullpen up` writes the hook")),
        Ok(None) => wrong.push(format!("{FILE} isn't there: `bullpen up` writes the hook")),
        Ok(Some(st)) => {
            let (found, command) = (hook::found(&st), hook::command(repo));
            if found.is_empty() {
                wrong.push(format!("the news hook isn't in {FILE}: `bullpen up` writes it"));
            } else if !hook::current(&st, &command) {
                let runs = found.iter().find(|(_, c)| *c != command).map(|(_, c)| c.as_str());
                wrong.push(match runs {
                    Some(c) => format!("the news hook in {FILE} runs `{c}`, not `{command}`: `bullpen up` fixes it"),
                    None => format!("the news hook in {FILE} isn't as bullpen writes it: `bullpen up` fixes it"),
                });
            }
            if !hook::ignored(repo)? {
                wrong.push(format!(
                    "git doesn't ignore {FILE} (a committed file isn't ignored: `git rm --cached {FILE}`; else \
                     `bullpen up` adds it to .git/info/exclude)"
                ));
            }
        }
    }
    Ok(wrong)
}

/// How a hook that's left goes: not by bullpen from a file of Antigravity's or OpenCode's it doesn't change.
fn removes(repo: &Repo, from: Option<&Hooks>) -> String {
    match from.and_then(|h| h.refusal(&repo.root)) {
        Some(why) => format!("{why}: take {} out of it yourself", agy_hooks::NEWS),
        None => "`bullpen doctor --fix` removes it".into(),
    }
}

/// What's wrong with the hook in Antigravity's or OpenCode's file.
fn waits_wrong(repo: &Repo, h: &Hooks) -> Res<Vec<String>> {
    let file = h.file;
    let command = hook::stop_command(repo);
    Ok(match h.found(&repo.root, agy_hooks::NEWS) {
        Err(e) => vec![format!("{e}: fix the file, then `bullpen up` writes the hook")],
        Ok(None) => vec![format!("the news hook isn't in {file}: `bullpen up` writes it")],
        Ok(_) if !h.current(&repo.root, agy_hooks::NEWS, &command)? => {
            vec![format!(
                "the news hook in {file} isn't as bullpen writes it: `bullpen up` fixes it"
            )]
        }
        Ok(_) if !h.ignored(&repo.root)? => {
            vec![format!(
                "git doesn't ignore {file}: `bullpen up` adds it to .git/info/exclude"
            )]
        }
        Ok(_) => Vec::new(),
    })
}

pub fn check_news(repo: Option<&Repo>, why_not: Option<&str>) -> Check {
    let Some(repo) = repo else {
        return Ok((
            "skip",
            format!("can't tell: {}", why_not.unwrap_or("not in a git repository")),
        ));
    };
    let mode = repo.cfg_str("news");
    let settings = hook::read(&hook::path(repo));
    let claudes = matches!(&settings, Ok(Some(st)) if !hook::found(st).is_empty());
    let has = |h: &Hooks| matches!(h.found(&repo.root, agy_hooks::NEWS), Ok(Some(_)));
    let theirs: Vec<&Hooks> = [&agy_hooks::AGY, &OPENCODE].into_iter().filter(|h| has(h)).collect();
    if mode != "wake" {
        let left: Vec<&str> = claudes
            .then_some(FILE)
            .into_iter()
            .chain(theirs.iter().map(|h| h.file))
            .collect();
        if !left.is_empty() {
            return Ok((
                "fail",
                format!(
                    "news is `{mode}`, but {} still has bullpen's news hook: {}",
                    left.join(" and "),
                    removes(repo, theirs.first().copied())
                ),
            ));
        }
        if mode == "monitor" && hook::waits(repo) {
            return Ok(("fail", crate::news::agy::NO_MONITOR.into()));
        }
        return Ok(("skip", format!("news is `{mode}`: no hook to check")));
    }
    let mut wrong = Vec::new();
    if let Some(why) = hook::refusal(repo) {
        wrong.push(why);
    }
    let own = hook::hooks(repo);
    match own {
        Some(h) => wrong.extend(waits_wrong(repo, h)?),
        None => wrong.extend(claudes_wrong(repo, settings)?),
    }
    let others = theirs.iter().filter(|h| own.is_none_or(|o| o.file != h.file));
    let others: Vec<(&str, Option<&Hooks>)> = others
        .map(|h| (h.file, Some(*h)))
        .chain((claudes && own.is_some()).then_some((FILE, None)))
        .collect();
    for (file, from) in others {
        wrong.push(format!(
            "{file} still has bullpen's news hook for another agent: {}",
            removes(repo, from)
        ));
    }
    wrong.extend(too_old(repo));
    let unwatched = unwatched(repo);
    if !unwatched.is_empty() && wrong.is_empty() {
        let (it, its) = if unwatched.len() == 1 {
            ("it hears", "its")
        } else {
            ("they hear", "their")
        };
        wrong.push(format!(
            "{} idle with no news waiter: {it} news by typing until {its} next turn (say anything to start one; \
             if a turn's end leaves no waiter, the hook doesn't run in that session: `/hooks` there lists it)",
            match unwatched.as_slice() {
                [one] => format!("{one} is"),
                many => format!("{} are", many.join(", ")),
            }
        ));
    }
    if !wrong.is_empty() {
        return Ok(("fail", wrong.join("; ")));
    }
    Ok((
        "ok",
        match own {
            Some(h) => format!("by wake: the hook is in {} (Stop)", h.file),
            None => format!("by wake: the hook is in {FILE} ({})", hook::EVENTS.join(", ")),
        },
    ))
}

#[cfg(test)]
#[path = "tests/test_news.rs"]
mod tests;
