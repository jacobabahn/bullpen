//! The chief's news (docs/news.md, The chief's news): a digest of every repository's
//! news.log, read through the chief's own cursors (chief_digest.rs), never a coordinator's.
//! Its waiter is parked by a Stop hook in the chief's folder (chief_waiter.rs, `install_hook`),
//! and the watcher's `_wake_check` types what no waiter took (chief_backstop.rs).
//! `bullpen chief news [--follow]` prints it in the chief's own pane.
//!
//! Some lines are the chief's alone (`[chief]` in news.log, which no coordinator reads,
//! `for_the_chief`): a coordinator blocked at a prompt for a minute (`_coordinator_blocked`,
//! from the watcher), a coordinator gone (`gone`, when bullpen drops one whose pane
//! closed), a coordinator's answer (chief/replies.rs), a job's end (chief/jobs.rs), the person's
//! answer to an ask and the brake (chief::hear).

use super::chief_digest as digest;
use super::chief_waiter as waiter;
use super::kind::{Chief, Kind};
use super::read::news_size;
use super::NEWS_MARK;
use crate::args::{flag, pos, value, Arg, Args, Nargs, SUPPRESS};
use crate::coordinators::coordinator_at;
use bullpen_core::paths::self_bin;
use bullpen_core::repo::lookup_block;
use bullpen_core::text::{shell_join, squash};
use bullpen_core::timeutil::{iso_now, now};
use bullpen_core::{fail, Repo, Res};
use std::io::Write;
use std::path::PathBuf;

pub(super) fn folder() -> PathBuf {
    crate::chief::folder()
}

pub fn started_here() -> bool {
    crate::chief::started_here()
}

pub fn before_logged(repo: &Repo) -> Res<()> {
    if started_here() && digest::cursor(repo).is_none() {
        digest::start_at(repo, news_size(repo))?;
    }
    Ok(())
}

pub fn wakes_maybe(chief: Chief) -> bool {
    started_here() && chief == Chief::Wakes
}

pub fn for_the_chief(repo: &Repo, about: &str, kind: Kind, text: &str, more: &[String]) -> Res<()> {
    if !started_here() {
        return Ok(());
    }
    std::fs::create_dir_all(&repo.dir)?;
    before_logged(repo)?;
    let mut line = format!(
        "{} [{}] {about} {}: {NEWS_MARK}{}\n",
        iso_now(),
        crate::chief::ROLE,
        kind.event(),
        squash(text)
    );
    for l in more {
        line += &format!("\t{}\n", l.replace(['\n', '\r'], " "));
    }
    super::append(&repo.dir.join("news.log"), &line)?;
    super::touch(&super::wake::wake_due_path())
}

pub fn gone(repo: &Repo, cid: &str) -> Res<()> {
    let text = format!(
        "{cid} of {} is gone: its pane closed, so bullpen dropped it. Tell the person: `bullpen up` in {} starts one \
         again",
        repo.name(),
        repo.root_str()
    );
    for_the_chief(repo, cid, Kind::CoordinatorGone, &text, &[])
}

const BLOCKED: &[Arg] = &[pos("block", Nargs::One, ""), pos("msg", Nargs::Maybe, "")];

pub fn cmd_coordinator_blocked(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_coordinator_blocked", argv, BLOCKED);
    let block = a.arg("block").unwrap_or("");
    let Some((repo, _)) = lookup_block(Some(block))? else {
        return Ok(0);
    };
    let Some(cid) = coordinator_at(&repo, block, false).map(|c| bullpen_core::json::s(c, "id").to_string()) else {
        return Ok(0);
    };
    let text = match a.arg("msg").map(str::trim).filter(|m| !m.is_empty()) {
        Some(msg) => format!("{cid} is blocked at a prompt: {msg}"),
        None => format!("{cid} is blocked at a prompt"),
    };
    for_the_chief(&repo, &cid, Kind::CoordinatorBlocked, &text, &[])?;
    Ok(0)
}

pub fn install_hook() -> Res<()> {
    let path = folder().join(super::hook::FILE);
    let mut settings = super::hook::read(&path)?.unwrap_or_default();
    let me = vec![
        self_bin().display().to_string(),
        "chief".into(),
        "news".into(),
        "--wake".into(),
    ];
    if super::hook::put(&mut settings, &shell_join(&crate::rex::with_state(&me)))? {
        super::hook::write(&path, &settings)?;
    }
    Ok(())
}

const NEWS: &[Arg] = &[
    flag("--follow", "keep running and print each digest as it comes"),
    flag(
        "--wake",
        "for the chief's Stop hook: wait for its news, then print it to stderr and exit 2, which wakes it",
    ),
    flag(
        "--wait",
        "for an Antigravity chief: wait for its news, print it and end, which wakes it (run it in the background)",
    ),
    value("--every", "EVERY", SUPPRESS),
    value("--timeout", "SECONDS", SUPPRESS),
];

pub fn cmd_news(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief news", argv, NEWS);
    let seconds = |name: &str, or: f64| a.opt(name).and_then(|e| e.trim().parse::<f64>().ok()).unwrap_or(or);
    if a.flag("--wake") {
        return waiter::cmd_wake(seconds("--every", 1.0), seconds("--timeout", super::waiter::TIMEOUT));
    }
    if a.flag("--wait") {
        return waiter::cmd_wait(
            seconds("--every", 1.0),
            seconds("--timeout", super::waiter::NO_HOOK_TIMEOUT),
        );
    }
    if !crate::persons::chief_here() {
        return fail(
            "this isn't the chief's pane: its news is read there (`bullpen news --recent --all-repos` shows the news \
             of every repository anywhere)",
        );
    }
    let follow = a.flag("--follow");
    let Some(_lock) = bullpen_core::lock::take(&waiter::lock_path(), follow)? else {
        return fail("the chief's news is being read already (`bullpen chief news --follow` is running)");
    };
    loop {
        let read = digest::unread()?;
        if let Some(said) = digest::digest(&read, now()) {
            let guide = crate::chief::guide::change();
            let said = guide.as_ref().map_or(said.clone(), |g| format!("{said}\n{}", g.said));
            let mut out = std::io::stdout().lock();
            if writeln!(out, "{said}").and_then(|_| out.flush()).is_err() {
                return Ok(0);
            }
            guide.iter().for_each(crate::chief::guide::given);
        }
        digest::moved(&read)?;
        if !follow {
            return Ok(0);
        }
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds("--every", 0.5)));
    }
}
