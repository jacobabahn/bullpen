//! Records into chat items (`Chat`): the brief, your messages, the coordinator's, news
//! lines, what the agent said, its tool calls grouped into one line a run, questions
//! (AskUserQuestion), dividers and errors. Fed a transcript's lines in order, it keeps
//! what it made and which items are new or changed since it was last asked
//! (`take_changed`), so a file read on from its offset sends only those. An item keeps
//! its `id` as it changes (a tool line whose call finished, a question answered, a
//! queued message taken in, a call read again with its input whole: OpenCode's, first
//! read while its input still comes). A tool call keeps its command's first line (Bash's,
//! Antigravity's run_command) and the end of its output once it finished, failed or not,
//! for bullpen acp. It counts the turns that ended (`turns_ended`: a Stop hook ran, the
//! turn's length was written, Antigravity's turn ended (agy.rs), or the person pressed
//! esc, after something was said or typed), so a reader that feeds lines one by one knows
//! the line that ended each.

use super::agy;
use super::pastes::{self, Part};
use super::records::{self, str_at, Call, Outcome, Record};
use crate::marks::{behind_margin, NEWS};
use crate::timeutil;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

/// A chat item: its ID (the record it started from, or its first tool call's), the
/// time it started, and what it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub at: String,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// The first message, bullpen's "You are the …", and the brief it names, if any.
    Brief {
        text: String,
        file: Option<String>,
    },
    /// What the person typed.
    You {
        text: String,
    },
    /// What a coordinator typed (`Coordinator: ` taken off).
    Coordinator {
        text: String,
    },
    Chief {
        text: String,
    },
    /// A news line, or a message bullpen typed to a worker itself (`bullpen · ` taken
    /// off, and the margin of the lines after it), and the task it names first.
    News {
        text: String,
        task: Option<String>,
    },
    /// The agent's words, as Markdown.
    Said {
        text: String,
    },
    /// A run of tool calls between two things said, and when its last result came.
    Tools {
        calls: Vec<ToolCall>,
        until: String,
    },
    /// An AskUserQuestion: its questions (the tool's input) and, once it has its
    /// result, the answers chosen or the error.
    Question {
        questions: Value,
        answers: Option<Value>,
        error: Option<String>,
    },
    /// A turn ended, after this long.
    Worked {
        ms: u64,
    },
    Compacted,
    /// The person pressed esc: Claude Code's "[Request interrupted by user]", agy's cancelled call.
    Interrupted,
    Error {
        text: String,
    },
    /// Typed while the agent worked, waiting its turn; `gone` once taken in or taken back.
    Queued {
        text: String,
        gone: bool,
    },
}

/// One call in a tool line: its tool, what it did in a few words, and how it went.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub what: String,
    /// What its line says while it runs: "Running python3 tests/run.py".
    pub doing: String,
    pub state: State,
    /// A failed call's first lines, and the end of its output.
    pub error: Option<String>,
    pub tail: Option<String>,
    pub command: String,
    pub out: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Running,
    Done,
    Failed,
}

/// A transcript's chat so far, and its header's title and permission mode.
#[derive(Default)]
pub struct Chat {
    items: Vec<Item>,
    /// A call's ID to its item, and its place in a tool line (None: a question).
    calls: HashMap<String, (usize, Option<usize>)>,
    /// The tool line still open: calls join it until something else is said.
    run: Option<usize>,
    /// The last item said, and its API message: its next text block joins it.
    said: Option<(usize, String)>,
    seen: HashSet<String>,
    /// Queued items not yet gone, oldest first.
    queued: Vec<usize>,
    /// The deliveries whose removal from the queue came, and not yet what was delivered.
    removed: HashSet<String>,
    changed: BTreeSet<usize>,
    started: bool,
    /// where the agent runs, as Antigravity's calls don't say
    cwd: String,
    ended: usize,
    open: bool,
    /// Antigravity's calls that wait for their results, which come in this order, and the
    /// step that made them
    unanswered: (String, VecDeque<String>),
    pub title: Option<String>,
    pub mode: Option<String>,
}

const COORDINATOR: &str = "Coordinator: ";
const CHIEF: &str = "Chief: ";
/// bullpen's first message to every agent it starts begins so.
const OPENING: &str = "You are the ";
/// What Claude Code writes as a user's message when the person presses esc ("… for
/// tool use" when it stopped a call).
const INTERRUPTED: &str = "[Request interrupted by user";
/// Typed text that is Claude Code's, not anyone's message: slash commands and their
/// output, `!` commands, a subagent's report, reminders, notifications (a notice is
/// read for its news; one queued waits unseen).
const HIDDEN_TAGS: [&str; 7] = [
    "<agent-message",
    "<command-",
    "<local-command-",
    "<bash-",
    "<system-reminder>",
    "<user-prompt-submit-hook>",
    "<task-notification>",
];
/// How much of a failed call's output an item keeps, and of what a call did.
const ERROR_LINES: usize = 3;
const TAIL_LINES: usize = 10;
const WHAT_CHARS: usize = 200;

impl Chat {
    pub fn new() -> Chat {
        Chat::default()
    }

    pub fn with_cwd(cwd: String) -> Chat {
        Chat { cwd, ..Chat::default() }
    }

    pub fn turns_ended(&self) -> usize {
        self.ended
    }

    fn end_turn(&mut self) {
        if std::mem::take(&mut self.open) {
            self.ended += 1;
        }
    }

    /// Every item, oldest first; queued ones that are gone are left out.
    pub fn items(&self) -> Vec<&Item> {
        self.items
            .iter()
            .filter(|i| !matches!(i.kind, Kind::Queued { gone: true, .. }))
            .collect()
    }

    /// Every item, oldest first, queued ones that are gone too (a reader that has one
    /// needs to hear it went).
    pub fn all(&self) -> &[Item] {
        &self.items
    }

    /// The items made or changed since the last call, oldest first.
    pub fn take_changed(&mut self) -> Vec<Item> {
        let changed = std::mem::take(&mut self.changed);
        changed.into_iter().map(|i| self.items[i].clone()).collect()
    }

    /// Feed a transcript's line.
    pub fn line(&mut self, line: &str) {
        for r in records::parse(line) {
            self.record(r);
        }
    }

    pub fn record(&mut self, r: Record) {
        if matches!(
            r,
            Record::Typed { .. } | Record::Said { .. } | Record::Compacted { .. } | Record::Error { .. }
        ) {
            self.unanswered.1.clear();
        }
        match r {
            Record::Title(t) => self.title = Some(t),
            Record::Mode(m) => self.mode = Some(m),
            Record::Typed { uuid, at, text } => {
                self.unqueue(bash_input(&text).unwrap_or(&text));
                self.typed(uuid, at, text);
            }
            Record::Notice { uuid, at, text } => {
                self.unqueue(&text);
                self.notice(uuid, at, &text);
            }
            Record::Absorbed { delivery, record } => {
                if delivery.is_empty() || !self.removed.remove(&delivery) {
                    self.record(*record);
                } else {
                    self.taken_in(*record);
                }
            }
            Record::Result(o) => self.result(o),
            Record::Said {
                uuid,
                at,
                message,
                text,
            } => self.said(uuid, at, message, text),
            Record::Call(c) => self.call(c),
            Record::Worked { uuid, at, ms } => {
                self.push(uuid, at, Kind::Worked { ms });
                self.end_turn();
            }
            Record::Stopped => self.end_turn(),
            Record::Interrupted { uuid, at } => {
                if !self.items.last().is_some_and(|i| i.kind == Kind::Interrupted) {
                    self.push(uuid, at, Kind::Interrupted);
                }
            }
            Record::Compacted { uuid, at } => _ = self.push(uuid, at, Kind::Compacted),
            Record::Error { uuid, at, text } => _ = self.push(uuid, at, Kind::Error { text }),
            Record::Queued { at, text } => self.queue(at, text),
            Record::Unqueued { text, delivery } => {
                self.unqueue(&text);
                if !delivery.is_empty() {
                    self.removed.insert(delivery);
                }
            }
            Record::AllUnqueued => self.unqueue_all(),
        }
    }

    /// Add an item; it closes the tool line before it. A record seen already (by its
    /// ID) adds nothing.
    fn push(&mut self, id: String, at: String, kind: Kind) -> Option<usize> {
        if !id.is_empty() && !self.seen.insert(id.clone()) {
            return None;
        }
        self.run = None;
        self.said = None;
        let ends = matches!(kind, Kind::Interrupted);
        self.open |= !matches!(
            kind,
            Kind::Worked { .. } | Kind::Compacted | Kind::Error { .. } | Kind::Queued { .. } | Kind::Interrupted
        );
        self.items.push(Item { id, at, kind });
        if ends {
            self.end_turn();
        }
        let i = self.items.len() - 1;
        self.changed.insert(i);
        Some(i)
    }

    fn typed(&mut self, uuid: String, at: String, text: String) {
        if let Some(kind) = typed_kind(&text, !self.started) {
            self.started = true;
            self.push(uuid, at, kind);
        }
    }

    /// A notice says nothing but for the news lines in it (news by monitor, or handed
    /// to a coordinator by its Stop hook): an item each.
    fn notice(&mut self, uuid: String, at: String, text: &str) {
        for (n, line) in news_in(text).into_iter().enumerate() {
            let id = if n == 0 { uuid.clone() } else { format!("{uuid}.{n}") };
            self.push(id, at.clone(), news(&line));
        }
    }

    /// The agent's words: an item a message, its text blocks joined.
    fn said(&mut self, uuid: String, at: String, message: String, text: String) {
        if let Some((i, m)) = &self.said {
            if *m == message && !message.is_empty() {
                let i = *i;
                if let Kind::Said { text: was } = &mut self.items[i].kind {
                    was.push_str("\n\n");
                    was.push_str(&text);
                }
                self.changed.insert(i);
                return;
            }
        }
        if let Some(i) = self.push(uuid, at, Kind::Said { text }) {
            self.said = Some((i, message));
        }
    }

    /// A tool call joins the open tool line, or starts one; an AskUserQuestion is an
    /// item of its own.
    fn call(&mut self, mut c: Call) {
        if c.id.is_empty() {
            return;
        }
        if let Some(&(i, place)) = self.calls.get(&c.id) {
            return self.called_again(i, place, c);
        }
        if agy::is_call(&c.id) {
            c.cwd = self.cwd.clone();
            if self.unanswered.0 != c.message {
                self.unanswered = (c.message.clone(), VecDeque::new());
            }
            self.unanswered.1.push_back(c.id.clone());
            if c.name == "ask_question" {
                c.name = "AskUserQuestion".into();
                c.input["questions"] = agy::questions(c.input.get("questions"));
            }
        }
        if c.name == "AskUserQuestion" {
            let questions = c.input.get("questions").cloned().unwrap_or(Value::Null);
            let kind = Kind::Question {
                questions,
                answers: None,
                error: None,
            };
            if let Some(i) = self.push(c.id.clone(), c.at, kind) {
                self.calls.insert(c.id, (i, None));
            }
            return;
        }
        let what = what(&c);
        let call = ToolCall {
            id: c.id.clone(),
            name: c.name.clone(),
            doing: doing(&c, &what),
            what,
            state: State::Running,
            error: None,
            tail: None,
            command: command(&c),
            out: None,
        };
        let i = match self.run {
            Some(i) => i,
            None => {
                let kind = Kind::Tools {
                    calls: vec![],
                    until: c.at.clone(),
                };
                let Some(i) = self.push(c.id.clone(), c.at, kind) else {
                    return;
                };
                self.run = Some(i);
                i
            }
        };
        if let Kind::Tools { calls, .. } = &mut self.items[i].kind {
            calls.push(call);
            self.calls.insert(c.id, (i, Some(calls.len() - 1)));
        }
        self.changed.insert(i);
    }

    fn called_again(&mut self, i: usize, place: Option<usize>, c: Call) {
        let what = what(&c);
        match (&mut self.items[i].kind, place) {
            (Kind::Tools { calls, .. }, Some(k)) if calls[k].what != what || calls[k].command != command(&c) => {
                let call = &mut calls[k];
                call.doing = doing(&c, &what);
                call.command = command(&c);
                call.what = what;
            }
            (Kind::Question { questions, .. }, None) if c.name == "AskUserQuestion" => {
                let asked = c.input.get("questions").cloned().unwrap_or(Value::Null);
                if *questions == asked {
                    return;
                }
                *questions = asked;
            }
            _ => return,
        }
        self.changed.insert(i);
    }

    /// A result completes its call; one whose call isn't in this chat is dropped.
    fn result(&mut self, mut o: Outcome) {
        if o.id.is_empty() {
            o.id = self.unanswered.1.pop_front().unwrap_or_default();
        }
        let Some(&(i, place)) = self.calls.get(&o.id) else {
            return;
        };
        let error = o.error.then(|| first_lines(&untagged(&o.text), ERROR_LINES));
        match (&mut self.items[i].kind, place) {
            (
                Kind::Question {
                    questions,
                    answers,
                    error: e,
                },
                None,
            ) => {
                let now = match agy::is_call(&o.id) {
                    true if !o.error => agy::answers(questions, &o.text),
                    _ => o.detail.get("answers").cloned(),
                };
                if (&*answers, &*e) == (&now, &error) {
                    return;
                }
                (*answers, *e) = (now, error);
            }
            (Kind::Tools { calls, until }, Some(k)) => {
                let call = &mut calls[k];
                let state = if o.error { State::Failed } else { State::Done };
                let ended = (state, if o.error { tail(&o) } else { None }, output_end(&o, 0), error);
                if (call.state, &call.tail, &call.out, &call.error) == (ended.0, &ended.1, &ended.2, &ended.3) {
                    return;
                }
                (call.state, call.tail, call.out, call.error) = ended;
                *until = o.at;
            }
            _ => return,
        }
        self.changed.insert(i);
    }

    /// Something typed while the agent works: a faint bubble until it is taken in.
    /// Notifications and news wait unseen.
    fn queue(&mut self, at: String, text: String) {
        if !matches!(
            typed_kind(&text, false),
            Some(Kind::You { .. } | Kind::Coordinator { .. } | Kind::Chief { .. })
        ) {
            return;
        }
        let id = format!("queued-{}", self.items.len());
        let (run, said) = (self.run, self.said.clone());
        if let Some(i) = self.push(id, at, Kind::Queued { text, gone: false }) {
            self.queued.push(i);
        }
        (self.run, self.said) = (run, said); // the agent's line goes on past it
    }

    /// The queued item with this text is gone: taken in, or taken back.
    fn unqueue(&mut self, text: &str) {
        let at = self.queued.iter().position(|&i| match &self.items[i].kind {
            Kind::Queued { text: t, .. } => t.trim() == text.trim(),
            _ => false,
        });
        if let Some(n) = at {
            let i = self.queued.remove(n);
            self.gone(i);
        }
    }

    /// All that's queued was taken back into the input box.
    fn unqueue_all(&mut self) {
        for i in std::mem::take(&mut self.queued) {
            self.gone(i);
        }
    }

    fn gone(&mut self, i: usize) {
        if let Kind::Queued { gone, .. } = &mut self.items[i].kind {
            *gone = true;
        }
        self.changed.insert(i);
    }

    /// A message taken in mid-turn whose removal from the queue came first: another with
    /// the same words still waits.
    fn taken_in(&mut self, r: Record) {
        match r {
            Record::Typed { uuid, at, text } => self.typed(uuid, at, text),
            Record::Notice { uuid, at, text } => self.notice(uuid, at, &text),
            _ => {}
        }
    }
}

/// The command of a `!` command's record: what it was queued as, without its `!`.
fn bash_input(text: &str) -> Option<&str> {
    let rest = text.trim().strip_prefix("<bash-input>")?;
    rest.strip_suffix("</bash-input>")
}

/// What typed text is in the chat: None for Claude Code's own.
fn typed_kind(text: &str, first: bool) -> Option<Kind> {
    if HIDDEN_TAGS.iter().any(|tag| text.trim_start().starts_with(tag)) {
        return None;
    }
    let plain = pastes::untagged(text);
    let t = plain.trim_start();
    if t.starts_with(INTERRUPTED) {
        return Some(Kind::Interrupted);
    }
    if t.starts_with(NEWS) {
        return Some(news(t));
    }
    if let Some(rest) = t.strip_prefix(COORDINATOR) {
        return Some(Kind::Coordinator { text: rest.into() });
    }
    if let Some(rest) = t.strip_prefix(CHIEF) {
        return Some(Kind::Chief { text: rest.into() });
    }
    if first && t.starts_with(OPENING) {
        return Some(Kind::Brief {
            text: text.into(),
            file: brief_file(text),
        });
    }
    Some(Kind::You { text: text.into() })
}

fn news(line: &str) -> Kind {
    let text = without_margin(line.trim().strip_prefix(NEWS).unwrap_or(line.trim()));
    Kind::News {
        task: task_named(text.lines().next().unwrap_or("")),
        text,
    }
}

/// A news line's text with the margin of the lines after it taken off, if they all have it.
fn without_margin(text: &str) -> String {
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("");
    match lines.map(behind_margin).collect::<Option<Vec<_>>>() {
        Some(rest) if !rest.is_empty() => format!("{first}\n{}", rest.join("\n")),
        _ => text.to_string(),
    }
}

/// The news in a notice: a monitor's `<event>…</event>`, or what a Stop hook hands a
/// coordinator after "Stop hook blocking error from command …: ". In either, a news
/// line starts where `bullpen · ` opens a line, and the lines after it, up to the
/// next, are its own. A guide change's diff comes behind a margin (marks.rs), so what
/// its lines quote opens nothing. One from before the margin is its line's until its
/// hunks end, even where its lines quote news: the Stop hook keeps a diff line's
/// leading ` `, `+` or `-`, so news there is any line that opens with `bullpen · `; a
/// monitor trims its lines and drops blank ones, so there the hunks' line counts say
/// where the diff ends, allowing for one dropped blank line.
fn news_in(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = vec![];
    // the block's form, while in one; its news line is the last one out
    let (mut form, mut mine, mut diff) = (None, false, Diff::No);
    for (i, raw) in lines.iter().enumerate() {
        let mut line = *raw;
        let margin = mine && behind_margin(line).is_some();
        if let Some((f, rest)) = block_start(line).filter(|_| !margin) {
            (form, mine, diff, line) = (Some(f), false, Diff::No, rest);
        }
        let Some(f) = form else { continue };
        let (line, closes) = match block_end(line, f, margin) {
            Some(p) => (&line[..p], true),
            None => (line, false),
        };
        let next = if closes {
            ""
        } else {
            lines.get(i + 1).copied().unwrap_or("")
        };
        if opens_news(line, f, &diff, next) {
            out.push(line.to_string());
            (mine, diff) = (true, Diff::No);
        } else if let Some(last) = out.last_mut().filter(|_| mine) {
            diff = diff.after(line);
            last.push('\n');
            last.push_str(line);
        }
        if closes {
            form = None;
        }
    }
    out.iter().map(|n| unescape(n.trim_end())).collect()
}

/// How a block brings its lines: a monitor's event trims each and drops blank ones;
/// the Stop hook passes them as they are.
#[derive(Clone, Copy)]
enum Form {
    Monitor,
    Hook,
}

/// Where a news line's guide diff is.
#[derive(Debug, PartialEq)]
enum Diff {
    /// none has started, or it has ended
    No,
    /// its `---` and `+++` lines, before a hunk
    Header,
    /// in a hunk, with this many lines of the old side (kept or removed) to come
    Hunk(u32),
}

impl Diff {
    fn after(self, line: &str) -> Diff {
        if line.starts_with("@@ ") {
            // a header that can't be read runs to the block's end
            return Diff::Hunk(old_lines(line).unwrap_or(u32::MAX));
        }
        match self {
            Diff::No if line.starts_with("--- ") || line.starts_with("+++ ") => Diff::Header,
            Diff::No => Diff::No,
            Diff::Header => Diff::Header,
            Diff::Hunk(n) if line.starts_with('+') || line.starts_with('\\') => Diff::Hunk(n),
            Diff::Hunk(0) => Diff::No.after(line),
            Diff::Hunk(n) => Diff::Hunk(n - 1),
        }
    }
}

/// Whether this line opens a news line, `next` being the block's line after it.
fn opens_news(line: &str, form: Form, diff: &Diff, next: &str) -> bool {
    if !line.starts_with(NEWS) {
        return false;
    }
    match (form, diff) {
        (Form::Hook, _) | (_, Diff::No | Diff::Header | Diff::Hunk(0)) => true,
        // one line to come may be a blank one the monitor dropped, unless the hunk
        // plainly goes on
        (Form::Monitor, Diff::Hunk(1)) => !(next.starts_with("@@ ") || next.starts_with('+')),
        (Form::Monitor, Diff::Hunk(_)) => false,
    }
}

/// The old side's line count in a hunk header: 7 in `@@ -102,7 +102,8 @@`, 1 in
/// `@@ -5 +5 @@`.
fn old_lines(header: &str) -> Option<u32> {
    let old = header.strip_prefix("@@ -")?.split(' ').next()?;
    match old.split_once(',') {
        Some((_, n)) => n.parse().ok(),
        None => old.parse::<u32>().ok().map(|_| 1),
    }
}

/// Where a block of news starts on this line, and the block's form: what follows
/// `<event>`, or the Stop hook's "…from command "Stop": ".
fn block_start(line: &str) -> Option<(Form, &str)> {
    if let Some(p) = line.find("<event>") {
        return Some((Form::Monitor, &line[p + "<event>".len()..]));
    }
    let p = line.find(STOP_HOOK)?;
    let after = &line[p + STOP_HOOK.len()..];
    after.find(": ").map(|q| (Form::Hook, &after[q + 2..]))
}

/// Where the block ends on this line, if it does. A line behind the margin may quote an
/// ending: the Stop hook's own stands on a line of its own, so it never ends there; a
/// monitor's comes right after its last line, which quotes one only escaped.
fn block_end(line: &str, form: Form, margin: bool) -> Option<usize> {
    let mut ends = BLOCK_ENDS.iter();
    match (form, margin) {
        (_, false) => ends.find_map(|end| line.find(end)),
        (Form::Hook, true) => None,
        (Form::Monitor, true) => ends.find_map(|end| line.strip_suffix(end)).map(str::len),
    }
}

const STOP_HOOK: &str = "Stop hook blocking error from command ";
const BLOCK_ENDS: [&str; 3] = ["</event>", "</system-reminder>", "</task-notification>"];

/// A notification's text with its XML escapes undone.
fn unescape(s: &str) -> String {
    let s = s
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    s.replace("&apos;", "'").replace("&amp;", "&")
}

/// The first task ID a news line names (`BP-12`): capitals, a hyphen, digits.
pub fn task_named(text: &str) -> Option<String> {
    let words = text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
    words
        .map(|w| w.trim_matches('-'))
        .find(|w| is_task_id(w))
        .map(String::from)
}

fn is_task_id(w: &str) -> bool {
    let Some((pre, num)) = w.split_once('-') else {
        return false;
    };
    !pre.is_empty()
        && pre.chars().all(|c| c.is_ascii_uppercase())
        && !num.is_empty()
        && num.chars().all(|c| c.is_ascii_digit())
}

/// The brief a first message names: the last part of its first `.md` path.
fn brief_file(text: &str) -> Option<String> {
    let words = text
        .split_whitespace()
        .map(|w| w.trim_end_matches(|c: char| ",.;:)`'\"".contains(c)));
    let path = words.into_iter().find(|w| w.ends_with(".md"))?;
    Some(path.rsplit('/').next().unwrap_or(path).to_string())
}

/// A call in a few words: Bash's description, else its command's first line; a file's
/// path from the folder it ran in; an agent's description; a search's pattern.
fn what(c: &Call) -> String {
    let i = &c.input;
    let w = match c.name.as_str() {
        "Bash" => match str_at(i, "description") {
            "" => str_at(i, "command").lines().next().unwrap_or("").to_string(),
            d => d.to_string(),
        },
        "run_command" => match str_at(i, "toolSummary") {
            "" => str_at(i, "CommandLine").lines().next().unwrap_or("").to_string(),
            d => d.to_string(),
        },
        "Read" | "Write" | "Edit" | "MultiEdit" => relative(str_at(i, "file_path"), &c.cwd),
        "read_file" | "write_file" | "edit_file" => relative(str_at(i, "Path"), &c.cwd),
        "NotebookEdit" => relative(str_at(i, "notebook_path"), &c.cwd),
        "Agent" | "Task" => str_at(i, "description").to_string(),
        "invoke_subagent" => str_at(i, "Role").to_string(),
        "manage_task" => str_at(i, "Action").to_string(),
        "schedule" => str_at(i, "Prompt").lines().next().unwrap_or("").to_string(),
        "send_message" => str_at(i, "Recipient").to_string(),
        "Grep" | "Glob" => str_at(i, "pattern").to_string(),
        "WebFetch" => str_at(i, "url").to_string(),
        "WebSearch" | "ToolSearch" | "search_web" => str_at(i, "query").to_string(),
        "Skill" => str_at(i, "skill").to_string(),
        _ => String::new(),
    };
    cut(w.trim(), WHAT_CHARS)
}

fn command(c: &Call) -> String {
    let key = match c.name.as_str() {
        "Bash" => "command",
        "run_command" => "CommandLine",
        _ => return String::new(),
    };
    cut(str_at(&c.input, key).lines().next().unwrap_or("").trim(), WHAT_CHARS)
}

fn relative(path: &str, cwd: &str) -> String {
    let base = format!("{}/", cwd.trim_end_matches('/'));
    match path.strip_prefix(&base) {
        Some(rest) if !cwd.is_empty() => rest.to_string(),
        _ => path.to_string(),
    }
}

fn cut(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_string(),
    }
}

/// An error without the tags Claude Code wraps some in.
fn untagged(text: &str) -> String {
    text.replace("<tool_use_error>", "").replace("</tool_use_error>", "")
}

fn first_lines(text: &str, n: usize) -> String {
    text.trim().lines().take(n).collect::<Vec<_>>().join("\n")
}

/// The end of a failed call's output: its stdout and stderr when the tool gave them,
/// else what its result says after the error's first lines. None when there's nothing more.
fn tail(o: &Outcome) -> Option<String> {
    output_end(o, ERROR_LINES)
}

fn output_end(o: &Outcome, skip: usize) -> Option<String> {
    let out = match (o.detail.get("stdout"), o.detail.get("stderr")) {
        (None, None) => o.text.trim().lines().skip(skip).collect::<Vec<_>>().join("\n"),
        _ => [str_at(&o.detail, "stdout").trim(), str_at(&o.detail, "stderr").trim()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let lines: Vec<&str> = out.lines().collect();
    let end = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    (!end.trim().is_empty()).then_some(end)
}

// ---------- in words, and as JSON for the page ----------

/// A tool line in words: "Ran 5 commands, read 2 files".
pub fn summary(calls: &[ToolCall]) -> String {
    let mut parts: Vec<(&str, &str, &str, usize)> = vec![];
    for c in calls {
        let (verb, one, many) = tally(&c.name);
        match parts.iter_mut().find(|p| p.0 == verb && p.1 == one) {
            Some(p) => p.3 += 1,
            None => parts.push((verb, one, many, 1)),
        }
    }
    let words: Vec<String> = parts
        .iter()
        .map(|(v, one, many, n)| format!("{v} {n} {}", if *n == 1 { one } else { many }))
        .collect();
    crate::text::upper_first(&words.join(", "))
}

fn tally(tool: &str) -> (&'static str, &'static str, &'static str) {
    match tool {
        "Bash" | "run_command" => ("ran", "command", "commands"),
        "Read" | "read_file" => ("read", "file", "files"),
        "Write" | "write_file" => ("wrote", "file", "files"),
        "Edit" | "MultiEdit" | "NotebookEdit" | "edit_file" => ("edited", "file", "files"),
        "Grep" | "Glob" => ("searched", "time", "times"),
        "Agent" | "Task" | "invoke_subagent" => ("ran", "agent", "agents"),
        "WebFetch" => ("fetched", "page", "pages"),
        "WebSearch" | "search_web" => ("searched the web", "time", "times"),
        _ => ("used", "tool", "tools"),
    }
}

/// What a call's line says while it runs: Bash's description as it is, else the
/// call's words after a verb: "Running python3 tests/run.py", "Reading cli/src/main.rs".
fn doing(c: &Call, what: &str) -> String {
    let described = [("Bash", "description"), ("run_command", "toolSummary")];
    if described
        .iter()
        .any(|(tool, key)| c.name == *tool && !str_at(&c.input, key).is_empty())
    {
        return what.to_string();
    }
    let verb = match c.name.as_str() {
        "Bash" | "run_command" | "Agent" | "Task" | "invoke_subagent" => "Running",
        "Read" | "read_file" => "Reading",
        "Write" | "write_file" => "Writing",
        "Edit" | "MultiEdit" | "NotebookEdit" | "edit_file" => "Editing",
        "Grep" | "Glob" | "WebSearch" | "search_web" => "Searching",
        "WebFetch" => "Fetching",
        _ => "Using",
    };
    match what {
        "" => format!("{verb} {}", c.name),
        w => format!("{verb} {w}"),
    }
}

pub fn doing_words(c: &Call) -> String {
    doing(c, &what(c))
}

/// What a tool line says while a call in it runs (the latest one, when calls run side
/// by side), or None once they're all done.
pub fn running(calls: &[ToolCall]) -> Option<&str> {
    calls
        .iter()
        .rev()
        .find(|c| c.state == State::Running)
        .map(|c| c.doing.as_str())
}

/// A length of time in words: "26 s", "4 min 38 s", "1 h 29 min".
pub fn span(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    match (h, m) {
        (0, 0) => format!("{s} s"),
        (0, m) if m < 10 && s > 0 => format!("{m} min {s} s"),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// From one stamp to another, in ms (0 if either doesn't parse).
fn ms_between(from: &str, to: &str) -> u64 {
    match (timeutil::parse(from), timeutil::parse(to)) {
        (Some(a), Some(b)) => (b - a).num_milliseconds().max(0) as u64,
        _ => 0,
    }
}

/// Typed text in parts: the words, and each paste in it folded to its line count.
pub fn parts(text: &str) -> Vec<Value> {
    let mut out = vec![];
    for part in pastes::split(text) {
        match part {
            Part::Words(words) => push_words(&mut out, words),
            Part::Pasted(body) => {
                let body = body.trim_matches('\n');
                out.push(json!({"pasted": body, "lines": body.lines().count()}));
            }
        }
    }
    out
}

fn push_words(out: &mut Vec<Value>, words: &str) {
    if !words.trim().is_empty() {
        out.push(json!({"text": words.trim()}));
    }
}

impl Item {
    /// The item as the page gets it: `id`, `at`, `kind`, and the kind's own fields.
    pub fn json(&self) -> Value {
        let mut v = match &self.kind {
            Kind::Brief { text, file } => json!({"kind": "brief", "text": text, "file": file}),
            Kind::You { text } => json!({"kind": "you", "text": text, "parts": parts(text)}),
            Kind::Coordinator { text } => json!({"kind": "coordinator", "text": text, "parts": parts(text)}),
            Kind::Chief { text } => json!({"kind": "chief", "text": text, "parts": parts(text)}),
            Kind::News { text, task } => json!({"kind": "news", "text": text, "task": task}),
            Kind::Said { text } => json!({"kind": "said", "text": text}),
            Kind::Tools { calls, until } => json!({
                "kind": "tools",
                "summary": summary(calls),
                "doing": running(calls),
                "ms": ms_between(&self.at, until),
                "calls": calls.iter().map(ToolCall::json).collect::<Vec<_>>(),
            }),
            Kind::Question {
                questions,
                answers,
                error,
            } => {
                json!({"kind": "question", "questions": questions, "answers": answers, "error": error})
            }
            Kind::Worked { ms } => json!({"kind": "worked", "ms": ms, "text": format!("Worked for {}", span(*ms))}),
            Kind::Compacted => json!({"kind": "compacted", "text": "Conversation compacted"}),
            Kind::Interrupted => json!({"kind": "interrupted", "text": "Interrupted"}),
            Kind::Error { text } => json!({"kind": "error", "text": text}),
            Kind::Queued { text, gone } => {
                json!({"kind": "queued", "text": text, "parts": parts(text), "gone": gone})
            }
        };
        v["id"] = json!(self.id);
        v["at"] = json!(self.at);
        v
    }
}

impl ToolCall {
    fn json(&self) -> Value {
        let state = match self.state {
            State::Running => "running",
            State::Done => "done",
            State::Failed => "failed",
        };
        json!({
            "id": self.id,
            "name": self.name,
            "what": self.what,
            "doing": self.doing,
            "state": state,
            "error": self.error,
            "tail": self.tail,
        })
    }
}

#[cfg(test)]
#[path = "tests/test_items.rs"]
mod tests;
