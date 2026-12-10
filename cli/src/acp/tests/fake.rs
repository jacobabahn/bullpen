//! What the acp tests share: a repo of their own with a worker (BP-1, in pane blk-w) and a
//! coordinator (c1, in blk-c), the chief's target (its folder, its record naming pane
//! blk-h), their transcripts written a record at a time as Claude Code writes them, panes
//! that note what a run types and interrupts (and refuse it when told to), bullpen commands
//! that note what a run ran, a rebuild to set off, OpenCode sessions written into a database
//! as OpenCode 2.5.1 writes them (`oc_*`: a message at a `seq`, written again to change it,
//! its parts with it; `oc_turn` is seq 10n to 10n + 3, its message, a command, its words and
//! its idle), and a fake T3 client that talks to `serve` over a pipe, as T3 0.1.16 does,
//! answering the requests a run sends it too, and starts `serve` again on the same pipe with
//! what one carried over.

use super::reload::Carry;
use super::server::{serve, Ctx, Out};
use super::stream::Pace;
use bullpen_core::json::{write_obj, Obj};
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub const WORKER_CHAT: &str = "11111111-1111-4111-8111-111111111111";
pub const COORDINATOR_CHAT: &str = "22222222-2222-4222-8222-222222222222";
pub const REVIEWER_CHAT: &str = "33333333-3333-4333-8333-333333333333";
pub const CHIEF_CHAT: &str = "44444444-4444-4444-8444-444444444444";
pub const OC_WORKER: &str = "ses_da3540000001WorkerSession01";
pub const OC_COORDINATOR: &str = "ses_da3540000002Coordinator001";
pub const OC_REVIEWER: &str = "ses_da3540000003ReviewSession01";

#[allow(dead_code)]
#[path = "../../../../core/src/chat/tests/opencode_db.rs"]
pub mod opencode_db;

pub const FAST: Pace = Pace {
    poll: Duration::from_millis(10),
    grace: Duration::from_millis(300),
    quiet: Duration::from_millis(200),
};

#[derive(Clone, Default)]
pub struct Panes {
    pub did: Arc<Mutex<Vec<(String, String, String)>>>,
    pub refuse: Arc<Mutex<Option<String>>>,
}

impl Panes {
    fn note(&self, what: &str, pane: &crate::host::Agent, words: &str) -> Result<(), String> {
        if let Some(why) = self.refuse.lock().unwrap().clone() {
            return Err(why);
        }
        let did = (what.to_string(), pane.id.clone(), words.to_string());
        self.did.lock().unwrap().push(did);
        Ok(())
    }

    pub fn done(&self) -> Vec<(String, String, String)> {
        self.did.lock().unwrap().clone()
    }
}

impl super::typing::Panes for Panes {
    fn tell(&self, pane: &crate::host::Agent, words: &str) -> Result<(), String> {
        self.note("tell", pane, words)
    }

    fn interrupt(&self, pane: &crate::host::Agent) -> Result<(), String> {
        self.note("interrupt", pane, "")
    }
}

#[derive(Clone, Default)]
pub struct Bullpen {
    pub ran: Arc<Mutex<Vec<Vec<String>>>>,
    pub said: Arc<Mutex<HashMap<String, (bool, String)>>>,
}

impl Bullpen {
    pub fn ran(&self) -> Vec<Vec<String>> {
        self.ran.lock().unwrap().clone()
    }

    pub fn says(&self, command: &str, ok: bool, text: &str) {
        self.said.lock().unwrap().insert(command.into(), (ok, text.into()));
    }
}

impl super::ready::Commands for Bullpen {
    fn run(&self, _root: &Path, args: &[String]) -> (bool, String) {
        self.ran.lock().unwrap().push(args.to_vec());
        let said = self.said.lock().unwrap().get(&args[0]).cloned();
        said.unwrap_or((true, "Done.\n".into()))
    }
}

pub struct World {
    pub repo: Repo,
    pub chief: Repo,
    pub projects: PathBuf,
    pub brain: PathBuf,
    pub opencode: PathBuf,
    pub panes: Panes,
    pub bullpen: Bullpen,
    pub rebuilt: Arc<AtomicBool>,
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
        let task = json!({"id": "BP-1", "title": "Fix the login", "status": "working", "block": "blk-w",
            "session": "s1", "worktree": worktree.display().to_string(), "chat": WORKER_CHAT});
        write_obj(&repo.task_path("BP-1"), task.as_object().unwrap()).unwrap();
        let chief_dir = dir.join("cstate").join("chief");
        std::fs::create_dir_all(&chief_dir).unwrap();
        let rec = json!({"session": "session:chief", "block": "blk-h", "chat": CHIEF_CHAT,
            "started": "2026-12-08T09:00:00+00:00"});
        write_obj(&dir.join("cstate/chief.json"), rec.as_object().unwrap()).unwrap();
        let chief = Repo {
            root: chief_dir.clone(),
            dir: chief_dir,
            cfg: Obj::new(),
            own: Default::default(),
        };
        World {
            repo,
            chief,
            projects,
            brain: dir.join("brain"),
            opencode: dir.join("opencode").join("opencode.db"),
            panes: Panes::default(),
            bullpen: Bullpen::default(),
            rebuilt: Arc::default(),
        }
    }

    pub fn homes(&self) -> super::agent::Homes {
        super::agent::Homes {
            projects: self.projects.clone(),
            brain: self.brain.clone(),
            opencode: self.opencode.clone(),
        }
    }

    pub fn rebuild(&self) {
        self.rebuilt.store(true, Ordering::SeqCst);
    }

    pub fn transcript(&self, who: &str) -> PathBuf {
        let (cwd, chat) = match who {
            "c1" => (self.repo.root.clone(), COORDINATOR_CHAT),
            "chief" => (self.chief.dir.clone(), CHIEF_CHAT),
            "reviewer" => (self.repo.dir.parent().unwrap().join("wt"), REVIEWER_CHAT),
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

    pub fn agy(&mut self, who: &str) {
        match who {
            "chief" => {
                let path = self.chief.dir.parent().unwrap().join("chief.json");
                let mut rec = bullpen_core::json::read_obj(&path).unwrap().unwrap();
                rec.insert("agent".into(), json!("agy"));
                write_obj(&path, &rec).unwrap();
            }
            "c1" => {
                let all = self
                    .repo
                    .cfg
                    .get_mut("coordinators")
                    .and_then(Value::as_array_mut)
                    .unwrap();
                all[0]["agent"] = json!("agy");
            }
            _ => self.task(|t| _ = t.insert("agent".into(), json!("agy"))),
        }
    }

    pub fn agy_transcript(&self, who: &str) -> PathBuf {
        let chat = match who {
            "c1" => COORDINATOR_CHAT,
            "chief" => CHIEF_CHAT,
            "reviewer" => REVIEWER_CHAT,
            _ => WORKER_CHAT,
        };
        let logs = self.brain.join(chat).join(".system_generated/logs");
        std::fs::create_dir_all(&logs).unwrap();
        logs.join("transcript_full.jsonl")
    }

    pub fn write_agy(&self, who: &str, steps: &[Value]) {
        let path = self.agy_transcript(who);
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        for s in steps {
            writeln!(f, "{s}").unwrap();
        }
    }

    pub fn opencode(&mut self, who: &str) {
        match who {
            "c1" => {
                let all = self
                    .repo
                    .cfg
                    .get_mut("coordinators")
                    .and_then(Value::as_array_mut)
                    .unwrap();
                all[0]["agent"] = json!("opencode");
                all[0]["chat"] = json!(OC_COORDINATOR);
            }
            _ => self.task(|t| {
                t.insert("agent".into(), json!("opencode"));
                t.insert("chat".into(), json!(OC_WORKER));
            }),
        }
    }

    pub fn oc_id(who: &str) -> &'static str {
        match who {
            "c1" => OC_COORDINATOR,
            "reviewer" => OC_REVIEWER,
            _ => OC_WORKER,
        }
    }

    pub fn oc_session(&self, who: &str) -> PathBuf {
        self.opencode.join(World::oc_id(who))
    }

    pub fn oc(&self, who: &str, messages: &[(i64, Value)]) {
        oc_write(&self.opencode, World::oc_id(who), messages);
    }

    pub fn oc_later(&self, who: &str, messages: Vec<(i64, Value)>, every: Duration) -> JoinHandle<()> {
        let (db, id) = (self.opencode.clone(), World::oc_id(who));
        std::thread::spawn(move || {
            for m in messages {
                std::thread::sleep(every);
                oc_write(&db, id, &[m]);
            }
        })
    }

    pub fn task(&self, change: impl FnOnce(&mut Obj)) {
        let mut t = self.repo.task("BP-1").unwrap();
        change(&mut t);
        write_obj(&self.repo.task_path("BP-1"), &t).unwrap();
    }

    pub fn append(&self, who: &str, records: Vec<Value>, every: Duration) -> JoinHandle<()> {
        let path = self.transcript(who);
        std::thread::spawn(move || {
            for r in records {
                std::thread::sleep(every);
                let mut f = std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(&path)
                    .unwrap();
                writeln!(f, "{r}").unwrap();
            }
        })
    }

    pub fn ctx(&self) -> Ctx {
        let (repo, known) = (self.repo.clone(), vec![self.repo.clone(), self.chief.clone()]);
        let chief = self.chief.clone();
        let rebuilt = self.rebuilt.clone();
        Ctx {
            homes: self.homes(),
            pace: FAST,
            repo_of: Box::new(move |f| match f == chief.root {
                true => Some(chief.clone()),
                false => (f == Path::new("/p") || f.starts_with(&repo.root)).then(|| repo.clone()),
            }),
            repos: Box::new(move || known.clone()),
            cwd: self.repo.root.clone(),
            panes: Box::new(self.panes.clone()),
            commands: Box::new(self.bullpen.clone()),
            rebuilt: Box::new(move || rebuilt.swap(false, Ordering::SeqCst)),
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

pub fn interrupted(uuid: &str) -> Value {
    typed(uuid, "[Request interrupted by user]")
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

pub fn agy_step(n: u64, kind: &str, more: Value) -> Value {
    let mut step = json!({"step_index": n, "type": kind, "status": "DONE", "created_at": AT});
    for (k, v) in more.as_object().unwrap() {
        step[k] = v.clone();
    }
    step
}

pub fn agy_typed(n: u64, text: &str) -> Value {
    let content =
        format!("<USER_REQUEST>\n{text}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nnow\n</ADDITIONAL_METADATA>");
    agy_step(n, "USER_INPUT", json!({"source": "USER_EXPLICIT", "content": content}))
}

pub fn agy_said(n: u64, text: &str) -> Value {
    agy_step(n, "PLANNER_RESPONSE", json!({"source": "MODEL", "content": text}))
}

pub fn agy_run(n: u64, command: &str) -> Value {
    let call = json!({"name": "run_command", "args": {"CommandLine": command, "toolSummary": ""}});
    agy_step(n, "PLANNER_RESPONSE", json!({"source": "MODEL", "tool_calls": [call]}))
}

pub fn agy_ran(n: u64, out: &str) -> Value {
    let content =
        format!("Created At: {AT}\nCompleted At: {AT}\nCommand exited with code 0.\n\nCommand output:\n{out}");
    agy_step(n, "GENERIC", json!({"source": "MODEL", "content": content}))
}

pub fn agy_cancelled(n: u64) -> Value {
    let content = format!("Created At: {AT}\nCompleted At: {AT}\nStep was canceled");
    agy_step(
        n,
        "GENERIC",
        json!({"source": "MODEL", "status": "CANCELED", "content": content}),
    )
}

pub fn agy_turn(n: u64, opener: &str) -> Vec<Value> {
    let mut t = agy_opening(n, opener);
    t.push(agy_said(10 * n + 3, &format!("Turn {n} done.")));
    t
}

pub fn agy_opening(n: u64, opener: &str) -> Vec<Value> {
    vec![
        agy_typed(10 * n, opener),
        agy_run(10 * n + 1, &format!("make test-{n}")),
        agy_ran(10 * n + 2, &format!("{n} passed")),
    ]
}

pub fn oc_write(db: &Path, session: &str, messages: &[(i64, Value)]) {
    let c = opencode_db::connect(db);
    let info = json!({"id": session, "location": {"directory": "/w"}, "time": {"created": 1, "updated": 1}});
    opencode_db::session(&c, &info);
    for (seq, m) in messages {
        opencode_db::message(&c, session, *seq, m);
    }
}

const OC_AT: i64 = 1_796_850_812_000;

pub fn oc_typed(seq: i64, text: &str) -> (i64, Value) {
    let m = json!({"id": format!("msg_{seq}"), "type": "user", "time": {"created": OC_AT + seq}, "text": text});
    (seq, m)
}

pub fn oc_step(seq: i64, parts: Vec<Value>, done: bool) -> (i64, Value) {
    let mut time = json!({"created": OC_AT + seq});
    if done {
        time["completed"] = json!(OC_AT + seq + 1);
    }
    let m = json!({"id": format!("msg_{seq}"), "type": "assistant", "time": time, "content": parts});
    (seq, m)
}

pub fn oc_idle(seq: i64, outcome: &str) -> (i64, Value) {
    let m = json!({"id": format!("msg_{seq}"), "type": "idle", "time": {"created": OC_AT + seq}, "outcome": outcome});
    (seq, m)
}

pub fn oc_text(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

pub fn oc_shell(call: &str, command: &str, status: &str, out: &str) -> Value {
    let mut state = json!({"status": status, "input": {"command": command}});
    match status {
        "completed" => {
            state["content"] = json!([{"type": "text", "text": format!("{out}\n")}]);
            state["metadata"] = json!({"status": "completed", "exit": 0});
        }
        "error" => {
            state["error"] =
                json!({"type": "tool.execution", "message": "Command interrupted by the user (shell ID: sh_1)."});
            state["metadata"] = json!({"interrupted": true});
        }
        _ => {}
    }
    json!({"type": "tool", "id": call, "name": "shell", "state": state})
}

pub fn oc_turn(n: i64, opener: &str) -> Vec<(i64, Value)> {
    let mut t = oc_opening(n, opener);
    t.push(oc_step(10 * n + 2, vec![oc_text(&format!("Turn {n} done."))], true));
    t.push(oc_idle(10 * n + 3, "succeeded"));
    t
}

pub fn oc_opening(n: i64, opener: &str) -> Vec<(i64, Value)> {
    let call = format!("call_{n}");
    vec![
        oc_typed(10 * n, opener),
        oc_step(
            10 * n + 1,
            vec![oc_shell(
                &call,
                &format!("make test-{n}"),
                "completed",
                &format!("{n} passed"),
            )],
            true,
        ),
    ]
}

type Input = BufReader<Box<dyn Read + Send>>;
type Served = (Input, Option<Carry>);

pub struct Client {
    input: Option<std::io::PipeWriter>,
    lines: Receiver<Value>,
    out: Out,
    server: Option<JoinHandle<Served>>,
    next: u64,
}

impl Client {
    pub fn start(world: &World) -> Client {
        Client::serving(world.ctx())
    }

    pub fn serving(ctx: Ctx) -> Client {
        let (reader, writer) = std::io::pipe().unwrap();
        let (out_r, out_w) = std::io::pipe().unwrap();
        let out = Out::new(out_w);
        let input: Box<dyn Read + Send> = Box::new(reader);
        let server = Some(run(BufReader::new(input), out.clone(), ctx, Carry::default()));
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out_r).lines().map_while(Result::ok) {
                let _ = tx.send(serde_json::from_str(&line).expect("a JSON line"));
            }
        });
        Client {
            input: Some(writer),
            lines,
            out,
            server,
            next: 1_073_741_824,
        }
    }

    pub fn carried(&mut self) -> Carry {
        let (input, carry) = self.stopped();
        let carry = carry.expect("serve stopped for a rebuild");
        self.server = Some(std::thread::spawn(move || (input, None)));
        carry
    }

    pub fn reloaded(&mut self, ctx: Ctx, carry: Carry) {
        let (input, _) = self.stopped();
        let rest = input.into_inner();
        let input: Box<dyn Read + Send> = Box::new(Cursor::new(carry.pending.clone()).chain(rest));
        self.server = Some(run(BufReader::new(input), self.out.clone(), ctx, carry));
    }

    fn stopped(&mut self) -> Served {
        let server = self.server.take().unwrap();
        for _ in 0..1000 {
            if server.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(server.is_finished(), "serve stopped");
        server.join().unwrap()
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

    pub fn asked(&mut self) -> (Vec<Value>, Value) {
        let mut updates = vec![];
        loop {
            let v = self
                .lines
                .recv_timeout(Duration::from_secs(10))
                .expect("a request in time");
            match v["method"].as_str() {
                Some("session/update") => updates.push(v["params"]["update"].clone()),
                Some(_) if !v["id"].is_null() => return (updates, v),
                _ => {}
            }
        }
    }

    pub fn reply(&mut self, request: &Value, result: Value) {
        self.send(json!({"jsonrpc": "2.0", "id": request["id"], "result": result}));
    }

    pub fn cancel(&mut self, session: &str) {
        self.send(json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}}));
    }

    pub fn next_update(&mut self) -> Value {
        loop {
            let v = self
                .lines
                .recv_timeout(Duration::from_secs(10))
                .expect("an update in time");
            if v["method"] == "session/update" {
                return v["params"]["update"].clone();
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

fn run(mut input: Input, out: Out, ctx: Ctx, carry: Carry) -> JoinHandle<Served> {
    std::thread::spawn(move || {
        let carried = serve(&mut input, out, Arc::new(ctx), carry.sessions);
        (input, carried)
    })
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
