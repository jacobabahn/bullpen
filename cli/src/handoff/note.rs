//! `handoff.md`, in the repo's state folder: what the outgoing coordinator leaves the next
//! one. Graceful: the outgoing coordinator is asked to write it (`ask`), and bullpen waits
//! for the file to change and its turn to end, at most `wait()` seconds. Cold (`cold_why`
//! says when, `write_cold` writes it): bullpen builds it from its own state, the open
//! tasks, the backlog, the recent news, the chief's last replies from this coordinator and
//! the end of the outgoing conversation.

use super::agents::Kind as Handed;
use crate::acp::agent::Homes;
use crate::host::{Agent, Turn};
use crate::news::record::Record;
use crate::news::NEWS_MARK;
use bullpen_core::chat::items::Kind;
use bullpen_core::chat::{opencode, Source, Transcript};
use bullpen_core::json::{s, Obj};
use bullpen_core::task::{clip, is_closed, status_words, AgentKind};
use bullpen_core::text::squash;
use bullpen_core::timeutil::{iso_seconds, now};
use bullpen_core::{Repo, Res};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const WAIT: u64 = 180;
const SETTLE: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(500);
const NEWS: usize = 30;
const REPLIES: usize = 5;
const SAID: usize = 12;

pub fn path(repo: &Repo) -> PathBuf {
    repo.dir.join("handoff.md")
}

pub fn wait() -> u64 {
    std::env::var("BULLPEN_HANDOFF_WAIT")
        .ok()
        .and_then(|w| w.trim().parse().ok())
        .unwrap_or(WAIT)
}

pub fn cold_why(repo: &Repo, c: &Obj, cold: bool) -> Res<Option<String>> {
    if cold {
        return Ok(Some("asked for with --cold".into()));
    }
    let a = Agent::of(c);
    if !a.alive()? {
        return Ok(Some("its pane is gone".into()));
    }
    if crate::rex::bare_shell(&a.within, &a.id)? {
        return Ok(Some("its pane is a bare shell".into()));
    }
    if let Some((scope, lim)) = crate::limit_scope::holding(&crate::limit_scope::coordinator_runs(repo))? {
        return Ok(Some(format!(
            "it is at its usage limit: {}",
            crate::limit_scope::reached(&scope, &lim)
        )));
    }
    if let Some(text) = opencode_limit(c) {
        return Ok(Some(format!("it is at its usage limit: {text}")));
    }
    let status = a.status()?.unwrap_or_default();
    let state = Some(s(&status, "state")).filter(|st| !st.is_empty()).unwrap_or("idle");
    if let Some(text) = crate::limit::limit_text(&a.within, &a.id, state, s(&status, "msg"), None)? {
        return Ok(Some(format!("it is at its usage limit: {text}")));
    }
    Ok(None)
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|m| m.modified()).ok()
}

pub fn ask(repo: &Repo, c: &Obj, to: &Handed) -> Res<Result<(), String>> {
    let path = path(repo);
    let before = modified(&path);
    let secs = wait();
    let a = Agent::of(c);
    let request = format!(
        "{NEWS_MARK}You are handing off as {cid}, {name}'s coordinator: {to} takes over in your pane. Write {path} for it \
         now, or bring it up to date: the person's recent decisions and preferences that aren't in the rules yet, why \
         the tasks are in the order they are, any live preview or ops state, and the calls still pending. Keep it \
         short, and start nothing new: bullpen closes your pane once it's written (in {secs} seconds at most).",
        cid = s(c, "id"),
        name = repo.name(),
        to = to.name(),
        path = path.display(),
    );
    if let Some(why) = a.tell(&request)? {
        return Ok(Err(format!("it couldn't be asked ({why})")));
    }
    let until = Instant::now() + Duration::from_secs(secs);
    let mut written: Option<Instant> = None;
    loop {
        if path.exists() && modified(&path) != before {
            let at = *written.get_or_insert_with(Instant::now);
            let works = matches!(a.host.turn(&a), Ok(Turn::Runs(_)));
            if !works || at.elapsed() >= SETTLE {
                return Ok(Ok(()));
            }
        }
        if !a.alive()? {
            return Ok(Err("its pane closed before it wrote handoff.md".into()));
        }
        if Instant::now() >= until {
            return Ok(Err(format!("it didn't write handoff.md within {secs} seconds")));
        }
        std::thread::sleep(POLL);
    }
}

fn transcript(repo: &Repo, c: &Obj) -> Option<PathBuf> {
    if AgentKind::of(c) == AgentKind::OpenCode {
        return opencode::find(&opencode::db(), s(c, "chat")).ok().map(|(path, _)| path);
    }
    crate::acp::agent::named(repo, s(c, "id")).and_then(|a| a.transcript(&Homes::here()))
}

fn opencode_limit(c: &Obj) -> Option<String> {
    if AgentKind::of(c) != AgentKind::OpenCode || !opencode::is_id(s(c, "chat")) {
        return None;
    }
    let failed = opencode::failed(&opencode::session_path(&opencode::db(), s(c, "chat")))?;
    crate::limit_opencode::hit(&failed).map(|h| h.text)
}

pub fn write_cold(repo: &Repo, c: &Obj, from: &Handed, to: &Handed, why: &str) -> Res<()> {
    let cid = s(c, "id");
    let mut out = vec![
        format!(
            "# Handoff: {cid}, {}'s coordinator, from {} to {}",
            repo.name(),
            from.name(),
            to.name()
        ),
        String::new(),
        format!(
            "Written by bullpen at {}, cold: {why}. {} didn't write it, so this is what bullpen's state says, with \
             none of its judgment: check what matters with the person.",
            iso_seconds(&now()),
            from.name()
        ),
    ];
    section(&mut out, "Open tasks", tasks(repo, cid)?);
    section(&mut out, "Backlog", backlog(repo)?);
    section(&mut out, &format!("Recent news (the last {NEWS})"), news(repo, cid));
    section(&mut out, "The chief's last words with it", replies(repo, cid));
    section(
        &mut out,
        &format!("The end of {}'s conversation", from.name()),
        said(repo, c),
    );
    let path = path(repo);
    let tmp = path.with_file_name(format!(".handoff.md.{}.tmp", std::process::id()));
    std::fs::write(&tmp, out.join("\n") + "\n")?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

fn section(out: &mut Vec<String>, title: &str, lines: Vec<String>) {
    out.extend([String::new(), format!("## {title}"), String::new()]);
    match lines.is_empty() {
        true => out.push("None.".into()),
        false => out.extend(lines),
    }
}

fn tasks(repo: &Repo, cid: &str) -> Res<Vec<String>> {
    let mut lines = Vec::new();
    for t in repo.tasks()? {
        if is_closed(s(&t, "status")) {
            continue;
        }
        let mut line = format!(
            "- {} · {} · {}",
            s(&t, "id"),
            status_words(s(&t, "status")),
            s(&t, "title")
        );
        let owner = s(&t, "coordinator");
        if !owner.is_empty() && owner != cid {
            line += &format!(" · {owner}'s");
        }
        let after: Vec<String> = match t.get("after") {
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(String::from).collect(),
            _ => Vec::new(),
        };
        if !after.is_empty() {
            line += &format!(" · after {}", after.join(", "));
        }
        lines.push(line);
    }
    Ok(lines)
}

fn backlog(repo: &Repo) -> Res<Vec<String>> {
    let list = bullpen_core::backlog::load(repo)?;
    let open = list.items.iter().filter(|i| bullpen_core::backlog::is_open(i));
    Ok(open
        .map(|i| format!("- {} · {} · {}", s(i, "id"), s(i, "state"), s(i, "title")))
        .collect())
}

pub fn news_since(repo: &Repo, offset: u64, cid: &str) -> Vec<Record> {
    let Ok((lines, _)) = bullpen_core::chat::read_from(&repo.dir.join("news.log"), offset) else {
        return Vec::new();
    };
    lines
        .iter()
        .filter_map(|l| Record::parse(l))
        .filter(|r| r.to.is_empty() || r.to.iter().any(|t| t == cid))
        .collect()
}

pub fn news_line(r: &Record) -> String {
    let at = r.stamp.get(11..16).unwrap_or(&r.stamp);
    format!("- {at} {} {}", r.task, clip(&squash(r.text()), 200))
}

fn news(repo: &Repo, cid: &str) -> Vec<String> {
    let all = news_since(repo, 0, cid);
    all[all.len().saturating_sub(NEWS)..].iter().map(news_line).collect()
}

fn replies(repo: &Repo, cid: &str) -> Vec<String> {
    let root = repo.root_str();
    let mine: Vec<Obj> = crate::chief::replies::all()
        .into_iter()
        .filter(|r| s(r, "folder") == root && s(r, "coordinator") == cid)
        .collect();
    mine[mine.len().saturating_sub(REPLIES)..]
        .iter()
        .map(|r| {
            let asked: Vec<&str> = match r.get("asked") {
                Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            format!(
                "- {} asked: {}; it said: {}",
                s(r, "time").get(..16).unwrap_or(s(r, "time")),
                clip(&squash(&asked.join(" / ")), 200),
                clip(&squash(s(r, "said")), 300)
            )
        })
        .collect()
}

fn said(repo: &Repo, c: &Obj) -> Vec<String> {
    let cid = s(c, "id");
    let Some(path) = transcript(repo, c) else {
        return Vec::new();
    };
    let mut t = Transcript::new(path, Source::Recorded);
    let Ok(items) = t.read() else {
        return Vec::new();
    };
    let lines: Vec<String> = items
        .iter()
        .filter_map(|it| {
            let (who, text) = match &it.kind {
                Kind::You { text } => ("person", text),
                Kind::Chief { text } => ("chief", text),
                Kind::News { text, .. } => ("bullpen", text),
                Kind::Said { text } => (cid, text),
                Kind::Error { text } => ("error", text),
                _ => return None,
            };
            Some(format!("- **{who}**: {}", clip(&squash(text), 300)))
        })
        .collect();
    lines[lines.len().saturating_sub(SAID)..].to_vec()
}

#[cfg(test)]
#[path = "tests/test_note.rs"]
mod tests;
