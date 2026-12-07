//! `_rex`: the Rex adapter's verbs by themselves, for the tests and for checking a newer Rex
//! by hand (docs/rex.md, Checking a newer Rex): `features` (what was found, as JSON),
//! `resolve TARGET`, `submit BLOCK TEXT`, `screen BLOCK` (the live screen; exit 3 where
//! Rex can't read part of a terminal), `all BLOCK` and `exec -- ARGV...` (on the
//! session's host, in --cwd).

use super::{exec_on_session, features, read_all, read_screen, resolve_block, submit, Format, Typing};
use crate::args::{flag, pos, value, Arg, Args, Nargs};
use bullpen_core::json::dumps_line;
use bullpen_core::paths::user_home;
use bullpen_core::Res;
use serde_json::json;
use std::path::PathBuf;

const VERBS: &[&str] = &["features", "resolve", "submit", "screen", "all", "exec"];

const REX: &[Arg] = &[
    pos("verb", Nargs::One, "what to do").choices(VERBS),
    pos(
        "rest",
        Nargs::Any,
        "its block or target, the text to submit, or the command",
    ),
    value("--session", "SESSION", "the session (default: Rex's)"),
    value("--cwd", "DIR", "where exec runs it (default: your home)"),
    flag("--vt", "screen and all: with its colours, as escape codes"),
];

pub fn cmd_rex(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_rex", argv, REX);
    let session = a.opt("--session").unwrap_or("");
    let rest = a.args("rest");
    let first = rest.first().copied().unwrap_or("");
    let format = if a.flag("--vt") { Format::Vt } else { Format::Text };
    match a.arg("verb").unwrap_or("") {
        "features" => println!("{}", dumps_line(&features::found())),
        "resolve" => match resolve_block(session, first)? {
            Some(r) => println!("{}", dumps_line(&json!({"session": r.session, "block": r.block}))),
            None => return Ok(1),
        },
        "submit" => return said_submit(submit(session, first, rest.get(1).copied().unwrap_or(""))?),
        "screen" => match read_screen(session, first, format)? {
            Some(text) => print!("{text}"),
            None => return Ok(3),
        },
        "all" => {
            let p = read_all(session, first, format, false)?;
            print!("{}", p.stdout);
            return Ok(if p.ok() { 0 } else { 1 });
        }
        _ => {
            let argv: Vec<String> = rest.iter().map(|s| s.to_string()).collect();
            let cwd = PathBuf::from(a.opt("--cwd").map_or_else(user_home, String::from));
            let r = exec_on_session(session, &argv, &cwd, 10)?;
            println!(
                "{}",
                dumps_line(&json!({"ok": r.ok, "code": r.code, "output": r.output}))
            );
        }
    }
    Ok(0)
}

fn said_submit(t: Typing) -> Res<i32> {
    let (line, code) = match t {
        Typing::Entered => ("entered".to_string(), 0),
        Typing::NotTyped(why) => (format!("not typed: {why}"), 1),
        Typing::NotEntered(why) => (format!("not entered: {why}"), 1),
    };
    println!("{line}");
    Ok(code)
}
