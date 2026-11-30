//! doctor's `news`: with news by `wake`, the hook that parks the waiter is in place
//! (news/hook.rs) and has what it needs; with any other news, none of it is left over.

use super::{Check, DoctorCheck, Fix, Fixer};
use crate::coordinators::{alive, coordinators};
use crate::news::hook::{self, AGY_FILE, FILE};
use crate::news::wake::{has_waiter, paused};
use bullpen_core::json::s;
use bullpen_core::proc::run;
use bullpen_core::Repo;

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

pub fn check_news(repo: Option<&Repo>, why_not: Option<&str>) -> Check {
    let Some(repo) = repo else {
        return Ok((
            "skip",
            format!("can't tell: {}", why_not.unwrap_or("not in a git repository")),
        ));
    };
    let mode = repo.cfg_str("news");
    let settings = hook::read(&hook::path(repo));
    let agy_hooks = hook::read_agy(&hook::agy_path(repo));
    let left_claude = settings
        .as_ref()
        .ok()
        .and_then(Option::as_ref)
        .is_some_and(|st| !hook::found(st).is_empty());
    let left_agy = agy_hooks
        .as_ref()
        .ok()
        .and_then(Option::as_ref)
        .is_some_and(|st| !hook::found_agy(st).is_empty());
    if mode != "wake" {
        if left_claude || left_agy {
            let which = match (left_claude, left_agy) {
                (true, true) => format!("{FILE} and {AGY_FILE}"),
                (true, false) => FILE.into(),
                (false, true) => AGY_FILE.into(),
                (false, false) => unreachable!(),
            };
            return Ok((
                "fail",
                format!(
                    "news is `{mode}`, but {which} still has bullpen's news hook: `bullpen doctor --fix` removes it"
                ),
            ));
        }
        if mode == "monitor" && !hook::claude(repo) {
            let runs = hook::program(repo).map_or("nothing".to_string(), |p| format!("`{p}`"));
            return Ok((
                "fail",
                format!(
                    "news is `monitor`, which needs Claude Code's Monitor tool, and this repo's coordinator_cmd \
                     runs {runs}: use `bullpen config --news type`"
                ),
            ));
        }
        return Ok(("skip", format!("news is `{mode}`: no hook to check")));
    }
    let mut wrong = Vec::new();
    if let Some(why) = hook::refusal(repo) {
        wrong.push(why);
    }
    let is_agy = hook::antigravity(repo);
    if is_agy {
        if left_claude {
            wrong.push(format!(
                "{FILE} still has bullpen's Claude news hook: `bullpen doctor --fix` removes it"
            ));
        }
        match agy_hooks {
            Err(e) => wrong.push(format!("{e}: fix the file, then `bullpen up` writes the hook")),
            Ok(None) => wrong.push(format!("{AGY_FILE} isn't there: `bullpen up` writes it")),
            Ok(Some(st)) => {
                let (found, command) = (hook::found_agy(&st), hook::command(repo));
                if found.is_empty() {
                    wrong.push(format!("the news hook isn't in {AGY_FILE}: `bullpen up` writes it"));
                } else if !hook::current_agy(&st, &command) {
                    let runs = found.iter().find(|(_, c)| *c != command).map(|(_, c)| c.as_str());
                    wrong.push(match runs {
                        Some(c) => {
                            format!("the news hook in {AGY_FILE} runs `{c}`, not `{command}`: `bullpen up` fixes it")
                        }
                        None => {
                            format!("the news hook in {AGY_FILE} isn't as bullpen writes it: `bullpen up` fixes it")
                        }
                    });
                }
                if !hook::ignored_file(repo, AGY_FILE)? {
                    wrong.push(format!(
                        "git doesn't ignore {AGY_FILE} (a committed file isn't ignored: `git rm --cached {AGY_FILE}`; \
                         else `bullpen up` adds it to .git/info/exclude)"
                    ));
                }
            }
        }
    } else {
        if left_agy {
            wrong.push(format!(
                "{AGY_FILE} still has bullpen's Antigravity news hook: `bullpen doctor --fix` removes it"
            ));
        }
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
                        Some(c) => {
                            format!("the news hook in {FILE} runs `{c}`, not `{command}`: `bullpen up` fixes it")
                        }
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
        if is_agy {
            format!("by wake: the hook is in {AGY_FILE} (Stop)")
        } else {
            format!("by wake: the hook is in {FILE} ({})", hook::EVENTS.join(", "))
        },
    ))
}

#[cfg(test)]
#[path = "tests/test_news.rs"]
mod tests;
