//! The chief's log, <state>/chief/log.jsonl: a line for each act and ask of the chief's,
//! and each `say` it delegates with, never pruned. Each has its time, the act (`accept`,
//! `say`, ...), its repository, task or coordinator, the command, the chief's reason
//! (`why`), what came of it (`outcome`: done, failed, asked or refused, with `said`: the
//! error or the ask's words), `ask` (its ask's ID) and `yes` (the person said yes to it,
//! `chief yes`). `bullpen chief log` prints it.

use super::folder;
use crate::args::{flag, value, Arg, Args};
use bullpen_core::json::{dumps_line, s, Obj};
use bullpen_core::timeutil::{iso_now, now, parse, Stamp};
use bullpen_core::{fail, Res};
use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;

const LOG: &[Arg] = &[
    flag("--json", "a JSON object a line, as the log keeps them"),
    value(
        "--since",
        "WHEN",
        "only from then on: a time, a date, or 30m, 2h or 7d back",
    ),
];

pub fn path() -> PathBuf {
    folder().join("log.jsonl")
}

/// Add an entry, with the time first.
pub fn add(entry: Obj) -> Res<()> {
    let mut line = Obj::new();
    line.insert("time".into(), Value::from(iso_now()));
    line.extend(entry);
    std::fs::create_dir_all(folder())?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path())?;
    f.write_all((dumps_line(&Value::Object(line)) + "\n").as_bytes())?;
    Ok(())
}

pub fn entries() -> Vec<Obj> {
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    text.lines()
        .filter_map(|l| match serde_json::from_str(l) {
            Ok(Value::Object(o)) => Some(o),
            _ => None,
        })
        .collect()
}

pub fn since(entries: Vec<Obj>, from: Stamp) -> Vec<Obj> {
    entries
        .into_iter()
        .filter(|e| parse(s(e, "time")).is_some_and(|t| t >= from))
        .collect()
}

pub fn cmd_log(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief log", argv, LOG);
    let mut all = entries();
    if let Some(w) = a.opt("--since") {
        let Some(from) = when(w, now()) else {
            return fail(format!("--since {w}: give a time, a date, or 30m, 2h or 7d back"));
        };
        all = since(all, from);
    }
    if all.is_empty() && !a.flag("--json") {
        println!("the chief hasn't done anything yet");
    }
    for e in &all {
        match a.flag("--json") {
            true => println!("{}", dumps_line(&Value::Object(e.clone()))),
            false => println!("{}", line(e)),
        }
    }
    Ok(0)
}

/// --since: a stamp, a date, or a span back from at (30m, 2h, 7d).
pub fn when(w: &str, at: Stamp) -> Option<Stamp> {
    let w = w.trim();
    let back = |unit: char, span: fn(i64) -> chrono::Duration| {
        w.strip_suffix(unit)
            .and_then(|n| n.parse::<i64>().ok())
            .map(|n| at - span(n))
    };
    back('m', chrono::Duration::minutes)
        .or_else(|| back('h', chrono::Duration::hours))
        .or_else(|| back('d', chrono::Duration::days))
        .or_else(|| parse(w))
        .or_else(|| parse(&format!("{w}T00:00")))
}

/// "14:02  tally BP-41  accept: done (the person asked for it)"
pub fn line(e: &Obj) -> String {
    let time: String = s(e, "time").chars().skip(11).take(5).collect();
    let on = [s(e, "repo"), s(e, "task"), s(e, "coordinator")]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = format!("{time}  {on}  {}: {}", s(e, "act"), s(e, "outcome"));
    if e.get("yes") == Some(&Value::Bool(true)) {
        out += ", the person said yes";
    }
    for (key, before) in [("ask", " "), ("said", ": "), ("why", " · why: ")] {
        if !s(e, key).is_empty() {
            out += &format!("{before}{}", s(e, key));
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/test_log.rs"]
mod tests;
