//! What the acp tests share: a repo of their own with a worker (BP-1) and a coordinator
//! (c1), their transcripts written a record at a time as Claude Code writes them, and a
//! fake T3 client that talks to `serve` over a pipe, as T3 0.1.16 does.

use super::server::{serve, Ctx, Out};
use super::stream::Pace;
use bullpen_core::json::{write_obj, Obj};
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

pub const WORKER_CHAT: &str = "11111111-1111-4111-8111-111111111111";
pub const COORDINATOR_CHAT: &str = "22222222-2222-4222-8222-222222222222";

pub const FAST: Pace = Pace {
    poll: Duration::from_millis(10),
    grace: Duration::from_millis(300),
    quiet: Duration::from_millis(200),
};

pub struct World {
    pub repo: Repo,
    pub projects: PathBuf,
}

impl World {
    pub fn new(name: &str) -> World {
        let dir = std::env::temp_dir().join(format!("bullpen-acp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (root, state, projects, worktree) = (
            dir.join("proj"),
            dir.join("state"),
            dir.join("projects"),
            dir.join("wt"),
        );
        for d in [&root, &state.join("tasks"), &projects, &worktree] {
            std::fs::create_dir_all(d).unwrap();
        }
        let mut cfg = Obj::new();
        let c1 =
            json!({"id": "c1", "block": "blk-c", "chat": COORDINATOR_CHAT, "started": "2026-12-08T10:00:00+00:00"});
        cfg.insert("coordinators".into(), json!([c1]));
        let repo = Repo {
            root,
            dir: state,
            cfg,
            own: Default::default(),
        };
        let task = json!({"id": "BP-1", "title": "Fix the login", "status": "working",
            "worktree": worktree.display().to_string(), "chat": WORKER_CHAT});
        write_obj(&repo.task_path("BP-1"), task.as_object().unwrap()).unwrap();
        World { repo, projects }
    }

    pub fn transcript(&self, who: &str) -> PathBuf {
        let (cwd, chat) = match who {
            "c1" => (self.repo.root.clone(), COORDINATOR_CHAT),
            _ => (self.repo.dir.parent().unwrap().join("wt"), WORKER_CHAT),
        };
        let folder = bullpen_core::chat::folder(&self.projects, &cwd);
        std::fs::create_dir_all(&folder).unwrap();
        folder.join(format!("{chat}.jsonl"))
    }

    pub fn write(&self, who: &str, records: &[Value]) {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.transcript(who))
            .unwrap();
        for r in records {
            writeln!(f, "{r}").unwrap();
        }
    }

    pub fn ctx(&self) -> Ctx {
        let (repo, known) = (self.repo.clone(), self.repo.clone());
        Ctx {
            projects: self.projects.clone(),
            pace: FAST,
            repo_of: Box::new(move |f| (f == Path::new("/p") || f.starts_with(&repo.root)).then(|| repo.clone())),
            repos: Box::new(move || vec![known.clone()]),
            cwd: self.repo.root.clone(),
        }
    }
}

const AT: &str = "2026-12-08T10:00:00.000Z";

pub fn typed(uuid: &str, text: &str) -> Value {
    json!({"type": "user", "uuid": uuid, "timestamp": AT, "message": {"content": text}})
}

pub fn said(uuid: &str, text: &str) -> Value {
    json!({"type": "assistant", "uuid": uuid, "timestamp": AT,
        "message": {"id": format!("msg-{uuid}"), "content": [{"type": "text", "text": text}]}})
}

pub fn bash(uuid: &str, id: &str, command: &str) -> Value {
    json!({"type": "assistant", "uuid": uuid, "timestamp": AT, "cwd": "/w",
        "message": {"id": format!("msg-{uuid}"), "content": [{"type": "tool_use", "id": id, "name": "Bash",
            "input": {"command": command}}]}})
}

pub fn result(uuid: &str, id: &str, out: &str) -> Value {
    json!({"type": "user", "uuid": uuid, "timestamp": AT,
        "message": {"content": [{"type": "tool_result", "tool_use_id": id, "is_error": false, "content": out}]}})
}

pub fn stop(uuid: &str) -> Value {
    json!({"type": "system", "subtype": "stop_hook_summary", "uuid": uuid, "timestamp": AT})
}

pub fn turn(n: usize, opener: &str) -> Vec<Value> {
    let mut t = opening(n, opener);
    t.push(stop(&format!("t{n}-stop")));
    t
}

pub fn opening(n: usize, opener: &str) -> Vec<Value> {
    vec![
        typed(&format!("t{n}-in"), opener),
        bash(&format!("t{n}-call"), &format!("toolu-{n}"), &format!("make test-{n}")),
        result(&format!("t{n}-out"), &format!("toolu-{n}"), &format!("{n} passed")),
        said(&format!("t{n}-said"), &format!("Turn {n} done.")),
    ]
}

pub struct Client {
    input: Option<std::io::PipeWriter>,
    lines: Receiver<Value>,
    server: Option<JoinHandle<()>>,
    next: u64,
}

impl Client {
    pub fn start(world: &World) -> Client {
        Client::serving(world.ctx())
    }

    pub fn serving(ctx: Ctx) -> Client {
        let (reader, writer) = std::io::pipe().unwrap();
        let (out_r, out_w) = std::io::pipe().unwrap();
        let ctx = Arc::new(ctx);
        let server = std::thread::spawn(move || serve(BufReader::new(reader), Out::new(out_w), ctx));
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out_r).lines().map_while(Result::ok) {
                let _ = tx.send(serde_json::from_str(&line).expect("a JSON line"));
            }
        });
        Client {
            input: Some(writer),
            lines,
            server: Some(server),
            next: 1_073_741_824,
        }
    }

    pub fn send(&mut self, v: Value) {
        let w = self.input.as_mut().unwrap();
        writeln!(w, "{v}").unwrap();
    }

    pub fn request(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next;
        self.next += 1;
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params, "id": id}));
        id
    }

    pub fn answer(&mut self, id: u64) -> (Vec<Value>, Value) {
        let mut updates = vec![];
        loop {
            let v = self
                .lines
                .recv_timeout(Duration::from_secs(10))
                .expect("an answer in time");
            if v["id"] == json!(id) {
                return (updates, v);
            }
            if v["method"] == "session/update" {
                updates.push(v["params"]["update"].clone());
            }
        }
    }

    pub fn call(&mut self, method: &str, params: Value) -> (Vec<Value>, Value) {
        let id = self.request(method, params);
        self.answer(id)
    }

    pub fn session(&mut self) -> String {
        self.session_in("/p")
    }

    pub fn session_in(&mut self, cwd: &str) -> String {
        let (_, init) = self.call("initialize", json!({"protocolVersion": 2, "clientCapabilities": {}}));
        assert_eq!(init["result"]["protocolVersion"], 1);
        let (_, new) = self.call("session/new", json!({"cwd": cwd, "mcpServers": []}));
        new["result"]["sessionId"].as_str().unwrap().to_string()
    }

    pub fn prompt(&mut self, session: &str, text: &str) -> u64 {
        let text = format!(
            "[T3 Code: this message came through T3 Code's tools, not from the user typing in this chat.]\n\n{text}"
        );
        self.request(
            "session/prompt",
            json!({"sessionId": session, "prompt": [{"type": "text", "text": text}]}),
        )
    }

    pub fn close(mut self) {
        self.input.take();
        if let Some(s) = self.server.take() {
            s.join().unwrap();
        }
    }
}

pub fn texts(updates: &[Value]) -> Vec<String> {
    updates
        .iter()
        .filter(|u| u["sessionUpdate"] == "agent_message_chunk")
        .map(|u| u["content"]["text"].as_str().unwrap_or("").to_string())
        .collect()
}

pub fn commands(updates: &[Value]) -> Vec<String> {
    updates
        .iter()
        .filter(|u| u["sessionUpdate"] == "tool_call")
        .map(|u| u["rawInput"]["command"].as_str().unwrap_or("").to_string())
        .collect()
}
