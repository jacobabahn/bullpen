//! The chief in T3 (docs/acp.md, The chief): one thread for the machine's chief, beside the
//! repositories' agents. Its target isn't a repository: `target` is a `Repo` whose root and
//! state folder are both the chief's folder (<state>/chief), so the mirror, the map
//! (`t3.json` and `t3.log` there) and `bullpen acp` treat it as they treat a repository
//! with one agent, `chief` (`ID`), and read its record (`chief.json`, beside the folder),
//! its asks (`asks/`) and its Stop hook's wait (`news.wait`) from there. It's shown only
//! while the global config's `t3_view` is on (`on`): a repository's own setting is about
//! its own agents.
//!
//! A mirror job for it (`_mirror --chief`, `soon`) starts at its turns: Rex's `working`
//! event on its pane, its Stop hook waking a Claude Code chief with news, an Antigravity
//! chief's PreInvocation hook and its Stop hook having it go on; and at each ask it makes.
//! What the person types in its thread goes to it through `bullpen chief tell`. T3 starts a
//! thread only in one of its projects (or a git repository's), and the chief's folder is in
//! neither, so `project` adds it as one before its thread is started.
//!
//! Its asks (`chief_asks`, docs/chief.md) are asked in its thread, each once
//! (`asks_sent`): `[bullpen ask chief: A3]` starts a run that shows what it would do and
//! asks Yes or No with T3's form question, as a ready task asks (ready.rs). Yes runs
//! `bullpen chief yes A3`, No `bullpen chief no A3`, and dismissing it leaves it waiting.
//! While it asks the run reads the ask again every `poll`: one answered elsewhere (bullpen
//! web, mission control, the command line) ends the run, which takes the question away.
//! One cut off because T3 went away is asked again once T3 is back.

use super::agent::Agent;
use super::map;
use super::marker;
use super::ready::form;
use super::stream::{Run, Stop};
use super::t3::run as t3;
use bullpen_core::chat;
use bullpen_core::config::inherited_config;
use bullpen_core::fleet::chief::{ask_number, ask_what};
use bullpen_core::json::{read_obj, s, strs, truthy, Obj};
use bullpen_core::task::runs_agy;
use bullpen_core::timeutil::{parse, Stamp};
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const ID: &str = "chief";
pub const TITLE: &str = "chief · bullpen's chief";

pub fn on() -> bool {
    truthy(inherited_config().unwrap_or_default().get("t3_view"))
}

pub fn target() -> Repo {
    of(&crate::chief::folder())
}

fn of(folder: &Path) -> Repo {
    Repo {
        root: folder.to_path_buf(),
        dir: folder.to_path_buf(),
        cfg: inherited_config().unwrap_or_default(),
        own: Default::default(),
    }
}

pub fn is(repo: &Repo) -> bool {
    repo.root == repo.dir && repo.dir.file_name().is_some_and(|n| n == ID)
}

pub fn at(folder: &Path) -> Option<Repo> {
    let chief = crate::chief::folder();
    let same = |a: &Path, b: &Path| a == b || a.canonicalize().ok().is_some_and(|a| b.canonicalize().ok() == Some(a));
    same(folder, &chief).then(target)
}

pub fn soon() {
    if !on() || !crate::chief::started_here() {
        return;
    }
    let dir = crate::chief::folder();
    super::mirror::job(&dir, &dir, vec!["_mirror".into(), "--chief".into()]);
}

pub const PROJECT: &str = "bullpen's chief";

/// The chief's folder made a T3 project, before its thread is started: one there already
/// is fine.
pub fn project(repo: &Repo) -> Result<(), String> {
    let root = repo.root_str();
    match super::t3::ran(&["project", "add", &root, "--title", PROJECT]) {
        Err(e) if !e.contains("already exists") => Err(e),
        _ => Ok(()),
    }
}

pub fn its_pane(block: &str) -> bool {
    !block.is_empty() && s(&crate::chief::record(), "block") == block
}

fn record(repo: &Repo) -> Obj {
    let path = repo.dir.parent().map(|p| p.join("chief.json"));
    path.and_then(|p| read_obj(&p).ok().flatten()).unwrap_or_default()
}

pub fn agent(repo: &Repo, id: &str) -> Option<Agent> {
    let rec = record(repo);
    if id != ID || rec.is_empty() {
        return None;
    }
    let since = [s(&rec, "chat_at"), s(&rec, "started")]
        .into_iter()
        .find(|t| !t.is_empty())
        .and_then(parse);
    Some(Agent {
        id: ID.into(),
        title: TITLE.into(),
        whose: chat::Agent::Chief,
        chat: s(&rec, "chat").into(),
        cwd: repo.dir.clone(),
        since: since.map(SystemTime::from),
        ended: false,
        agy: runs_agy(&rec).then(|| repo.dir.clone()),
    })
}

pub fn pane(repo: &Repo) -> Option<crate::host::Agent> {
    let pane = crate::host::Agent::of(&record(repo));
    (!pane.id.is_empty()).then_some(pane)
}

pub fn hook_ended(repo: &Repo) -> Option<Stamp> {
    let wait = read_obj(&repo.dir.join("news.wait")).ok().flatten().unwrap_or_default();
    let waiter = bullpen_core::json::obj(&wait, "waiter");
    matches!(s(waiter, "event"), "Stop" | "StopFailure")
        .then(|| parse(s(waiter, "started")))
        .flatten()
}

pub fn tell(run: &Run, words: &str) -> Result<(), String> {
    let args = ["chief".into(), "tell".into(), "--".into(), words.into()];
    match run.commands.run(&run.repo.dir, &args) {
        (true, _) => Ok(()),
        (false, said) => Err(last_line(&said).into()),
    }
}

fn last_line(said: &str) -> &str {
    let line = said.trim().lines().last().unwrap_or("").trim();
    line.trim_start_matches("bullpen: ")
}

fn asks_dir(repo: &Repo) -> PathBuf {
    repo.dir.join("asks")
}

fn ask(repo: &Repo, id: &str) -> Option<Obj> {
    read_obj(&asks_dir(repo).join(format!("{id}.json"))).ok().flatten()
}

fn answer_of(a: &Obj) -> Option<&str> {
    a.get("answer").and_then(Value::as_str)
}

fn waiting(repo: &Repo) -> Vec<String> {
    let mut ids: Vec<String> = crate::chief::asks::all_in(&asks_dir(repo))
        .iter()
        .filter(|a| a.get("answer").is_none_or(Value::is_null))
        .map(|a| s(a, "id").to_string())
        .collect();
    ids.sort_by_key(|id| ask_number(id));
    ids
}

pub fn send(repo: &Repo) -> bool {
    if !is(repo) {
        return false;
    }
    let waiting = waiting(repo);
    map::change(repo, ID, |e| {
        let kept: Vec<String> = strs(e, "asks_sent")
            .into_iter()
            .filter(|a| waiting.contains(a))
            .collect();
        e.insert("asks_sent".into(), json!(kept));
    });
    let e = map::entry(repo, ID);
    let was = strs(&e, "asks_sent");
    let mut sent = false;
    for id in waiting.iter().filter(|a| !was.contains(a)) {
        if t3(&["thread", "send", s(&e, "thread"), &marker::ask(ID, id)]).is_none() {
            break;
        }
        map::change(repo, ID, |e| {
            let mut now = strs(e, "asks_sent");
            now.push(id.clone());
            e.insert("asks_sent".into(), json!(now));
        });
        sent = true;
    }
    sent
}

fn summary(a: &Obj) -> String {
    let id = s(a, "id");
    let mut lines = vec![
        format!("**The chief asks you ({id})**: {}", ask_what(a).trim()),
        format!("`{}`", s(a, "command")),
    ];
    if !s(a, "why").is_empty() {
        lines.push(format!("Its reason: {}", s(a, "why")));
    }
    lines.push(format!("Asked under its rule `{}`.", s(a, "rule")));
    if let Some(why) = crate::chief::asks::void(a) {
        lines.push(format!("_It's void: {why}. Yes would run nothing._"));
    }
    lines.join("\n")
}

fn question(a: &Obj) -> Value {
    let id = s(a, "id");
    let choices = [
        (
            "yes",
            "Yes",
            format!("bullpen chief yes {id}: runs `{}` as you", s(a, "command")),
        ),
        ("no", "No", format!("bullpen chief no {id}: the chief hears your no")),
    ];
    form(
        &format!("The chief's ask {id}"),
        &format!("Yes to {id}, {}?", ask_what(a).trim()),
        &choices,
    )
}

enum Asked {
    Chose(Option<String>),
    Ended(Stop),
}

fn asking(run: &mut Run, id: &str, a: &Obj) -> Asked {
    let asked = run.ask("elicitation/create", question(a));
    loop {
        if let Some(answer) = asked.answer(run.pace.poll) {
            let chose = (answer["action"] == "accept").then(|| answer["content"]["decision"].as_str());
            return Asked::Chose(chose.flatten().map(str::to_string));
        }
        if run.cancelled() {
            return Asked::Ended(Stop::Cancelled);
        }
        if let Some(said) = ask(run.repo, id).as_ref().and_then(answer_of).map(String::from) {
            run.note(
                "gone",
                &format!("_{id} was answered elsewhere ({said}): this question is gone._"),
            );
            return Asked::Ended(Stop::EndTurn);
        }
    }
}

pub fn show(run: &mut Run, id: &str) -> Stop {
    if run.agent(ID).is_none() {
        return Stop::EndTurn;
    }
    if map::by_session(run.repo, run.session).is_none() {
        map::bind(run.repo, ID, run.session);
    }
    let Some(a) = ask(run.repo, id) else {
        run.note("none", &format!("_Not asked: the chief has no ask {id}._"));
        return Stop::EndTurn;
    };
    if let Some(said) = answer_of(&a) {
        run.note("outdated", &format!("_Not asked: {id} was answered already ({said})._"));
        return Stop::EndTurn;
    }
    run.note("summary", &summary(&a));
    let chose = match asking(run, id, &a) {
        Asked::Chose(chose) => chose,
        Asked::Ended(stop) => return cut_off(run, id, stop),
    };
    let said = answer(run, id, chose.as_deref());
    run.note("answer", &said);
    run.ended()
}

fn cut_off(run: &Run, id: &str, stop: Stop) -> Stop {
    if stop == Stop::Cancelled && !run.halt.stopped() {
        map::change(run.repo, ID, |e| {
            let kept: Vec<String> = strs(e, "asks_sent").into_iter().filter(|a| a != id).collect();
            e.insert("asks_sent".into(), json!(kept));
        });
    }
    stop
}

fn answer(run: &Run, id: &str, chose: Option<&str>) -> String {
    let (word, done, refused) = match chose {
        Some("yes") => ("yes", "Done.", "Not done:"),
        Some("no") => ("no", "Said no.", "Not said:"),
        _ => return format!("{id} still waits: answer it in bullpen web, or with `bullpen chief yes {id}` or `no`."),
    };
    if let Some(said) = ask(run.repo, id).as_ref().and_then(answer_of).map(String::from) {
        return format!("**{refused}** {id} was answered elsewhere ({said}) while this asked.");
    }
    let args = ["chief".to_string(), word.to_string(), id.to_string()];
    let (ok, said) = run.commands.run(&run.repo.dir, &args);
    match (ok, last_line(&said)) {
        (true, "") => format!("**{done}**"),
        (true, line) => format!("**{done}** {line}"),
        (false, line) => format!("**{refused}** {line}"),
    }
}

pub fn is_ask(word: &str) -> bool {
    word.len() > 1 && word.starts_with('A') && word[1..].chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
#[path = "tests/test_chief.rs"]
mod tests;
