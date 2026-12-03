//! The chief's asks: an act a rule of `chief_asks` keeps for the person's yes (gate.rs),
//! recorded in <state>/chief/asks/A3.json: its act and the command's arguments, its
//! repository's folder and name, its task or coordinator, the rule, the chief's reason,
//! the task's status then, and once answered, the answer ("yes", "no" or "void") and
//! what came of it. `chief asks` lists those that wait; `chief yes A3` runs the command
//! as the person, in its repository, with REX_BLOCK unset; `chief no A3 [WHY]` says no.
//! Neither is the chief's: from its pane they're refused. An ask whose task changed
//! meanwhile (its status, or the prompt an answer was for) is void: `yes` runs nothing.

use super::{folder, gate::Act, hear, log};
use crate::args::{flag, pos, Arg, Args, Nargs};
use crate::news::kind::Kind;
use bullpen_core::json::{read_obj, s, write_obj, Obj};
use bullpen_core::paths::self_bin;
use bullpen_core::text::squash;
use bullpen_core::timeutil::iso_now;
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const ASKS: &[Arg] = &[flag(
    "--json",
    "as JSON: every ask, waiting or answered, with `void` for one whose task changed",
)];
const YES: &[Arg] = &[pos("ask", Nargs::One, "the ask, like A3")];
const NO: &[Arg] = &[
    pos("ask", Nargs::One, "the ask, like A3"),
    pos("why", Nargs::Any, "why not, for the chief"),
];

fn dir() -> PathBuf {
    folder().join("asks")
}

fn path(id: &str) -> PathBuf {
    dir().join(format!("{id}.json"))
}

pub fn all() -> Vec<Obj> {
    let mut out: Vec<(i64, Obj)> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| read_obj(&e.path()).ok().flatten())
        .map(|a| (number(s(&a, "id")), a))
        .collect();
    out.sort_by_key(|(n, _)| *n);
    out.into_iter().map(|(_, a)| a).collect()
}

fn number(id: &str) -> i64 {
    id.trim_start_matches('A').parse().unwrap_or(0)
}

pub fn make(act: &Act, rule: &str, why: &str) -> Res<String> {
    std::fs::create_dir_all(dir())?;
    let _held = bullpen_core::lock::lock(&dir().join(".lock"))?;
    let id = format!("A{}", all().iter().map(|a| number(s(a, "id"))).max().unwrap_or(0) + 1);
    let mut argv: Vec<String> = act.argv.to_vec();
    if let Some(p) = act.prompt.filter(|_| !argv.iter().any(|a| a.starts_with("--prompt"))) {
        argv.extend(["--prompt".into(), p.into()]);
    }
    let rec = json!({
        "id": id,
        "made": iso_now(),
        "act": act.verb,
        "argv": argv,
        "command": command(act.verb, &argv),
        "repo": act.repo.name(),
        "folder": act.repo.root.display().to_string(),
        "task": act.task.map_or("", |t| s(t, "id")),
        "coordinator": act.coordinator.unwrap_or(""),
        "status": act.task.map_or("", |t| s(t, "status")),
        "rule": rule,
        "why": why,
        "answer": Value::Null,
    });
    write_obj(&path(&id), rec.as_object().expect("an object"))?;
    Ok(id)
}

pub fn command(verb: &str, argv: &[String]) -> String {
    let words: Vec<String> = argv
        .iter()
        .map(
            |a| match a.is_empty() || a.contains(|c: char| c.is_whitespace() || "'\"$`\\".contains(c)) {
                true => format!("'{}'", a.replace('\'', "'\\''")),
                false => a.clone(),
            },
        )
        .collect();
    format!("bullpen {verb} {}", words.join(" ")).trim_end().to_string()
}

pub fn void(a: &Obj) -> Option<String> {
    let (tid, cid) = (s(a, "task"), s(a, "coordinator"));
    if tid.is_empty() && cid.is_empty() {
        return None;
    }
    let Ok(repo) = Repo::new(s(a, "folder")) else {
        return Some(format!("{} isn't a repository bullpen can read now", s(a, "folder")));
    };
    if tid.is_empty() {
        let asked = prompt_of(a)?;
        let shown = crate::answer::coordinator_prompt_now(&repo, cid);
        return (shown.as_deref() != Some(asked))
            .then(|| format!("{cid} isn't at the prompt the chief asked about any more"));
    }
    let Ok(t) = repo.task(tid) else {
        return Some(format!("{tid} is gone"));
    };
    let (then, now) = (s(a, "status"), s(&t, "status"));
    if then != now {
        return Some(format!("{tid} was {then} when the chief asked, and is {now} now"));
    }
    let asked = prompt_of(a)?;
    let shown = crate::answer::prompt_now(&t);
    (shown.as_deref() != Some(asked)).then(|| format!("{tid} isn't at the prompt the chief asked about any more"))
}

fn prompt_of(a: &Obj) -> Option<&str> {
    let argv = a.get("argv").and_then(Value::as_array)?;
    let at = argv.iter().position(|v| v.as_str() == Some("--prompt"))?;
    argv.get(at + 1).and_then(Value::as_str)
}

fn one(id: &str) -> Res<Obj> {
    let id = id.to_uppercase();
    let id = if id.starts_with('A') { id } else { format!("A{id}") };
    match read_obj(&path(&id))? {
        Some(a) => Ok(a),
        None => fail(format!(
            "the chief has no ask {id}: `bullpen chief asks` lists those that wait"
        )),
    }
}

fn answered(a: &mut Obj, answer: &str, said: &str) -> Res<()> {
    a.insert("answer".into(), json!(answer));
    a.insert("answered".into(), json!(iso_now()));
    a.insert("said".into(), json!(said));
    write_obj(&path(s(a, "id")), a)?;
    Ok(())
}

fn the_persons(doing: &str) -> Res<()> {
    if crate::persons::chief_here() {
        return fail(format!(
            "not {doing}: this is the chief's pane, and its asks are the person's to answer"
        ));
    }
    crate::persons::check_anywhere(doing, crate::persons::SAY)
}

fn what(a: &Obj) -> String {
    let on = [s(a, "repo"), s(a, "task"), s(a, "coordinator")]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    format!("{} {on}", s(a, "act"))
}

fn entry(a: &Obj, outcome: &str, said: &str) -> Obj {
    let mut e = Obj::new();
    for key in ["act", "repo", "task", "coordinator", "command", "why"] {
        if !s(a, key).is_empty() {
            e.insert(key.into(), a[key].clone());
        }
    }
    e.insert("outcome".into(), json!(outcome));
    if !said.is_empty() {
        e.insert("said".into(), json!(said));
    }
    e.insert("ask".into(), a["id"].clone());
    e
}

pub fn cmd_asks(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief asks", argv, ASKS);
    let asks = all();
    if a.flag("--json") {
        let out: Vec<Value> = asks
            .into_iter()
            .map(|mut ask| {
                let void = ask["answer"].is_null().then(|| void(&ask)).flatten();
                ask.insert("void".into(), void.map_or(Value::Null, Value::from));
                Value::Object(ask)
            })
            .collect();
        println!("{}", bullpen_core::json::dumps(&Value::Array(out)));
        return Ok(0);
    }
    let waiting: Vec<&Obj> = asks.iter().filter(|a| a["answer"].is_null()).collect();
    if waiting.is_empty() {
        println!("no ask of the chief's waits");
    }
    for ask in waiting {
        let mut line = format!(
            "{}  {}  ({}): {}",
            s(ask, "id"),
            what(ask),
            s(ask, "rule"),
            s(ask, "command")
        );
        if !s(ask, "why").is_empty() {
            line += &format!(" · why: {}", s(ask, "why"));
        }
        if let Some(v) = void(ask) {
            line += &format!(" · void: {v}");
        }
        println!("{line}");
    }
    Ok(0)
}

pub fn cmd_yes(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief yes", argv, YES);
    let mut ask = one(a.arg("ask").unwrap_or(""))?;
    let id = s(&ask, "id").to_string();
    the_persons(&format!("answering the chief's ask {id}"))?;
    if let Some(answer) = ask.get("answer").and_then(Value::as_str) {
        return fail(format!("{id} was answered already: {answer}"));
    }
    if let Some(why) = void(&ask) {
        answered(&mut ask, "void", &why)?;
        log::add(entry(&ask, "refused", &format!("void: {why}")))?;
        let line = format!("Your ask {id} ({}) is void: {why}. Nothing was done", what(&ask));
        heard(&ask, &line);
        return fail(format!("{id} is void, so nothing was run: {why}"));
    }
    let args: Vec<String> = ask["argv"]
        .as_array()
        .map(|v| v.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default();
    let (ok, said) = run_as_person(Path::new(s(&ask, "folder")), s(&ask, "act"), &args)?;
    answered(&mut ask, "yes", &said)?;
    let mut e = entry(&ask, if ok { "done" } else { "failed" }, if ok { "" } else { &said });
    e.insert("yes".into(), json!(true));
    log::add(e)?;
    let came = if ok {
        "it's done".to_string()
    } else {
        format!("it failed: {said}")
    };
    heard(&ask, &format!("The person said yes to {id}: {}; {came}", what(&ask)));
    Ok(if ok { 0 } else { 1 })
}

fn heard(ask: &Obj, line: &str) {
    match Repo::new(s(ask, "folder")) {
        Ok(repo) => hear(&repo, s(ask, "id"), Kind::AskAnswered, line),
        Err(e) => eprintln!("bullpen: the chief wasn't told ({e}): {line}"),
    }
}

fn run_as_person(folder: &Path, act: &str, args: &[String]) -> Res<(bool, String)> {
    let out = std::process::Command::new(self_bin())
        .arg(act)
        .args(args)
        .current_dir(folder)
        .env_remove("REX_BLOCK")
        .stdin(std::process::Stdio::null())
        .output()?;
    print!("{}", String::from_utf8_lossy(&out.stdout));
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    eprint!("{err}");
    let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
    Ok((out.status.success(), squash(last.trim_start_matches("bullpen: "))))
}

pub fn cmd_no(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief no", argv, NO);
    let mut ask = one(a.arg("ask").unwrap_or(""))?;
    let id = s(&ask, "id").to_string();
    the_persons(&format!("answering the chief's ask {id}"))?;
    if let Some(answer) = ask.get("answer").and_then(Value::as_str) {
        return fail(format!("{id} was answered already: {answer}"));
    }
    let why = squash(&a.args("why").join(" "));
    answered(&mut ask, "no", &why)?;
    let said = match why.as_str() {
        "" => "the person said no".to_string(),
        w => format!("the person said no: {w}"),
    };
    log::add(entry(&ask, "refused", &said))?;
    let because = if why.is_empty() {
        String::new()
    } else {
        format!(": {why}")
    };
    heard(&ask, &format!("The person said no to {id} ({}){because}", what(&ask)));
    println!("told the chief no to {id}");
    Ok(0)
}
