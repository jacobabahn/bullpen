//! Every repo bullpen knows, in one snapshot: its root, settings and coordinators, its
//! open tasks with the board's words for each, and its counts (what needs you, what's
//! ready, what's running). `bullpen repos`, `ls --all-repos` and the board's top line
//! read it, and so does mission control. `repos` is its list of repos alone (`news
//! --recent --all-repos`), and `unread` those it leaves out (`doctor --all-repos`).
//!
//! Only files are read, and only these: <state>/repos/*/config.json, each repo's tasks,
//! and doing/ for the panes they name. A `Reader` kept between snapshots (a long-running
//! program's) reads a file again only when its time or size changed. Its `read_repo` reads
//! one repo's tasks the same way, for that repo's board. Whether a coordinator's pane is
//! alive is Rex's to say, so it's asked apart (`Fleet::ask_alive`), and so is whether an
//! Antigravity one that Rex says works waits (`ask_waits`: its turn ended, and a command of
//! its own runs on, its wait for news). `bullpen repos --json` says both of each pane, the
//! chief's too, and `asked_from` reads them back for the board and bullpen web (`Asked`).

use crate::closed;
use crate::config::{load_config, read_own, task_files};
use crate::coordinators;
use crate::json::{self, s, Obj};
use crate::paths::{safe, state};
use crate::task::{awaits_accept, is_closed, needs_you, task_num};
use crate::words::{agent_block, board_order, board_sentence, doing_said, every, mark, Every};
use crate::{Fail, Repo, Res};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub mod chief;
pub use chief::Chief;

/// Every known repo whose checkout is still there, by state folder, and the chief.
#[derive(Debug, Clone, Default)]
pub struct Fleet {
    pub repos: Vec<RepoState>,
    pub chief: Option<Chief>,
}

#[derive(Debug, Clone)]
pub struct RepoState {
    /// its root, state folder and settings (read, never migrated or saved)
    pub repo: Repo,
    pub coordinators: Vec<Coordinator>,
    /// its open tasks, in the board's order
    pub open: Vec<TaskState>,
    /// every task, closed ones too, by number
    pub all: Vec<Obj>,
    pub every: Every,
    pub counts: Counts,
    /// task files that don't parse, each with why: left out of the rest
    pub broken: Vec<String>,
}

/// What you act on and what's under way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// needs or stopped
    pub needs: usize,
    /// ready or finished: waits on your accept or close
    pub ready: usize,
    /// working or in review: an agent on it
    pub running: usize,
}

/// A coordinator: its pane, and what the watcher last noted it doing (doing/<block>.json).
#[derive(Debug, Clone, Default)]
pub struct Coordinator {
    pub id: String,
    pub block: String,
    pub session: String,
    /// Rex's state for its pane ("working", "idle", "done", "blocked"); "" when none noted
    pub state: String,
    pub text: String,
    /// when it was noted (seconds since the epoch)
    pub at: Option<f64>,
    /// is its pane running: None until asked (Fleet::ask_alive)
    pub alive: Option<bool>,
    /// its doing/ note is there but doesn't parse: its state isn't known (not idle)
    pub unread: bool,
    pub agent: crate::task::AgentKind,
    pub waits: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Asked {
    pub alive: bool,
    pub waits: bool,
}

pub fn asked_from(json: &str) -> Option<Vec<(String, String, Asked)>> {
    let v: Value = serde_json::from_str(json.trim()).ok()?;
    let asked = |c: &Value| {
        let alive = c.get("alive").and_then(Value::as_bool)?;
        let waits = c.get("waits").and_then(Value::as_bool).unwrap_or(false);
        Some(Asked { alive, waits })
    };
    let mut out = Vec::new();
    for r in v.get("repos")?.as_array()? {
        let dir = r.get("dir").and_then(Value::as_str).unwrap_or("");
        for c in r.get("coordinators").and_then(Value::as_array).into_iter().flatten() {
            if let (Some(id), Some(a)) = (c.get("id").and_then(Value::as_str), asked(c)) {
                out.push((dir.to_string(), id.to_string(), a));
            }
        }
    }
    if let Some(a) = v.get("chief").and_then(asked) {
        out.push((String::new(), "chief".into(), a));
    }
    Some(out)
}

impl Coordinator {
    /// Its state in a word: "gone", "working", "blocked" (on a question in its pane),
    /// "idle", or "unknown" when its note doesn't parse.
    pub fn word(&self) -> &'static str {
        match (self.alive, self.state.as_str()) {
            (Some(false), _) => "gone",
            _ if self.unread => "unknown",
            (_, "working") if self.waits => "idle",
            (_, "working") => "working",
            (_, "blocked") => "blocked",
            _ => "idle",
        }
    }
}

/// An open task with the board's words for it.
#[derive(Debug, Clone)]
pub struct TaskState {
    pub task: Obj,
    pub mark: &'static str,
    /// the board's sentence (what its agent is doing, when it said, else where it stands)
    pub words: String,
    /// what its agent is doing now, as the board shows it; "" when it hasn't said
    pub doing: String,
}

/// One repo's tasks alone, as its board reads them (Reader::read_repo).
#[derive(Debug, Clone, Default)]
pub struct RepoTasks {
    /// every task, closed ones too, by number
    pub all: Vec<Obj>,
    /// task files that don't parse (maybe caught half-written), each with why: left out
    pub broken: Vec<String>,
    /// what the watcher last noted the agent each task waits on doing, by its pane
    /// (agent_block); a note that's missing or doesn't parse isn't here
    pub doing: HashMap<String, Obj>,
}

/// A file read once, kept with the time and size it had.
#[derive(Debug, Clone)]
struct Seen {
    changed: SystemTime,
    len: u64,
    read: Result<Option<Obj>, String>,
}

/// A change in the same second as a read may share its time: read again until this old.
const SETTLED: Duration = Duration::from_secs(2);

/// Reads the files a snapshot needs; kept between snapshots, it reads again only the
/// files whose time or size changed (or that changed in the last two seconds).
#[derive(Debug, Default)]
pub struct Reader {
    files: HashMap<PathBuf, Seen>,
    /// the files the snapshot being read used: the others are forgotten after it
    used: BTreeSet<PathBuf>,
    open_only: bool,
}

impl Reader {
    pub fn read(&mut self, state: &Path) -> Res<Fleet> {
        self.used.clear();
        let mut out = Vec::new();
        for repo in repos(state)? {
            out.push(self.repo_state(state, repo));
        }
        let chief = self.chief(state);
        self.forget_unused();
        Ok(Fleet { repos: out, chief })
    }

    /// One repo's tasks and what their agents are doing, from its state folder (dir,
    /// <state>/repos/<repo>; the notes are in <state>/doing): what a repo's board reads.
    /// Its settings aren't read: the board reads them its own way.
    pub fn read_repo(&mut self, dir: &Path) -> RepoTasks {
        self.used.clear();
        let (all, broken) = self.tasks(dir);
        let mut doing = HashMap::new();
        if let Some(state) = dir.parent().and_then(Path::parent) {
            for block in all.iter().filter_map(agent_block) {
                if let Some(d) = self.doing(state, &block) {
                    doing.insert(block, d);
                }
            }
        }
        self.forget_unused();
        RepoTasks { all, broken, doing }
    }

    fn forget_unused(&mut self) {
        self.files.retain(|p, _| self.used.contains(p));
    }

    /// A repo's tasks by number, and the files that don't parse, each with why.
    fn tasks(&mut self, dir: &Path) -> (Vec<Obj>, Vec<String>) {
        let mut all = Vec::new();
        let mut broken = Vec::new();
        let read: Vec<Result<Obj, String>> = if self.open_only {
            closed::tasks(dir).into_iter().map(|t| t.map_err(|e| e.0)).collect()
        } else {
            let files = task_files(dir);
            files.iter().filter_map(|p| self.obj(p).transpose()).collect()
        };
        for t in read {
            match t {
                Ok(t) => all.push(t),
                Err(e) => broken.push(e),
            }
        }
        all.sort_by_key(task_num);
        (all, broken)
    }

    fn repo_state(&mut self, state: &Path, repo: Repo) -> RepoState {
        let (all, broken) = self.tasks(&repo.dir);
        let every = every(&all);
        let open = board_order(all.iter().filter(|t| !is_closed(s(t, "status"))).cloned().collect());
        let open: Vec<TaskState> = open
            .into_iter()
            .map(|t| self.task_state(state, &repo, &every, t))
            .collect();
        let coordinators = coordinators::list(&repo.cfg)
            .into_iter()
            .map(|c| self.coordinator(state, c))
            .collect();
        let counts = counts(open.iter().map(|t| &t.task));
        RepoState {
            repo,
            coordinators,
            open,
            all,
            every,
            counts,
            broken,
        }
    }

    fn task_state(&mut self, state: &Path, repo: &Repo, every: &Every, t: Obj) -> TaskState {
        let doing = match agent_block(&t) {
            Some(block) => match self.doing(state, &block) {
                Some(d) => doing_said(&t, &d, None),
                None => String::new(),
            },
            None => String::new(),
        };
        let words = board_sentence(&repo.cfg, &t, every, None, doing.clone());
        TaskState {
            mark: mark(s(&t, "status")),
            words,
            doing,
            task: t,
        }
    }

    fn coordinator(&mut self, state: &Path, c: &Obj) -> Coordinator {
        let mut out = Coordinator {
            id: s(c, "id").into(),
            block: s(c, "block").into(),
            session: s(c, "session").into(),
            agent: crate::task::AgentKind::of(c),
            ..Default::default()
        };
        match self.doing_note(state, &out.block) {
            Ok(Some(d)) => {
                out.state = s(&d, "state").into();
                out.text = s(&d, "text").into();
                out.at = d.get("at").and_then(Value::as_f64);
            }
            Ok(None) => {}
            Err(_) => out.unread = true,
        }
        out
    }

    /// What the watcher noted pane block doing; None when nothing. A note that doesn't
    /// parse is None too: a task then says where it stands, as with no note.
    fn doing(&mut self, state: &Path, block: &str) -> Option<Obj> {
        self.doing_note(state, block).ok().flatten()
    }

    /// The same, with Err for a note that doesn't parse.
    fn doing_note(&mut self, state: &Path, block: &str) -> Result<Option<Obj>, String> {
        if block.is_empty() {
            return Ok(None);
        }
        self.obj(&state.join("doing").join(format!("{}.json", safe(block))))
    }

    /// A JSON object file: None when it's missing, Err with why when it doesn't parse.
    fn obj(&mut self, path: &Path) -> Result<Option<Obj>, String> {
        self.used.insert(path.to_path_buf());
        let Ok(meta) = std::fs::metadata(path) else {
            self.files.remove(path);
            return Ok(None);
        };
        let changed = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let settled = changed.elapsed().is_ok_and(|a| a > SETTLED);
        if let Some(seen) = self.files.get(path) {
            if seen.changed == changed && seen.len == meta.len() && settled {
                return seen.read.clone();
            }
        }
        let read = json::read_obj(path).map_err(|e| e.0);
        self.files.insert(
            path.to_path_buf(),
            Seen {
                changed,
                len: meta.len(),
                read: read.clone(),
            },
        );
        read
    }
}

pub fn read() -> Res<Fleet> {
    Reader::default().read(&state())
}

pub fn read_open() -> Res<Fleet> {
    let mut r = Reader {
        open_only: true,
        ..Default::default()
    };
    r.read(&state())
}

/// <state>/repos/*, sorted.
fn repo_dirs(state: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(state.join("repos")).into_iter().flatten().flatten();
    let mut dirs: Vec<PathBuf> = entries
        .map(|e| e.path())
        .filter(|d| d.join("config.json").is_file())
        .collect();
    dirs.sort();
    dirs
}

/// A known repo the snapshot leaves out because its settings can't be read: its
/// config.json doesn't parse (so which checkout it's for can't be told: no root), or
/// the global config.json doesn't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub dir: PathBuf,
    pub root: Option<PathBuf>,
}

/// What a state folder holds.
enum Known {
    Repo(Repo),
    Unread(Unread, Fail),
    /// its checkout is gone
    Gone,
}

fn known(dir: PathBuf) -> Known {
    let own = match read_own(&dir) {
        Ok(own) => own,
        Err(e) => return Known::Unread(Unread { dir, root: None }, e),
    };
    let root = s(&own, "root");
    if root.is_empty() || !Path::new(root).is_dir() {
        return Known::Gone;
    }
    let root = PathBuf::from(root);
    match load_config(&dir) {
        Ok(cfg) => Known::Repo(Repo {
            root,
            own: own.keys().cloned().collect(),
            dir,
            cfg,
        }),
        Err(e) => Known::Unread(Unread { dir, root: Some(root) }, e),
    }
}

/// The repos the snapshot is of: every known one whose checkout is still there, by
/// state folder, with its settings (read, never migrated or saved). One whose
/// config.json doesn't parse (maybe caught half-written) is left out: its own commands
/// say so. Err when the global config.json doesn't parse.
pub fn repos(state: &Path) -> Res<Vec<Repo>> {
    let mut out = Vec::new();
    for dir in repo_dirs(state) {
        match known(dir) {
            Known::Repo(r) => out.push(r),
            Known::Unread(Unread { root: Some(_), .. }, e) => return Err(e),
            Known::Unread(..) | Known::Gone => {}
        }
    }
    Ok(out)
}

/// The known repos `repos` leaves out (or fails on) because their settings
/// can't be read, by state folder, for `doctor --all-repos` to report.
pub fn unread(state: &Path) -> Vec<Unread> {
    let known = repo_dirs(state).into_iter().map(known);
    known
        .filter_map(|k| match k {
            Known::Unread(u, _) => Some(u),
            _ => None,
        })
        .collect()
}

pub fn counts<'a>(tasks: impl Iterator<Item = &'a Obj>) -> Counts {
    let mut c = Counts::default();
    for t in tasks {
        let st = s(t, "status");
        if needs_you(st) {
            c.needs += 1;
        } else if awaits_accept(st) {
            c.ready += 1;
        } else if matches!(st, "working" | "review") {
            c.running += 1;
        }
    }
    c
}

impl Fleet {
    /// Ask whether each coordinator's pane is running (alive(session, block), Rex's
    /// answer), all at once: each question is a Rex call of its own.
    pub fn ask_alive(&mut self, alive: impl Fn(&str, &str) -> Res<bool> + Sync) {
        let alive = &alive;
        let mut cs: Vec<&mut Coordinator> = self.repos.iter_mut().flat_map(|r| r.coordinators.iter_mut()).collect();
        cs.extend(self.chief.as_mut().map(|c| &mut c.pane));
        std::thread::scope(|scope| {
            for c in cs {
                scope.spawn(move || c.alive = Some(alive(&c.session, &c.block).unwrap_or(false)));
            }
        });
    }

    pub fn ask_waits(&mut self, waits: impl Fn(&str, &str) -> bool + Sync) {
        let waits = &waits;
        let mut cs: Vec<&mut Coordinator> = self.repos.iter_mut().flat_map(|r| r.coordinators.iter_mut()).collect();
        cs.extend(self.chief.as_mut().map(|c| &mut c.pane));
        cs.retain(|c| c.agent == crate::task::AgentKind::Agy && c.word() == "working");
        std::thread::scope(|scope| {
            for c in cs {
                scope.spawn(move || c.waits = waits(&c.session, &c.block));
            }
        });
    }

    /// The whole snapshot as JSON: {"repos": [...], "chief"}, for `bullpen repos --json`.
    pub fn to_json(&self) -> Value {
        json!({
            "repos": self.repos.iter().map(RepoState::to_json).collect::<Vec<_>>(),
            "chief": self.chief.as_ref().map_or(Value::Null, Chief::to_json),
        })
    }
}

impl RepoState {
    pub fn to_json(&self) -> Value {
        let tasks: Vec<Value> = self
            .open
            .iter()
            .map(|t| json!({"mark": t.mark, "words": t.words, "doing": t.doing, "task": t.task}))
            .collect();
        json!({
            "name": self.repo.name(),
            "root": self.repo.root_str(),
            "dir": self.repo.dir.display().to_string(),
            "coordinators": self.coordinators.iter().map(Coordinator::to_json).collect::<Vec<_>>(),
            "counts": {"needs": self.counts.needs, "ready": self.counts.ready, "running": self.counts.running},
            "tasks": tasks,
            "broken": self.broken,
            "settings": self.repo.cfg,
        })
    }
}

impl Coordinator {
    pub fn take(&mut self, asked: Option<Asked>) {
        self.alive = asked.map(|a| a.alive);
        self.waits = asked.is_some_and(|a| a.waits);
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "block": self.block,
            "session": self.session,
            "alive": self.alive,
            "waits": self.waits,
            "word": self.word(),
            "state": self.state,
            "text": self.text,
            "at": self.at,
        })
    }
}

#[cfg(test)]
#[path = "tests/test_fleet.rs"]
mod tests;
