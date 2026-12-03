//! What the coordinators answered the chief, kept whole in <state>/chief/replies.jsonl, a
//! JSON object a line: `{"id": "R3", "time", "repo", "folder", "coordinator", "asked":
//! [the first line of each `Chief: ` message it answers], "said", "how"}`. `how` is
//! `turn` for the reply its turn ended with (waits.rs) and `sent` for a result sent with
//! `say --chief`, which answers nothing in particular. Each is a `[chief]` line in its
//! repository's news.log (`chief-answer`), which wakes the chief, with the reply's first
//! lines after it; `bullpen chief replies` prints them, and `R3` the whole of one.

use super::folder;
use super::log::when;
use super::waits::{first_line, Asked};
use crate::args::{flag, pos, value, Arg, Args, Nargs};
use crate::news::kind::Kind;
use bullpen_core::json::{dumps_line, s, Obj};
use bullpen_core::task::clip;
use bullpen_core::timeutil::{iso_now_micro, now, parse};
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;

const SHOWN: usize = 6;
const FIRST_LINE_MAX: usize = 300;
const LINE_MAX: usize = 200;
const LISTED: usize = 20;

fn path() -> PathBuf {
    folder().join("replies.jsonl")
}

fn lock_path() -> PathBuf {
    folder().join("replies.lock")
}

pub fn all() -> Vec<Obj> {
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    text.lines()
        .filter_map(|l| match serde_json::from_str(l) {
            Ok(Value::Object(o)) => Some(o),
            _ => None,
        })
        .collect()
}

fn add(repo: &Repo, cid: &str, asked: &[Asked], said: &str, how: &str) -> Res<String> {
    std::fs::create_dir_all(folder())?;
    let _held = bullpen_core::lock::lock(&lock_path())?;
    let id = format!("R{}", all().len() + 1);
    let asked: Vec<&str> = asked.iter().map(|a| a.line.as_str()).collect();
    let rec = json!({"id": id, "time": iso_now_micro(), "repo": repo.name(), "folder": repo.root_str(),
                     "coordinator": cid, "asked": asked, "said": said, "how": how});
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path())?;
    f.write_all((dumps_line(&rec) + "\n").as_bytes())?;
    Ok(id)
}

pub fn answered(repo: &Repo, cid: &str, asked: &[Asked], said: &str) -> Res<()> {
    let id = add(repo, cid, asked, said, "turn")?;
    tell(repo, cid, &format!("{cid} answered the chief"), &id, said)
}

pub fn sent(repo: &Repo, cid: &str, asked: &[Asked], said: &str) -> Res<String> {
    let id = add(repo, cid, asked, said, "sent")?;
    tell(repo, cid, &format!("{cid} sent the chief"), &id, said)?;
    Ok(id)
}

fn tell(repo: &Repo, cid: &str, who: &str, id: &str, said: &str) -> Res<()> {
    let text = format!("{who}: {}", clip(&first_line(said), FIRST_LINE_MAX));
    crate::news::chief::for_the_chief(repo, cid, Kind::ChiefAnswer, &text, &preview(said, id))
}

pub fn preview(said: &str, id: &str) -> Vec<String> {
    let rest: Vec<&str> = said
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .skip(1)
        .collect();
    let mut out: Vec<String> = rest.iter().take(SHOWN).map(|l| clip_line(l)).collect();
    let cut = rest.len().saturating_sub(SHOWN);
    let clipped = rest.iter().take(SHOWN).any(|l| l.chars().count() > LINE_MAX);
    if cut > 0 || clipped {
        let more = match cut {
            0 => String::new(),
            1 => "1 more line; ".into(),
            n => format!("{n} more lines; "),
        };
        out.push(format!("({more}the whole reply: `bullpen chief replies {id}`)"));
    }
    out
}

fn clip_line(l: &str) -> String {
    match l.chars().count() > LINE_MAX {
        true => l.chars().take(LINE_MAX - 1).chain(['…']).collect(),
        false => l.to_string(),
    }
}

const REPLIES: &[Arg] = &[
    pos("id", Nargs::Maybe, "one reply, whole (R3)"),
    flag("--json", "a JSON object a line, as they are kept"),
    value(
        "--since",
        "WHEN",
        "only from then on: a time, a date, or 30m, 2h or 7d back",
    ),
];

pub fn cmd_replies(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief replies", argv, REPLIES);
    let mut list = all();
    if let Some(id) = a.arg("id").filter(|i| !i.is_empty()) {
        let Some(r) = list.into_iter().find(|r| s(r, "id").eq_ignore_ascii_case(id)) else {
            return fail(format!("no reply {id}: `bullpen chief replies` lists them"));
        };
        match a.flag("--json") {
            true => println!("{}", dumps_line(&Value::Object(r))),
            false => println!("{}", whole(&r)),
        }
        return Ok(0);
    }
    if let Some(w) = a.opt("--since") {
        let Some(from) = when(w, now()) else {
            return fail(format!("--since {w}: give a time, a date, or 30m, 2h or 7d back"));
        };
        list.retain(|r| parse(s(r, "time")).is_some_and(|t| t >= from));
    }
    if a.flag("--json") {
        for r in &list {
            println!("{}", dumps_line(&Value::Object(r.clone())));
        }
        return Ok(0);
    }
    if list.is_empty() {
        println!("no coordinator has answered the chief yet");
    }
    for r in &list[list.len().saturating_sub(LISTED)..] {
        println!("{}", line(r));
    }
    Ok(0)
}

fn clock(r: &Obj) -> String {
    s(r, "time").chars().skip(11).take(5).collect()
}

pub fn line(r: &Obj) -> String {
    format!(
        "{}  {}  {} {}: {}",
        s(r, "id"),
        clock(r),
        s(r, "repo"),
        s(r, "coordinator"),
        clip(&first_line(s(r, "said")), 100)
    )
}

pub fn whole(r: &Obj) -> String {
    let asked: Vec<String> = r
        .get("asked")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|a| format!("\"{a}\""))
        .collect();
    let to = match asked.is_empty() {
        true => String::new(),
        false => format!(", answering {}", asked.join(" and ")),
    };
    let head = format!(
        "{}  {}  {} {}{to}:",
        s(r, "id"),
        clock(r),
        s(r, "repo"),
        s(r, "coordinator")
    );
    format!("{head}\n\n{}", s(r, "said"))
}

#[cfg(test)]
#[path = "tests/test_replies.rs"]
mod tests;
