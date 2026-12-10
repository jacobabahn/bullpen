//! doctor's check that Rex brings this repository's OpenCode agents back after a restart.
//! OpenCode reports nothing to Rex, so only a detect rule in the person's Rex config does
//! (docs/opencode.md, A Rex restart): one whose command and flags match each command
//! bullpen starts OpenCode with, as `rex config check --json` lists the rules in force.
//! Bullpen never writes that rule: doctor says when it's missing, and what it is.

use super::{Check, DoctorCheck};
use bullpen_core::json::{strs, Obj};
use bullpen_core::paths::rex;
use bullpen_core::proc::which;
use bullpen_core::task::{for_folder, is_opencode};
use serde_json::Value;
use std::path::Path;

pub(super) const CHECKS: &[DoctorCheck] = &[OPENCODE_RESUME];

const OPENCODE_RESUME: DoctorCheck = DoctorCheck {
    name: "restarts",
    run: |c| check(c.cfg),
    ..DoctorCheck::NEW
};

const KEYS: [&str; 3] = ["coordinator_cmd", "worker", "reviewer"];
const MISSING: &str = "a Rex restart won't bring OpenCode agents back: they come back as bare shells, and \
                       `bullpen up` and `bullpen resume` start them again. Add the detect rule in docs/opencode.md \
                       (A Rex restart) to your Rex config";

pub fn started(cfg: &Obj) -> Vec<(&'static str, Vec<String>)> {
    KEYS.iter()
        .map(|k| (*k, strs(cfg, k)))
        .filter(|(_, cmd)| is_opencode(cmd))
        .map(|(k, cmd)| {
            let mut argv = crate::rex::pane_argv(&for_folder(&cmd, ""));
            argv.extend(["--session", "ses_0000000000ffeAAAAAAAAAAAAAA", "--prompt", "Go on."].map(String::from));
            (k, argv)
        })
        .collect()
}

fn check(cfg: &Obj) -> Check {
    let all = started(cfg);
    if all.is_empty() {
        return Ok(("skip", "no agent here runs opencode".into()));
    }
    if which(&rex()).is_none() {
        return Ok(("skip", "can't tell without rex".into()));
    }
    let p = crate::rex::config_check()?;
    let rules = serde_json::from_str::<Value>(&p.stdout).ok();
    let Some(rules) = rules.as_ref().and_then(|v| v["resume_rules"].as_array()) else {
        return Ok((
            "skip",
            "can't tell: `rex config check --json` didn't list its resume rules".into(),
        ));
    };
    Ok(said(rules, &all))
}

pub fn said(rules: &[Value], all: &[(&str, Vec<String>)]) -> (&'static str, String) {
    let mut named = Vec::new();
    for (key, argv) in all {
        let Some((name, drops)) = rules.iter().find_map(|r| brings_back(r, argv)) else {
            return ("warn", format!("{MISSING}: none matches config.json's {key}"));
        };
        if !drops {
            return (
                "warn",
                format!(
                    "Rex's rule {name} would send config.json's {key} its first message again: have it drop --prompt"
                ),
            );
        }
        if !named.contains(&name) {
            named.push(name);
        }
    }
    (
        "ok",
        format!(
            "Rex brings them back after a restart, by your rule {}",
            named.join(", ")
        ),
    )
}

pub fn brings_back(rule: &Value, argv: &[String]) -> Option<(String, bool)> {
    let r = &rule["rule"];
    if r["detect"] != Value::Bool(true) {
        return None;
    }
    let words = r["command"].as_array()?;
    let program = Path::new(argv.first()?).file_name()?.to_str()?;
    if words.first()?.as_str()? != program {
        return None;
    }
    let flags = r["flags"].as_object();
    let (mut w, mut i) = (1, 1);
    while i < argv.len() {
        let a = &argv[i];
        i += 1;
        if words.get(w).is_some_and(|want| want.as_str() == Some(a.as_str())) {
            w += 1;
            continue;
        }
        if a.starts_with('-') && a.len() > 1 {
            let (name, inline) = match a.split_once('=') {
                Some((name, _)) => (name, true),
                None => (a.as_str(), false),
            };
            let spec = flags?.get(name)?;
            if !inline {
                i += takes(spec, &argv[i..]);
            }
            continue;
        }
        if !word(words.get(w)?, a) {
            return None;
        }
        w += 1;
    }
    let prompt = flags.and_then(|f| f.get("--prompt"));
    let drops = prompt.is_some_and(|p| p.as_str().or(p["1"].as_str()) == Some("drop"));
    (w == words.len()).then(|| (rule["name"].as_str().unwrap_or("").to_string(), drops))
}

fn takes(spec: &Value, after: &[String]) -> usize {
    let plain = after.iter().take_while(|a| !a.starts_with('-')).count();
    match &spec["values"] {
        Value::Number(n) => n.as_u64().unwrap_or(0) as usize,
        Value::String(v) if v == "many" => plain,
        Value::String(v) if v == "optional" => plain.min(1),
        _ => 0,
    }
}

fn word(want: &Value, a: &str) -> bool {
    match want {
        Value::String(w) => w == a,
        m => m["match"].as_str() == Some("any") && !a.is_empty() && !a.starts_with('-'),
    }
}

#[cfg(test)]
#[path = "tests/test_resume_rule.rs"]
mod tests;
