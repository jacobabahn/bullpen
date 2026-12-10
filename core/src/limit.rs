//! The usage limits noted in <state>/limit.json, by scope (`{"global": {"at", "resets",
//! "text"}, "fable": {...}}`, written by the command line when an agent hits one), and
//! whom each holds now. A limit that names a model ("You've hit your Fable limit") holds
//! only the agents that run on it; any other ("5-hour", "weekly") is "global" and holds
//! every Claude agent. No Claude limit holds an Antigravity agent, nor an Antigravity one a
//! Claude agent: Antigravity's are "antigravity", or "antigravity:<model>" for one model of its
//! ("antigravity:gemini-4-neon", whatever its effort), held by the agents on it and those that
//! name no model, whose model isn't known (docs/usage-limit.md). OpenCode's are the same,
//! "opencode" or "opencode:<provider/model>", and hold OpenCode agents alone. A file of the old
//! form, one limit with no scope, is read as global. `start`, the queue and the waiters
//! go by it, and so does bullpen web's Usage limit panel.

use crate::json::{self, s, truthy, Obj};
use crate::paths::is_word;
use crate::task::{is_claude_alias, model_in, supports_model, AgentKind};
use crate::text::upper_first;
use crate::timeutil::{seconds_since, Stamp};
use crate::Res;
use serde_json::Value;
use std::path::Path;

/// Seconds a limit with no known reset time holds `start` back.
pub const LIMIT_FORGET: f64 = 5.0 * 3600.0;
pub const GLOBAL: &str = "global";
pub const AGY: &str = "antigravity";
const AGY_MODEL: &str = "antigravity:";
pub const OPENCODE: &str = "opencode";
const OPENCODE_MODEL: &str = "opencode:";
const EFFORTS: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];
const NOT_MODELS: [&str; 15] = [
    "usage", "session", "weekly", "daily", "monthly", "hourly", "hour", "spend", "rate", "plan", "claude", "extra",
    "max", "pro", "api",
];

#[derive(Clone, Debug, PartialEq)]
pub enum Runs {
    Claude(Option<String>),
    Agy(Option<String>),
    OpenCode(Option<String>),
}

impl Runs {
    pub fn model(&self) -> Option<&str> {
        match self {
            Runs::Claude(m) | Runs::Agy(m) | Runs::OpenCode(m) => m.as_deref(),
        }
    }
}

pub fn opencode_scope(model: Option<&str>) -> String {
    match model.map(str::trim).filter(|m| !m.is_empty()) {
        Some(model) => format!("{OPENCODE_MODEL}{model}"),
        None => OPENCODE.into(),
    }
}

pub fn agy_scope(model: Option<&str>) -> String {
    match model.map(agy_family).filter(|m| !m.is_empty()) {
        Some(family) => format!("{AGY_MODEL}{family}"),
        None => AGY.into(),
    }
}

pub fn agy_family(model: &str) -> String {
    let slug = model
        .trim()
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-");
    match slug.rsplit_once('-') {
        Some((family, effort)) if EFFORTS.contains(&effort) => family.into(),
        _ => slug,
    }
}

pub fn agy_id(models: &str, display: &str) -> Option<String> {
    let display = display.trim();
    let without_effort = |name: &str| match name.rsplit_once(" (") {
        Some((name, effort)) if EFFORTS.contains(&effort.trim_end_matches(')').to_ascii_lowercase().as_str()) => {
            name.to_string()
        }
        _ => name.to_string(),
    };
    let rows = models.lines().filter_map(|l| l.split_once('\t'));
    let named = rows.filter(|(_, name)| name.trim() == display || without_effort(name.trim()) == display);
    let mut families: Vec<String> = named.map(|(id, _)| agy_family(id.trim())).collect();
    families.dedup();
    match families.as_slice() {
        [family] => Some(family.clone()),
        _ => None,
    }
}

pub fn scope_of(text: &str, model: Option<&str>) -> String {
    let lower = text.to_ascii_lowercase();
    let Some(from) = lower.find("hit your ").map(|i| i + "hit your ".len()) else {
        return GLOBAL.into();
    };
    let Some(span) = lower[from..].find("limit").map(|end| &text[from..from + end]) else {
        return GLOBAL.into();
    };
    let runs_on = |w: &str| is_claude_alias(w) || model.is_some_and(|m| m.to_ascii_lowercase().contains(w));
    let named = span.split_whitespace().find(|w| {
        w.chars().all(|c| c.is_ascii_alphabetic())
            && w.starts_with(|c: char| c.is_ascii_uppercase())
            && !NOT_MODELS.contains(&w.to_ascii_lowercase().as_str())
    });
    named
        .map(str::to_ascii_lowercase)
        .filter(|w| runs_on(w))
        .unwrap_or_else(|| GLOBAL.into())
}

pub fn applies(scope: &str, runs: &Runs) -> bool {
    match runs {
        Runs::Agy(model) => match scope.strip_prefix(AGY_MODEL) {
            Some(family) => model.as_deref().is_none_or(|m| agy_family(m) == family),
            None => scope == AGY,
        },
        Runs::OpenCode(model) => match scope.strip_prefix(OPENCODE_MODEL) {
            Some(named) => model.as_deref().is_none_or(|m| m == named),
            None => scope == OPENCODE,
        },
        Runs::Claude(model) => {
            let theirs = scope.starts_with(AGY) || scope.starts_with(OPENCODE);
            scope == GLOBAL
                || model
                    .as_ref()
                    .is_some_and(|m| !theirs && m.to_lowercase().contains(scope))
        }
    }
}

pub fn name(scope: &str) -> String {
    match scope {
        GLOBAL | "" => "the usage limit".into(),
        AGY => "Antigravity's limit".into(),
        agy if agy.starts_with(AGY_MODEL) => format!("Antigravity's {} limit", &agy[AGY_MODEL.len()..]),
        OPENCODE => "OpenCode's limit".into(),
        oc if oc.starts_with(OPENCODE_MODEL) => format!("OpenCode's {} limit", &oc[OPENCODE_MODEL.len()..]),
        model => format!("{}'s limit", upper_first(model)),
    }
}

pub fn mark(scope: &str) -> String {
    match scope {
        GLOBAL | "" => "Usage limit".into(),
        AGY => "Antigravity limit".into(),
        agy if agy.starts_with(AGY_MODEL) => format!("Antigravity {} limit", &agy[AGY_MODEL.len()..]),
        OPENCODE => "OpenCode limit".into(),
        oc if oc.starts_with(OPENCODE_MODEL) => format!("OpenCode {} limit", &oc[OPENCODE_MODEL.len()..]),
        model => format!("{} limit", upper_first(model)),
    }
}

pub fn scope_in(lim: &Obj) -> &str {
    match s(lim, "scope") {
        "" => GLOBAL,
        scope => scope,
    }
}

pub fn holds(lim: &Obj, at: Option<Stamp>) -> bool {
    if truthy(lim.get("resets")) {
        seconds_since(s(lim, "resets"), at) < 0.0
    } else {
        seconds_since(s(lim, "at"), at) < LIMIT_FORGET
    }
}

pub fn noted(file: &Path) -> Res<Vec<(String, Obj)>> {
    let all = match json::read(file) {
        Ok(Some(Value::Object(o))) => o,
        Ok(_) => return Ok(Vec::new()),
        Err(e) => {
            return crate::fail(format!(
                "{} doesn't parse ({e}): fix it, or move it away",
                file.display()
            ))
        }
    };
    let mut out: Vec<(String, Obj)> = by_scope(all)
        .into_iter()
        .filter_map(|(k, v)| match v {
            Value::Object(o) if !o.is_empty() => Some((k, o)),
            _ => None,
        })
        .collect();
    out.sort_by_key(|(k, _)| (k != GLOBAL, k.clone()));
    Ok(out)
}

fn by_scope(all: Obj) -> Obj {
    let old = all.values().any(|v| !v.is_object());
    match old {
        true => [(GLOBAL.to_string(), Value::Object(all))].into_iter().collect(),
        false => all,
    }
}

pub fn in_force(file: &Path, at: Option<Stamp>) -> Res<Vec<(String, Obj)>> {
    Ok(noted(file)?.into_iter().filter(|(_, l)| holds(l, at)).collect())
}

pub fn holding(file: &Path, runs: &Runs, at: Option<Stamp>) -> Res<Option<(String, Obj)>> {
    Ok(in_force(file, at)?.into_iter().find(|(scope, _)| applies(scope, runs)))
}

pub fn change<R>(file: &Path, f: impl FnOnce(&mut Obj) -> R) -> Res<R> {
    let _held = crate::lock::lock(&file.with_extension("json.lock"))?;
    let mut all: Obj = noted(file)?.into_iter().map(|(k, v)| (k, Value::Object(v))).collect();
    let r = f(&mut all);
    if all.is_empty() {
        match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    } else {
        json::write_obj(file, &all)?;
    }
    Ok(r)
}

/// LIMIT_RE: does the text say an agent is at its limit? `(?i)you['’]ve hit your
/// [\w' -]*limit|usage limit reached|limit will reset|out of usage credits`.
pub fn says_limit(text: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    (0..t.len()).any(|i| {
        let hit = || {
            let j = lit(&t, i, "you")?;
            let j = (j < t.len() && matches!(t[j], '\'' | '’')).then_some(j + 1)?;
            let mut k = lit(&t, j, "ve hit your ")?;
            loop {
                if lit(&t, k, "limit").is_some() {
                    return Some(());
                }
                if k < t.len() && (is_word(t[k]) || matches!(t[k], '\'' | ' ' | '-')) {
                    k += 1;
                } else {
                    return None;
                }
            }
        };
        hit().is_some()
            || ["usage limit reached", "limit will reset", "out of usage credits"]
                .iter()
                .any(|w| lit(&t, i, w).is_some())
    })
}

/// One character of the text against one of a (?i) pattern: re folds case simply,
/// and also takes İ and ı for i, ſ for s and the Kelvin sign for k.
pub fn ci(c: char, p: char) -> bool {
    c.eq_ignore_ascii_case(&p)
        || match p.to_ascii_lowercase() {
            'i' => matches!(c, '\u{130}' | '\u{131}'),
            's' => c == '\u{17f}',
            'k' => c == '\u{212a}',
            _ => false,
        }
}

/// The (?i) word at i: where it ends.
pub fn lit(t: &[char], i: usize, word: &str) -> Option<usize> {
    let n = word.chars().count();
    let here = t.get(i..i + n)?;
    here.iter().zip(word.chars()).all(|(&c, p)| ci(c, p)).then_some(i + n)
}

pub fn runs_of(cmd: &[String]) -> Runs {
    match AgentKind::of_cmd(cmd) {
        Some(AgentKind::Agy) => Runs::Agy(model_in(cmd)),
        Some(AgentKind::OpenCode) => Runs::OpenCode(model_in(cmd).filter(|m| m.contains('/'))),
        _ => Runs::Claude(supports_model(cmd).then(|| model_in(cmd)).flatten()),
    }
}

#[cfg(test)]
#[path = "tests/test_limit.rs"]
mod tests;
