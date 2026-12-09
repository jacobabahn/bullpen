//! Antigravity's (`agy`) usage limits, for limit.rs's `limit_hit`: what its turn ended with
//! (the error its conversation ends with, else, for a turn that failed or went idle, a line of
//! the last of its screen that is one of its errors: "Error:" or "Error (", as "Error (429):
//! ...", or one of its own sentences whole, `ERRORS`, as its answer may quote them; never Rex's
//! message for its pane, which is the name it gave its task) said in its own words (agy 1.5.27:
//! "You have exhausted your quota on this model.", "5-hour usage limit reached", a 429's
//! "Resource has been exhausted"), the model it holds (the agent's own `--model`, else the ID
//! `agy models` lists for the name its footer shows, else none: every Antigravity agent), and
//! when it resets ("reset after 2h31m14s", "try again in a minute", "until <time>", else a
//! rolling 5-hour limit's 5 hours). docs/usage-limit.md (Antigravity's limits) has what was
//! seen and what wasn't.

use crate::limit::{limit_reset, Hit, LIMIT_STATES};
use crate::rex::{has_filled_lines, read_enough, Format, Read};
use bullpen_core::chat::{self, agy, Agent};
use bullpen_core::json::{obj, s, Obj};
use bullpen_core::limit::{agy_id, agy_scope};
use bullpen_core::proc::quiet;
use bullpen_core::task::{clip, is_antigravity, model_in};
use bullpen_core::text::{splitlines, squash, strip};
use bullpen_core::timeutil::{now, parse, Stamp};
use bullpen_core::{Repo, Res};
use chrono::Duration;
use std::path::Path;
use std::process::Command;

const SAYS: [&str; 7] = [
    "exhausted your quota",
    "exhausted your capacity",
    "usage limit reached",
    "out of quota",
    "resource has been exhausted",
    "resource_exhausted",
    "experiencing high traffic",
];
const ERRORS: [&str; 5] = [
    "you have exhausted your",
    "5-hour usage limit reached",
    "5-hour third-party usage limit reached",
    "our servers are experiencing high traffic",
    "resource has been exhausted",
];
const SCREEN_STATES: [&str; 2] = ["error", "idle"];
const LINES: usize = 15;
const MODELS_FOR: u64 = 20;
const ROLLING: &str = "5-hour";
const AFTER: [&str; 6] = [
    "reset after ",
    "resets after ",
    "reset in ",
    "resets in ",
    "try again in ",
    "retry in ",
];

pub fn says_limit(text: &str) -> bool {
    let lower = text.to_lowercase();
    SAYS.iter().any(|w| lower.contains(w))
}

pub fn found(repo: &Repo, t: &Obj, who: &str, pane: (&str, &str), state: &str, seen: Option<&str>) -> Res<Option<Hit>> {
    if !LIMIT_STATES.contains(&state) {
        return Ok(None);
    }
    let (session, block) = pane;
    let ended = transcript(repo, t, who)
        .and_then(|f| agy::ended_in_error(&f))
        .filter(|e| says_limit(e));
    let how = Read {
        format: Format::Text,
        check: false,
    };
    let screen = read_enough(session, block, how, |s| has_filled_lines(s, LINES))?.stdout;
    let read = SCREEN_STATES.contains(&state);
    let text = ended.or_else(|| on_screen(&screen).filter(|_| read));
    let Some(text) = text
        .map(|t| clip(&squash(&t), 200))
        .filter(|t| Some(t.as_str()) != seen)
    else {
        return Ok(None);
    };
    let record = if who == "reviewer" { obj(t, "review") } else { t };
    let own = Some(s(record, "model")).filter(|m| !m.is_empty()).map(String::from);
    let model = own
        .or_else(|| command_model(repo, t, who))
        .or_else(|| footer_model(&screen).and_then(|name| id_of(repo, t, &name)));
    let resets = reset(&text, now());
    Ok(Some(Hit {
        scope: agy_scope(model.as_deref()),
        resets,
        text,
    }))
}

fn transcript(repo: &Repo, t: &Obj, who: &str) -> Option<std::path::PathBuf> {
    let id = s(t, "id").to_string();
    let (whose, review) = match who {
        "reviewer" => (Agent::Reviewer(id), true),
        _ => (Agent::Worker(id), false),
    };
    let recorded = chat::recorded(t, review);
    let found = agy::find(
        &agy::brain(),
        recorded,
        Path::new(s(t, "worktree")),
        &whose,
        &repo.dir,
        None,
    );
    found.ok().map(|(file, _)| file)
}

fn id_of(repo: &Repo, t: &Obj, display: &str) -> Option<String> {
    let cmd = crate::start::launch::worker_command(repo, t);
    let program = cmd
        .first()
        .filter(|_| is_antigravity(&cmd))
        .map_or("agy", String::as_str);
    let mut models = Command::new(program);
    models.arg("models");
    let listed = quiet(models, MODELS_FOR).ok().filter(|d| d.ok())?;
    agy_id(&listed.stdout, display)
}

fn command_model(repo: &Repo, t: &Obj, who: &str) -> Option<String> {
    match who {
        "reviewer" => None,
        _ => model_in(&crate::start::launch::worker_command(repo, t)),
    }
}

fn on_screen(screen: &str) -> Option<String> {
    let lines: Vec<&str> = splitlines(screen)
        .into_iter()
        .map(strip)
        .filter(|l| !l.is_empty())
        .collect();
    let lines = &lines[lines.len().saturating_sub(LINES)..];
    let is_error = |l: &&str| {
        let lower = l.to_lowercase();
        let error = lower.strip_prefix("error");
        let marked = error.is_some_and(|rest| rest.starts_with(':') || rest.trim_start().starts_with('('));
        (marked || ERRORS.iter().any(|e| lower.starts_with(e))) && says_limit(l)
    };
    let at = lines.iter().rposition(is_error)?;
    Some(lines[at..(at + 2).min(lines.len())].join(" "))
}

pub fn footer_model(screen: &str) -> Option<String> {
    let lines = splitlines(screen);
    let footer = lines.iter().rev().map(|l| strip(l)).find(|l| !l.is_empty())?;
    let (_, right) = footer.rsplit_once("  ")?;
    let named = |part: &&str| part.starts_with(|c: char| c.is_ascii_uppercase()) && part.contains(' ');
    right.split(" · ").map(str::trim).find(named).map(String::from)
}

pub fn reset(text: &str, at: Stamp) -> Option<Stamp> {
    let lower = text.to_ascii_lowercase();
    let after = AFTER.iter().find_map(|w| lower.split_once(w).map(|(_, rest)| rest));
    if let Some(wait) = after.and_then(duration) {
        return Some(at + wait);
    }
    let from = lower.find("until ").map(|i| i + "until ".len());
    let until = from.map(|i| text[i..].split_whitespace().next().unwrap_or(""));
    if let Some(when) = until.and_then(|w| parse(w.trim_end_matches(['.', ';', ',']))) {
        return Some(when);
    }
    limit_reset(text, Some(at)).or_else(|| lower.contains(ROLLING).then(|| at + Duration::hours(5)))
}

fn duration(text: &str) -> Option<Duration> {
    let mut total = Duration::zero();
    let mut rest = text.trim_start();
    let mut any = false;
    loop {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (n, after) = match digits {
            0 if rest.starts_with("a ") || rest.starts_with("an ") => (1, rest.split_once(' ')?.1),
            0 => break,
            _ => (rest[..digits].parse::<i64>().ok()?, &rest[digits..]),
        };
        let after = after.trim_start();
        let unit_len = after.len() - after.trim_start_matches(|c: char| c.is_ascii_alphabetic()).len();
        let seconds = match &after[..unit_len] {
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            _ => break,
        };
        total += Duration::seconds(n * seconds);
        any = true;
        rest = after[unit_len..]
            .trim_start_matches([' ', ','])
            .trim_start_matches("and ");
    }
    any.then_some(total)
}

#[cfg(test)]
#[path = "tests/test_limit_agy.rs"]
mod tests;
