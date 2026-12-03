//! Hold: one switch that stops every act of the chief's at once, while it still reads,
//! answers and delegates with `say`. <state>/chief/hold.json says since when and by whom
//! (`by`: "person", or "brake": the brake on bursts put it on, gate.rs). `chief hold`
//! puts it on, `chief hold --release` takes it off; the chief can't release itself.

use super::folder;
use crate::args::{flag, Arg, Args};
use bullpen_core::json::{read_obj, s, write_obj, Obj};
use bullpen_core::timeutil::{iso_now, iso_now_micro};
use bullpen_core::{fail, Res};
use serde_json::json;
use std::path::PathBuf;

const HOLD: &[Arg] = &[flag("--release", "let the chief act again")];

fn path() -> PathBuf {
    folder().join("hold.json")
}

fn released_path() -> PathBuf {
    folder().join("released")
}

pub fn released() -> Option<bullpen_core::timeutil::Stamp> {
    bullpen_core::timeutil::parse(std::fs::read_to_string(released_path()).ok()?.trim())
}

pub fn on() -> Option<Obj> {
    read_obj(&path()).ok().flatten()
}

pub fn put(by: &str, why: &str) -> Res<()> {
    std::fs::create_dir_all(folder())?;
    let rec = json!({"since": iso_now(), "by": by, "why": why});
    write_obj(&path(), rec.as_object().expect("an object"))?;
    Ok(())
}

pub fn words(h: &Obj) -> String {
    let since: String = s(h, "since").chars().skip(11).take(5).collect();
    let by = match s(h, "by") {
        "brake" => format!("by its brake: {}", s(h, "why")),
        _ => "by the person".into(),
    };
    format!("the chief is on hold (since {since}, {by}); `bullpen chief hold --release` lets it act again, and that's the person's to do")
}

pub fn cmd_hold(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief hold", argv, HOLD);
    if !a.flag("--release") {
        match on() {
            Some(h) => println!("{}", words(&h)),
            None => {
                put("person", "")?;
                println!("the chief is on hold: its acts are refused until `bullpen chief hold --release`");
            }
        }
        return Ok(0);
    }
    if crate::persons::chief_here() {
        return fail("not releasing the chief's hold: this is the chief's pane, and only the person lets it act again");
    }
    crate::persons::check_anywhere("releasing the chief's hold", crate::persons::SAY)?;
    if on().is_none() {
        println!("the chief isn't on hold");
        return Ok(0);
    }
    std::fs::remove_file(path())?;
    std::fs::write(released_path(), iso_now_micro())?;
    println!("the chief may act again");
    Ok(0)
}
