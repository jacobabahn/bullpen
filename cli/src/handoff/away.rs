//! What a coordinator's agent is told when it resumes its own conversation after a
//! handoff: one compact "while you were away" message, the news for it since it stepped
//! down (`news_cursor`, the news log's size then), the open tasks now, and a pointer to
//! handoff.md; and what a new conversation is told after the usual first message.

use super::note::{news_line, news_since};
use crate::news::NEWS_MARK;
use bullpen_core::json::{s, Obj};
use bullpen_core::task::{is_closed, status_words};
use bullpen_core::timeutil::{clock, parse};
use bullpen_core::{Repo, Res};
use serde_json::Value;
use std::path::Path;

const SHOWN: usize = 8;

pub fn message(repo: &Repo, cid: &str, meanwhile: &str, saved: &Obj, note: &Path, follow: &str) -> Res<String> {
    let since = parse(s(saved, "stepped_down_at")).map_or("earlier".to_string(), |t| clock(t, None));
    let mut out = vec![format!(
        "{NEWS_MARK}While you were away: you are {cid}, {}'s coordinator, again. {meanwhile} had your place \
         from {since} until now.",
        repo.name()
    )];
    let offset = saved.get("news_cursor").and_then(Value::as_u64).unwrap_or(0);
    let news = news_since(repo, offset, cid);
    match news.len() {
        0 => out.push("No news came for you since.".into()),
        n if n <= SHOWN => out.push(format!("News since ({n}):")),
        n => out.push(format!(
            "News since: {n} lines, the last {SHOWN} (`bullpen news --recent {n}` for all):"
        )),
    }
    out.extend(news[news.len().saturating_sub(SHOWN)..].iter().map(news_line));
    let open: Vec<String> = repo
        .tasks()?
        .iter()
        .filter(|t| !is_closed(s(t, "status")))
        .map(|t| format!("{} {}", s(t, "id"), status_words(s(t, "status"))))
        .collect();
    out.push(match open.is_empty() {
        true => "No tasks are open.".into(),
        false => format!("Open tasks now: {}.", open.join(", ")),
    });
    out.push(format!(
        "Read {} first: what {meanwhile} left you.{}",
        note.display(),
        follow_words(follow)
    ));
    Ok(out.join("\n"))
}

pub fn took_over(cid: &str, from: &str, note: &Path) -> String {
    format!(
        "You take {cid}'s place from {from}, its agent until now: read {} first, which it left for you (or \
         bullpen wrote from its state), before you say you are ready.",
        note.display()
    )
}

fn follow_words(follow: &str) -> String {
    match follow {
        "" => String::new(),
        follow => format!(" {follow}, as your guide says."),
    }
}

#[cfg(test)]
#[path = "tests/test_away.rs"]
mod tests;
