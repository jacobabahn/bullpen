//! The app's data, from the server's JSON: the snapshot as the sidebar's sections (a
//! coordinator and its tasks, in the order bullpen web's page puts them), and a chat's items
//! merged by their `id` as `chat` events bring new and changed ones.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub repo: String,
    pub id: String,
}

impl Target {
    pub fn is_coordinator(&self) -> bool {
        is_coordinator_id(&self.id)
    }

    pub fn watch(&self) -> String {
        if self.is_coordinator() {
            format!("{}/{}", self.repo, self.id)
        } else {
            format!("{}/{}/worker", self.repo, self.id)
        }
    }

    pub fn key(&self) -> String {
        format!("{}/{}", self.repo, self.id)
    }
}

fn is_coordinator_id(id: &str) -> bool {
    id.strip_prefix('c')
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Amber,
    Red,
    Green,
    Blue,
    Quiet,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub target: Target,
    pub title: String,
    pub state: &'static str,
    pub words: String,
    pub tone: Tone,
    pub status: String,
    pub group: String,
    pub ask: Option<String>,
}

impl Row {
    pub fn closed(&self) -> bool {
        self.group == "done"
    }

    pub fn works(&self) -> bool {
        self.status == "working"
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub repo: String,
    pub head: Option<Row>,
    pub tasks: Vec<Row>,
    pub done: usize,
}

pub fn sections(fleet: &Value) -> Vec<Section> {
    let mut out = vec![];
    for repo in arr(&fleet["repos"]) {
        let name = s(&repo["name"]);
        let first = out.len();
        for c in arr(&repo["coordinators"]) {
            out.push(Section {
                repo: name.clone(),
                head: Some(coordinator_row(&name, c)),
                tasks: vec![],
                done: 0,
            });
        }
        for t in arr(&repo["tasks"]) {
            let coord = s(&t["task"]["coordinator"]);
            let at = (first..out.len())
                .find(|&i| out[i].head.as_ref().is_some_and(|h| h.target.id == coord))
                .unwrap_or(first);
            if at == out.len() {
                out.push(Section {
                    repo: name.clone(),
                    head: None,
                    tasks: vec![],
                    done: 0,
                });
            }
            if s(&t["group"]) == "done" {
                out[at].done += 1;
            } else {
                out[at].tasks.push(task_row(&name, t));
            }
        }
    }
    for sec in &mut out {
        sec.tasks.sort_by_key(|r| rank(r.state));
    }
    out
}

fn coordinator_row(repo: &str, c: &Value) -> Row {
    let word = s(&c["word"]);
    let tone = if s(&c["group"]) == "needs" {
        Tone::Amber
    } else {
        Tone::Quiet
    };
    Row {
        target: Target {
            repo: repo.into(),
            id: s(&c["id"]),
        },
        title: format!("{repo}'s coordinator"),
        state: coordinator_state(&word),
        words: s(&c["text"]),
        tone,
        status: word,
        group: s(&c["group"]),
        ask: None,
    }
}

fn coordinator_state(word: &str) -> &'static str {
    match word {
        "working" => "Working",
        "idle" => "Idle",
        "blocked" => "Needs you",
        "gone" => "Gone",
        _ => "",
    }
}

fn task_row(repo: &str, t: &Value) -> Row {
    let task = &t["task"];
    let status = s(&task["status"]);
    let (state, tone) = status_of(&status);
    Row {
        target: Target {
            repo: repo.into(),
            id: s(&task["id"]),
        },
        title: s(&task["title"]),
        state,
        words: s(&t["words"]),
        tone,
        ask: asked(task, &status),
        status,
        group: s(&t["group"]),
    }
}

fn asked(task: &Value, status: &str) -> Option<String> {
    let asks = !matches!(task["ask"], Value::Null | Value::Bool(false)) && task["ask"] != "";
    (status == "needs" && asks).then(|| s(&task["why"]))
}

pub fn status_of(status: &str) -> (&'static str, Tone) {
    match status {
        "needs" => ("Needs you", Tone::Amber),
        "stopped" => ("Stopped", Tone::Red),
        "ready" => ("Ready", Tone::Green),
        "finished" => ("Finished", Tone::Green),
        "review" => ("In review", Tone::Blue),
        "working" => ("Working", Tone::Quiet),
        "triage" => ("With its coordinator", Tone::Quiet),
        "todo" => ("Queued", Tone::Quiet),
        "done" => ("Done", Tone::Quiet),
        "dropped" => ("Dropped", Tone::Quiet),
        _ => ("", Tone::Quiet),
    }
}

fn rank(state: &str) -> usize {
    [
        "Needs you",
        "Stopped",
        "Ready",
        "Finished",
        "In review",
        "Working",
        "With its coordinator",
        "Queued",
    ]
    .iter()
    .position(|s| *s == state)
    .unwrap_or(8)
}

pub fn row_for(fleet: &Value, target: &Target) -> Option<Row> {
    sections(fleet)
        .into_iter()
        .flat_map(|s| s.head.into_iter().chain(s.tasks))
        .find(|r| &r.target == target)
}

#[derive(Clone, Debug, Default)]
pub struct Chat {
    pub items: Vec<Value>,
    pub cursor: Option<u64>,
    pub transcript: Option<String>,
    pub source: Option<String>,
    pub more: bool,
    pub why: Option<String>,
}

impl Chat {
    pub fn from_page(page: &Value) -> Chat {
        let mut chat = Chat {
            items: arr(&page["items"]).iter().map(prepared).collect(),
            more: page["more"].as_bool().unwrap_or(false),
            ..Chat::default()
        };
        chat.why = page["why"].as_str().map(String::from);
        chat.source = page["source"].as_str().map(String::from);
        chat.take_position(page);
        chat
    }

    pub fn hear(&mut self, event: &Value) {
        if event["reset"].as_bool() == Some(true) {
            *self = Chat::from_page(event);
            return;
        }
        for item in arr(&event["items"]) {
            match self.items.iter_mut().find(|i| i["id"] == item["id"]) {
                Some(old) => *old = prepared(item),
                None => self.items.push(prepared(item)),
            }
        }
        self.take_position(event);
    }

    pub fn prepend(&mut self, page: &Value) {
        let mut earlier: Vec<Value> = arr(&page["items"]).iter().map(prepared).collect();
        earlier.retain(|i| !self.items.iter().any(|j| j["id"] == i["id"]));
        earlier.append(&mut self.items);
        self.items = earlier;
        self.more = page["more"].as_bool().unwrap_or(false);
    }

    fn take_position(&mut self, v: &Value) {
        if let Some(c) = v["cursor"].as_u64() {
            self.cursor = Some(c);
        }
        if let Some(t) = v["transcript"].as_str() {
            self.transcript = Some(t.to_string());
        }
    }

    pub fn first_id(&self) -> Option<String> {
        self.items.first().map(|i| s(&i["id"]))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Working {
    Unknown,
    Idle,
    Turn { ms: u64, doing: String, tool: String },
}

impl Working {
    pub fn from(v: &Value) -> Working {
        match v {
            Value::Bool(false) => Working::Idle,
            Value::Object(_) => Working::Turn {
                ms: v["ms"].as_u64().unwrap_or(0),
                doing: s(&v["doing"]),
                tool: s(&v["tool"]["text"]),
            },
            _ => Working::Unknown,
        }
    }

    pub fn line(&self, since_ms: u64) -> Option<String> {
        let Working::Turn { ms, doing, tool } = self else {
            return None;
        };
        let secs = (ms + since_ms) / 1000;
        let time = if secs >= 60 {
            format!("{} min {} s", secs / 60, secs % 60)
        } else {
            format!("{secs} s")
        };
        let what = match doing.as_str() {
            "thinking" => "Thinking".to_string(),
            "compacting" => "Compacting the conversation".to_string(),
            _ => tool.clone(),
        };
        Some(if what.is_empty() {
            format!("Working · {time}")
        } else {
            format!("Working · {time} · {what}")
        })
    }
}

fn prepared(item: &Value) -> Value {
    let mut item = item.clone();
    if let Some(html) = item["html"].as_str() {
        item["markdown"] = Value::String(crate::html::to_markdown(html));
    }
    item
}

pub fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

pub fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

#[cfg(test)]
#[path = "tests/test_model.rs"]
mod tests;
