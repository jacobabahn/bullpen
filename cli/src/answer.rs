//! Answering a task's prompt from the board, and replying to what the coordinator asked:
//! `prompt`, `answer` and `reply`.
//!
//! A task whose agent is at a prompt can be answered from the board: `prompt` asks its
//! host for the question and its options (Rex reads them off the pane's screen,
//! screen/prompt.rs), and `answer` gives one of them, once it has asked again and found
//! the same question there. A coordinator's own pane is read and answered the same way
//! (`--coordinator`, whose_pane.rs), and so is the chief's (`--chief`), whose prompts are
//! the person's alone to answer. A task the coordinator asked the person about (`ask`) is answered with `reply`:
//! the answer goes to the coordinator, never to the worker.

use crate::agents::{agent, running};
use crate::args::{flag, pos, usage_error, value, Arg, Args, Nargs};
use crate::chief::gate::{gate, Act, Go};
use crate::coordinators::sees_to;
use crate::host::{Agent, Hold};
use crate::news::kind::Kind;
use crate::news::{news, Opts};
use crate::persons;
use crate::prompt_view::Target;
use crate::saves::save;
use crate::screen::prompt::Prompt;
use crate::start::peek::py_int;
use crate::task_line::term_width;
use crate::typing::typing;
use crate::whose_pane::{chief, named, Pane, CHIEF, COORDINATOR, REPO};
use bullpen_core::json::{dumps_line, obj, s, truthy, Obj};
use bullpen_core::repo::repo_root;
use bullpen_core::task::{clip, ok, set_status, waits_on};
use bullpen_core::text::squash;
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};
use std::io::IsTerminal;

const ID: Arg = pos("id", Nargs::One, "the task, like BP-3");
const TASK: Arg = pos("id", Nargs::Maybe, "the task, like BP-3 (none with --coordinator)");

const ANSWER: &[Arg] = &[
    TASK,
    pos(
        "key",
        Nargs::One,
        "the option: its number, or y or n; where several may be chosen, each one's number, as 1,3",
    ),
    value(
        "--prompt",
        "ID",
        "refuse unless it is still this prompt (its id from `prompt`)",
    ),
    COORDINATOR,
    CHIEF,
    REPO,
];
const REPLY: &[Arg] = &[ID, pos("answer", Nargs::Some, "the answer")];
const PROMPT: &[Arg] = &[
    TASK,
    value("--lines", "LINES", "how many lines of screen (default 40)"),
    flag("--json", "print it as JSON, as it does when piped"),
    COORDINATOR,
    CHIEF,
    REPO,
];

pub fn prompt_now(t: &Obj) -> Option<String> {
    let (_, agent) = prompt_pane(t).ok()?;
    agent.question().ok().flatten().map(|p| p.id)
}

pub fn coordinator_prompt_now(repo: &Repo, cid: &str) -> Option<String> {
    let c = crate::coordinators::coordinator(repo, cid)?;
    Agent::of(c).question().ok().flatten().map(|p| p.id)
}

/// (who, agent) the task is stopped on at a prompt. Fails when it isn't at one, or its
/// agent isn't running.
pub fn prompt_pane(t: &Obj) -> Res<(&'static str, Agent)> {
    let id = s(t, "id");
    let who = waits_on(t);
    let Some(who) = who.filter(|_| s(t, "status") == "needs" && s(obj(t, "stop"), "kind") == "prompt") else {
        return fail(format!("{id} isn't waiting at a prompt"));
    };
    let agent = agent(t, who);
    if !agent.alive()? {
        return fail(format!("{id}'s {who} isn't running"));
    }
    Ok((who, agent))
}

/// The pane cmd's arguments name, at a prompt: who is there (worker, reviewer or
/// coordinator), whose it is in the messages (BP-3's worker, c1 in proj) and its agent.
/// A task fails unless it is stopped at a prompt; a coordinator's pane is read as it is.
fn at_prompt(cmd: &str, spec: &[Arg], a: &Args) -> Res<(&'static str, Target, Agent)> {
    if let Some(agent) = chief(cmd, spec, a, true)? {
        let target = Target {
            whose: "the chief".into(),
            named: vec!["--chief".into()],
        };
        return Ok(("chief", target, agent));
    }
    let (repo, pane) = named(cmd, spec, a)?;
    let mut named = match &pane {
        Pane::Task(t) => vec![s(t, "id").to_string()],
        Pane::Coordinator(cid, _) => vec!["--coordinator".into(), cid.clone()],
    };
    if let Some(path) = a.opt("--repo") {
        named.extend(["--repo".into(), path.to_string()]);
    }
    let (who, whose, agent) = at_prompt_of(&repo, pane)?;
    Ok((who, Target { whose, named }, agent))
}

fn at_prompt_of(repo: &Repo, pane: Pane) -> Res<(&'static str, String, Agent)> {
    Ok(match pane {
        Pane::Task(t) => {
            let (who, agent) = prompt_pane(&t)?;
            (who, format!("{}'s {who}", s(&t, "id")), agent)
        }
        Pane::Coordinator(cid, agent) => ("coordinator", format!("{cid} in {}", repo.name()), agent),
    })
}

/// `prompt`: the prompt a task's agent (or a coordinator) is at, with the end of its screen
/// (in colour), as JSON when piped (prompt_view.rs on a terminal). "question" is null when
/// the screen shows none now. "draft": something is half-typed in its input box (never
/// while a question shows: there is no input box then).
pub fn cmd_prompt(argv: &[String]) -> Res<i32> {
    let a = Args::parse("prompt", argv, PROMPT);
    let n = match a.opt("--lines") {
        None => 40,
        Some(v) => py_int(v)
            .unwrap_or_else(|| usage_error("prompt", PROMPT, &format!("argument --lines: invalid int value: '{v}'"))),
    };
    let (who, target, agent) = at_prompt("prompt", PROMPT, &a)?;
    let mut out = json!({"who": who});
    let o = out.as_object_mut().expect("an object");
    let question = agent.question()?;
    let draft = question.is_none() && agent.holds()? == Some(Hold::Draft);
    match question {
        Some(p) => {
            let options: Vec<Value> = p.options.iter().map(|(k, l)| json!([k, l])).collect();
            o.insert("question".into(), json!(p.question));
            o.insert("options".into(), json!(options));
            o.insert("id".into(), json!(p.id));
            o.insert("several".into(), json!(p.checked.is_some()));
            o.insert("checked".into(), json!(p.checked.unwrap_or_default()));
        }
        None => {
            o.insert("question".into(), Value::Null);
            o.insert("options".into(), json!([]));
            o.insert("id".into(), Value::Null);
            o.insert("several".into(), json!(false));
            o.insert("checked".into(), json!([]));
        }
    }
    o.insert("screen".into(), json!(agent.read_end(n, true)?));
    o.insert("draft".into(), json!(draft));
    match a.flag("--json") || !std::io::stdout().is_terminal() {
        true => println!("{}", dumps_line(&out)),
        false => crate::show::print_all(&crate::prompt_view::lines(&out, &target, term_width()))?,
    }
    Ok(0)
}

/// `answer`: press one of the options of the prompt a task's agent (or a coordinator) is
/// at, as the person would in its pane. Refuses unless its screen still shows that
/// prompt (--prompt, its id from `prompt`).
pub fn cmd_answer(argv: &[String]) -> Res<i32> {
    let a = Args::parse("answer", argv, ANSWER);
    if a.flag("--chief") {
        return answer_chief(&a);
    }
    if a.arg("id").is_none() && a.opt("--coordinator").is_none() {
        // a lone positional is taken as the key: the task's ID was given, its key wasn't
        usage_error("answer", ANSWER, "the following arguments are required: key");
    }
    let (repo, pane) = named("answer", ANSWER, &a)?;
    let (task, coordinator) = match &pane {
        Pane::Task(t) => (Some(t.clone()), None),
        Pane::Coordinator(cid, _) => (None, Some(cid.clone())),
    };
    persons::check_agents(&repo, "answering another agent's prompt", persons::SAY)?;
    if let Some(t) = &task {
        crate::hands::take(&repo, s(t, "id"), "answering its prompt")?;
    }
    let (_, whose, agent) = at_prompt_of(&repo, pane)?;
    let p = agent.question()?;
    let Some(p) = p.filter(|p| a.opt("--prompt").is_none_or(|want| p.id == want)) else {
        return fail(format!("{whose} isn't at that prompt any more: nothing was sent"));
    };
    let (keys, label) = keys_for(&p, a.arg("key").unwrap_or(""))?;
    let act = Act {
        verb: "answer",
        argv,
        repo: &repo,
        task: task.as_ref(),
        coordinator: coordinator.as_deref(),
        rule: crate::chief::rules::prompt(&label),
        prompt: Some(&p.id),
    };
    if let Go::Asked = gate(act)? {
        return Ok(0);
    }
    give(&agent, &p, &keys)?;
    println!("answered {whose}: {} ({label})", keys.join(","));
    Ok(0)
}

/// The options given (a key, or where several may be chosen keys as "1,3"), and their
/// labels; fails, so nothing is sent, unless each is one of the prompt's, once.
fn keys_for(p: &Prompt, given: &str) -> Res<(Vec<String>, String)> {
    let keys: Vec<String> = given.to_lowercase().split(',').map(|k| k.trim().to_string()).collect();
    let label_of = |key: &String| p.options.iter().find(|(k, _)| k == key).map(|(_, l)| l.as_str());
    let labels: Vec<&str> = keys.iter().filter_map(label_of).collect();
    if labels.len() < keys.len() || keys.iter().enumerate().any(|(i, k)| keys[..i].contains(k)) {
        let keys: Vec<&str> = p.options.iter().map(|(k, _)| k.as_str()).collect();
        return fail(format!(
            "{given} isn't one of the prompt's options ({}): nothing was sent",
            keys.join(", ")
        ));
    }
    if keys.len() > 1 && p.checked.is_none() {
        return fail(format!(
            "only one option is chosen there, not {given}: nothing was sent"
        ));
    }
    Ok((keys, labels.join(", ")))
}

/// Press them in its pane, as the person would.
fn give(agent: &Agent, p: &Prompt, keys: &[String]) -> Res<()> {
    let at = p.options.iter().position(|(k, _)| *k == keys[0]).unwrap_or(0);
    match (&p.checked, p.chosen) {
        (Some(_), _) => agent.check(p, keys),
        (None, Some(_)) => agent.choose(p, at),
        (None, None) => agent.answer(&keys[0]),
    }
}

fn answer_chief(a: &Args) -> Res<i32> {
    if persons::chief_here() {
        return fail(
            "not answering the chief's prompt: this is the chief's pane, and its prompts are the person's to answer",
        );
    }
    persons::check_anywhere("answering the chief's prompt", persons::SAY)?;
    let key_given = a.arg("id").or(a.arg("key")).unwrap_or("");
    let agent = chief("answer", ANSWER, a, true)?.expect("--chief");
    let p = agent.question()?;
    let Some(p) = p.filter(|p| a.opt("--prompt").is_none_or(|want| p.id == want)) else {
        return fail("the chief isn't at that prompt any more: nothing was sent");
    };
    let (keys, label) = keys_for(&p, key_given)?;
    give(&agent, &p, &keys)?;
    println!("answered the chief: {} ({label})", keys.join(","));
    Ok(0)
}

/// `reply`: the person's answer to what the coordinator asked about a task (`ask`). It
/// goes to the task's coordinator as "BP-3: <answer>": typed into its pane, or as news
/// with config --news monitor. A task asked about while it wasn't stopped goes back to
/// the status it had then. A stopped one leaves needs as `ok` would, or goes to its
/// coordinator when its agent isn't running.
pub fn cmd_reply(argv: &[String]) -> Res<i32> {
    let a = Args::parse("reply", argv, REPLY);
    let repo = Repo::new(repo_root()?)?;
    let mut t = crate::hands::task(&repo, a.arg("id").unwrap_or(""), "replying about it")?;
    let id = s(&t, "id").to_string();
    persons::check_agents(&repo, &format!("replying about {id}"), persons::SAY)?;
    if s(&t, "status") != "needs" || !truthy(t.get("ask")) {
        return fail(format!("{id} has no question from its coordinator to answer"));
    }
    let text = squash(&a.args("answer").join(" "));
    if text.is_empty() {
        return fail("give the answer");
    }
    if sees_to(&repo, &t)?.is_empty() {
        return fail(format!(
            "no coordinator is running to take the answer: `bullpen tell {id}` tells its worker instead"
        ));
    }
    if let Go::Asked = gate(Act::on(argv, &repo, &t, "reply"))? {
        return Ok(0);
    }
    let question = t
        .get("why")
        .filter(|v| truthy(Some(v)))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if truthy(t.get("asked_from")) {
        let was = obj(&t, "asked_from").clone();
        // it wasn't stopped: back to what it was doing
        set_status(&mut t, s(&was, "status"), was.get("why").and_then(Value::as_str), None);
    } else if running(&t, None)? {
        ok(&mut t);
    } else {
        set_status(
            &mut t,
            "triage",
            Some(&clip(&format!("The person answered: {text}"), 160)),
            None,
        );
    }
    save(&repo, &mut t)?;
    typing(|| {
        let typed = match crate::chief::gate::cleared() {
            true => format!("{id}: Chief: {text}"),
            false => format!("{id}: {text}"),
        };
        let who = match crate::chief::gate::cleared() {
            true => "the chief answers for the person",
            false => "the person answers",
        };
        let o = Opts {
            typed: Some(&typed),
            ..Opts::default()
        };
        let line = format!("{id}: {who} \"{}\": {text}", clip(&question, 120));
        news(&repo, &t, Kind::Answer, &line, o)?;
        println!("sent {id}'s answer to its coordinator");
        Ok(())
    })
}
