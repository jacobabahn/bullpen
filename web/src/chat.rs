//! A chat as the page gets it (`GET /api/chat/{repo}/{id}?who=&before=`, the `chat`
//! event): whose it is (a task's worker or reviewer, or a coordinator, named by its
//! repo's name and its ID), its transcript found from the snapshot (the session ID
//! bullpen recorded, else matched by title: bullpen_core::chat::find; a coordinator's, as
//! its Stop hook or `up` last recorded it), and its items as
//! the page draws them: what the agent said as HTML (markdown.rs), an AskUserQuestion's
//! fields alone, never a record. A page is the last 200 items, or the 200 before one.

use crate::markdown;
use bullpen_core::chat::{self, Agent, Item, Kind, Source, Unfound};
use bullpen_core::task::AgentKind;
use bullpen_core::timeutil::parse;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::time::SystemTime;

/// How many items a page has.
pub const PAGE: usize = 200;

/// Whose chat is asked for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub repo: String,
    pub id: String,
    pub reviewer: bool,
}

impl Target {
    /// From the route's parts; `who` is `worker` (or nothing) or `reviewer`.
    pub fn new(repo: &str, id: &str, who: Option<&str>) -> Result<Target, String> {
        let reviewer = match who.unwrap_or("") {
            "" | "worker" => false,
            "reviewer" => true,
            w => return Err(format!("who is worker or reviewer, not {w:?}")),
        };
        Ok(Target {
            repo: repo.into(),
            id: id.into(),
            reviewer,
        })
    }

    pub fn chief() -> Target {
        Target {
            repo: String::new(),
            id: "chief".into(),
            reviewer: false,
        }
    }

    pub fn is_chief(&self) -> bool {
        self.repo.is_empty() && self.id == "chief"
    }

    /// From `/events?watch={repo}/{id}[/{who}]`, or `watch=chief`.
    pub fn watched(watch: &str) -> Option<Target> {
        if watch == "chief" {
            return Some(Target::chief());
        }
        let mut parts = watch.split('/');
        let (repo, id) = (parts.next()?, parts.next()?);
        let who = parts.next();
        if repo.is_empty() || id.is_empty() || parts.next().is_some() {
            return None;
        }
        Target::new(repo, id, who).ok()
    }

    fn who(&self) -> &'static str {
        if self.reviewer {
            "reviewer"
        } else {
            "worker"
        }
    }
}

/// Where a chat's transcript is looked for: whose it is, the session ID recorded for
/// it, and the folder it runs in. The same Where finds the same file, so a stream looks
/// again only when it changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Where {
    /// `{repo, id, who}`: `who` is `coordinator` for a coordinator's
    pub agent: Value,
    whose: Agent,
    chat: String,
    pub cwd: PathBuf,
    /// the agent it runs, whose transcript is read as that (OpenCode's as Claude Code's, for now)
    kind: AgentKind,
    /// its repo's state folder, which tells its Antigravity conversations from others'
    dir: PathBuf,
    /// a transcript matched by title is its own only if written since then
    since: Option<SystemTime>,
}

/// Why a chat can't be had: no such repo, task or coordinator in the snapshot (404), or
/// it was asked for wrongly (a coordinator's reviewer: 400).
#[derive(Debug, PartialEq)]
pub enum Missing {
    Unknown(String),
    Wrong(String),
}

/// Where the chat is, from the snapshot as the page has it (fleet.rs's JSON).
pub fn locate(snapshot: &Value, t: &Target) -> Result<Where, Missing> {
    if t.is_chief() {
        return chief(snapshot);
    }
    let repos = snapshot.get("repos").and_then(Value::as_array);
    let repo = repos
        .into_iter()
        .flatten()
        .find(|r| text(r, "name") == t.repo)
        .ok_or_else(|| Missing::Unknown(format!("no repo named {}", t.repo)))?;
    let dir = PathBuf::from(text(repo, "dir"));
    let entries = repo.get("coordinators").and_then(Value::as_array);
    if let Some(c) = entries.into_iter().flatten().find(|c| text(c, "id") == t.id) {
        if t.reviewer {
            return Err(Missing::Wrong(format!("{} is a coordinator: it has no reviewer", t.id)));
        }
        return Ok(Where {
            agent: json!({"repo": t.repo, "id": t.id, "who": "coordinator"}),
            whose: Agent::Coordinator(t.repo.clone()),
            chat: text(&c["chat"], "session").into(),
            cwd: text(repo, "root").into(),
            kind: kind_in(&c["chat"]),
            dir,
            since: parse(text(&c["chat"], "since")).map(SystemTime::from),
        });
    }
    let tasks = repo.get("tasks").and_then(Value::as_array);
    let task = tasks
        .into_iter()
        .flatten()
        .filter_map(|e| e.get("task").and_then(Value::as_object))
        .find(|task| task.get("id").and_then(Value::as_str) == Some(t.id.as_str()))
        .ok_or_else(|| Missing::Unknown(format!("no task or coordinator {} in {}", t.id, t.repo)))?;
    let runs = match t.reviewer {
        true => bullpen_core::json::obj(task, "review"),
        false => task,
    };
    Ok(Where {
        agent: json!({"repo": t.repo, "id": t.id, "who": t.who()}),
        whose: match t.reviewer {
            true => Agent::Reviewer(t.id.clone()),
            false => Agent::Worker(t.id.clone()),
        },
        chat: chat::recorded(task, t.reviewer).into(),
        cwd: task.get("worktree").and_then(Value::as_str).unwrap_or("").into(),
        kind: AgentKind::of(runs),
        dir,
        since: None,
    })
}

/// The agent a coordinator's or the chief's `chat` in the snapshot says it runs: it says
/// only Antigravity's (`agy`).
fn kind_in(chat: &Value) -> AgentKind {
    match chat["agy"] == true {
        true => AgentKind::Agy,
        false => AgentKind::Claude,
    }
}

fn chief(snapshot: &Value) -> Result<Where, Missing> {
    let c = &snapshot["chief"];
    if !c.is_object() {
        return Err(Missing::Unknown(
            "no chief has started: Start the chief starts one".into(),
        ));
    }
    Ok(Where {
        agent: json!({"repo": "", "id": "chief", "who": "chief"}),
        whose: Agent::Chief,
        chat: text(&c["chat"], "session").into(),
        cwd: text(c, "folder").into(),
        kind: kind_in(&c["chat"]),
        dir: text(c, "folder").into(),
        since: parse(text(&c["chat"], "since")).map(SystemTime::from),
    })
}

impl Where {
    /// Its transcript, and how it was found; why not, when there's none (yet).
    pub fn find(&self) -> Result<(PathBuf, Source), Unfound> {
        match self.kind {
            AgentKind::Agy => chat::agy::find(
                &chat::agy::brain(),
                &self.chat,
                &self.cwd,
                &self.whose,
                &self.dir,
                self.since,
            ),
            AgentKind::Claude | AgentKind::OpenCode => {
                chat::find(&chat::projects(), &self.chat, &self.cwd, &self.whose, self.since)
            }
        }
    }

    pub fn agy_transcript(&self) -> Option<PathBuf> {
        (self.kind == AgentKind::Agy)
            .then(|| self.find().ok())
            .flatten()
            .map(|(file, _)| file)
    }

    /// Whether a transcript found like this may be about to give way to the one recorded,
    /// which isn't there yet.
    pub fn awaited(&self, found: Source) -> bool {
        found == Source::Title && !self.chat.is_empty()
    }
}

/// What the page says of a chat that is empty because none is recorded and the one to be
/// guessed is too old.
const OLD: &str = "bullpen hasn't recorded which conversation is its own, and the newest with its name is from \
                   before it started, or before its last turn. `bullpen up --here` in its pane records it.";

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// The answer for a page of the chat: `{agent, source, why, items, cursor, transcript,
/// more}`, the agent with its transcript's title and permission mode. `page` is
/// Open::page's (None: no transcript, so no items).
pub fn answer(w: &Where, found: Result<Source, Unfound>, page: Option<Value>) -> Value {
    let page = page.unwrap_or_else(
        || json!({"title": null, "mode": null, "items": [], "cursor": 0, "transcript": null, "more": false}),
    );
    let mut agent = w.agent.clone();
    agent["title"] = page["title"].clone();
    agent["mode"] = page["mode"].clone();
    if w.kind == AgentKind::Agy {
        agent["agy"] = json!(true);
    }
    json!({
        "agent": agent,
        "source": found.map_or("none", Source::word),
        "why": (found == Err(Unfound::Old) && w.chat.is_empty()).then_some(OLD),
        "items": page["items"],
        "cursor": page["cursor"],
        "transcript": page["transcript"],
        "more": page["more"],
    })
}

/// The items to send for a page: the last PAGE before the item `before` (or the end),
/// and whether there are earlier ones. None when `before` isn't one of them.
pub fn page<'a>(items: &[&'a Item], before: Option<&str>) -> Option<(Vec<&'a Item>, bool)> {
    let end = match before {
        Some(id) => items.iter().position(|i| i.id == id)?,
        None => items.len(),
    };
    let start = end.saturating_sub(PAGE);
    Some((items[start..end].to_vec(), start > 0))
}

/// An item as the page gets it (`Item::json`): what the agent said as HTML in place of
/// its Markdown, and an AskUserQuestion's questions and answers with their own fields
/// alone (nothing else the tool's input or result had).
pub fn item(i: &Item) -> Value {
    let mut v = i.json();
    match &i.kind {
        Kind::Said { text } => {
            if let Some(o) = v.as_object_mut() {
                o.remove("text");
                o.insert("html".into(), json!(markdown::html(text)));
            }
        }
        Kind::Question { questions, answers, .. } => {
            v["questions"] = json!(questions_only(questions));
            v["answers"] = answers.as_ref().map_or(Value::Null, |a| json!(strings(a)));
        }
        _ => {}
    }
    v
}

/// `[{question, header, multiSelect, options: [{label, description}]}]`.
fn questions_only(questions: &Value) -> Vec<Value> {
    let qs = questions.as_array().into_iter().flatten();
    qs.map(|q| {
        let options = q.get("options").and_then(Value::as_array).into_iter().flatten();
        let options: Vec<Value> = options
            .map(|o| json!({"label": text(o, "label"), "description": text(o, "description")}))
            .collect();
        json!({
            "question": text(q, "question"),
            "header": text(q, "header"),
            "multiSelect": q.get("multiSelect").and_then(Value::as_bool).unwrap_or(false),
            "options": options,
        })
    })
    .collect()
}

/// The answers chosen, question to answer, the strings alone.
fn strings(answers: &Value) -> Map<String, Value> {
    let all = answers.as_object().into_iter().flatten();
    all.filter(|(_, a)| a.is_string())
        .map(|(q, a)| (q.clone(), a.clone()))
        .collect()
}

#[cfg(test)]
#[path = "tests/test_chat.rs"]
mod tests;
