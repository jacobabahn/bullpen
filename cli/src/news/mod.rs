//! News for the coordinators: a news line, logged (`news`, `tell_coordinator`,
//! `ready_news`), and the outboxes the watcher types into their panes (`deliver`,
//! waiting behind a draft: the host's `has_draft`, `draft_in` on Rex, which reads Claude
//! Code's input box, as `suggestion_in` does). `bullpen news` (one-off and `--follow`) is
//! in read.rs, `news --recent` in recent.rs; record.rs reads the log back.

pub mod hook;
pub mod kind;
pub mod read;
pub mod recent;
pub mod record;
pub mod switch;
pub mod waiter;
pub mod wake;

use crate::coordinators::{alive, calling_coordinator, coordinators, sees_to};
use crate::host::Agent;
use crate::rex;
use crate::screen::queue::in_shell_mode;
use bullpen_core::json::{s, Obj};
use bullpen_core::marks::with_margin;
use bullpen_core::paths::{safe, state};
use bullpen_core::text::{splitlines, squash, strip};
use bullpen_core::timeutil::iso_now;
use bullpen_core::{Repo, Res};
use kind::Kind;
use std::io::Write;
use std::path::{Path, PathBuf};

pub use bullpen_core::marks::NEWS as NEWS_MARK;

/// An outbox holds one message a line; a message of several lines (news with a diff
/// after it) keeps its line breaks as this, and gets them back when it is typed.
/// Claude Code takes a newline that comes in a typed burst as part of the message (a
/// paste), and only the Enter after it sends it.
pub const LINE_BREAK: &str = "\x1f";

/// What a line of news may say besides its words (news()'s keyword arguments).
#[derive(Default)]
pub struct Opts<'a> {
    /// for all the coordinators, as news that isn't about one task is
    pub everyone: bool,
    /// a coordinator not to tell (the one that ran the command)
    pub skip: Option<&'a str>,
    /// what to type in place of the line (the person's own words, not bullpen's)
    pub typed: Option<&'a str>,
    /// the IDs of the coordinators it is for, whoever owns what
    pub to: Option<Vec<String>>,
    /// lines that go after it, as they are (a diff): logged after it, each starting
    /// with a tab, and shown after it (or typed with it as one message) behind a margin
    pub more: Vec<String>,
}

/// One line of news, `bullpen · <what happened>`, for the coordinator that owns the
/// task (with everyone: for all of them): logged, and typed into their prompts unless
/// they follow the log (config --news monitor).
pub fn news(repo: &Repo, task: &Obj, kind: Kind, text: &str, o: Opts) -> Res<()> {
    let line = format!("{NEWS_MARK}{}", squash(text)); // one line: a newline would send it early
    let (mut to, waits) = match o.to {
        Some(to) if !to.is_empty() => (to, false),
        _ => news_to(repo, task, o.everyone)?,
    };
    if let Some(skip) = o.skip.filter(|s| !s.is_empty()) {
        if to.iter().any(|c| c == skip) {
            to.retain(|c| c != skip);
            if to.is_empty() {
                return Ok(()); // only the coordinator that did it would hear it
            }
        }
    }
    std::fs::create_dir_all(&repo.dir)?;
    wake::before_logged(repo, if waits { &[] } else { &to })?;
    let whom = if to.is_empty() {
        String::new()
    } else {
        format!(" [{}]", to.join(","))
    };
    let mut record = format!("{}{whom} {} {}: {line}\n", iso_now(), s(task, "id"), kind.event());
    for l in &o.more {
        record += &format!("\t{l}\n");
    }
    // one write: a reader never sees half
    append(&repo.dir.join("news.log"), &record)?;
    wake::after_logged(repo, kind)?;
    if wake::typed(repo) {
        // With no coordinator alive the line waits once, in the shared outbox: one copy
        // per coordinator would reach the first to come back once for each.
        let said = o.typed.filter(|t| !t.is_empty()).map_or(line, squash);
        let after = o.more.iter().map(|l| with_margin(l));
        let message = std::iter::once(said).chain(after).collect::<Vec<_>>().join(LINE_BREAK);
        type_news(repo, &message, if waits { &[] } else { &to })?;
    }
    Ok(())
}

/// news() with nothing but its words.
pub fn say(repo: &Repo, task: &Obj, kind: Kind, text: &str) -> Res<()> {
    news(repo, task, kind, text, Opts::default())
}

/// (IDs, waits): the coordinators a line of news is for, those who see to the task
/// (every live one, with everyone); with none alive, all of them (waits is true: it has
/// to wait for one to come back). ([], true) when the repo has none.
pub fn news_to(repo: &Repo, task: &Obj, everyone: bool) -> Res<(Vec<String>, bool)> {
    let to: Vec<&Obj> = if everyone {
        let mut live = Vec::new();
        for c in coordinators(repo) {
            if alive(Some(c))? {
                live.push(c);
            }
        }
        live
    } else {
        sees_to(repo, task)?
    };
    let waits = to.is_empty();
    let from = if waits { coordinators(repo) } else { to };
    Ok((from.iter().map(|c| s(c, "id").to_string()).collect(), waits))
}

/// The news that the task is ready: `BP-3 is ready: <title> (<facts>)<then>`, the title
/// second, where a long line is cut last. A task that was ready before is "ready
/// again", "after a rebase" if its base moved since; a line word for word the one
/// before it about the task isn't sent again.
pub fn ready_news(repo: &Repo, t: &mut Obj, facts: &[String], then: &str, again: bool) -> Res<()> {
    let wt = s(t, "worktree");
    let base = if !wt.is_empty() && Path::new(wt).is_dir() {
        bullpen_core::proc::merge_base(wt, &crate::modes::task_base_ref(repo, t)?)?
    } else {
        None
    };
    let told = bullpen_core::json::get(t, "ready_told").cloned();
    let mut said = "";
    if told.is_some() || again {
        let moved = told.as_ref().is_some_and(|v| bullpen_core::json::truthy(Some(v)))
            && base
                .as_ref()
                .is_some_and(|b| told.as_ref().and_then(|v| v.as_str()) != Some(b.as_str()));
        said = if moved { " again after a rebase" } else { " again" };
    }
    t.insert("ready_told".into(), serde_json::json!(base.unwrap_or_default()));
    bullpen_core::json::write_obj(&repo.task_path(s(t, "id")), t)?; // not a save: the status didn't change here
    let facts: Vec<&str> = facts.iter().map(String::as_str).filter(|f| !f.is_empty()).collect();
    let mut text = format!("{} is ready{said}: {}", s(t, "id"), s(t, "title"));
    if !facts.is_empty() {
        text += &format!(" ({})", facts.join(", "));
    }
    text += then;
    if let Some((level, why)) = bullpen_core::risk::shown(t) {
        text += &format!("; {}", bullpen_core::risk::label(level, why));
    }
    if last_news(repo, s(t, "id")).as_deref() == Some(format!("{NEWS_MARK}{}", squash(&text)).as_str()) {
        return Ok(());
    }
    say(repo, t, Kind::Ready, &text)
}

/// The last line of news about task tid, what it said as it was logged, or None.
pub fn last_news(repo: &Repo, tid: &str) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(repo.dir.join("news.log")).ok()?;
    let size = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(size.saturating_sub(65536))).ok()?;
    let mut data = Vec::new();
    f.read_to_end(&mut data).ok()?;
    let text = String::from_utf8_lossy(&data);
    splitlines(&text)
        .into_iter()
        .rev()
        .filter_map(record::Record::parse)
        .find(|r| r.task == tid)
        .map(|r| r.said)
}

/// News of something the person may have done elsewhere (the board, a shell). The
/// coordinator whose pane ran it isn't told: it would only repeat what it just ran.
pub fn tell_coordinator(repo: &Repo, task: &Obj, kind: Kind, text: &str) -> Res<()> {
    let me = calling_coordinator(repo).map(|c| s(c, "id").to_string());
    let skip = me.as_deref().filter(|m| !m.is_empty());
    news(
        repo,
        task,
        kind,
        text,
        Opts {
            skip,
            ..Opts::default()
        },
    )
}

/// News that the task was accepted, not by auto-accept: it wakes the coordinators who see
/// to it, but for the one whose pane ran the accept, which isn't told (tell_coordinator).
/// When that one alone would hear it, with news by wake, its line rides along with the
/// next that wakes. One record either way: `news --recent` shows an accept once.
pub fn accepted_news(repo: &Repo, task: &Obj, text: &str) -> Res<()> {
    let me = calling_coordinator(repo).map(|c| s(c, "id"));
    let (to, _) = news_to(repo, task, false)?;
    if wake::by_waiter(repo) && me.is_some() && to.iter().all(|c| Some(c.as_str()) == me) {
        return say(repo, task, Kind::Accepted, text);
    }
    tell_coordinator(repo, task, Kind::AcceptedElsewhere, text)
}

/// The command a coordinator follows its news with (its guide and `up` name it).
pub fn follow_cmd() -> String {
    let me = vec![
        bullpen_core::paths::self_bin().display().to_string(),
        "news".into(),
        "--follow".into(),
    ];
    bullpen_core::text::shell_join(&rex::with_state(&me))
}

/// The command a coordinator waits for its news with (`config --news wait`).
pub fn wait_cmd() -> String {
    let me = vec![
        bullpen_core::paths::self_bin().display().to_string(),
        "news".into(),
        "--wait".into(),
    ];
    bullpen_core::text::shell_join(&rex::with_state(&me))
}

/// One line saying how news reaches the coordinator.
pub fn news_mode_line(repo: &Repo) -> String {
    if repo.cfg_str("news") == "monitor" {
        return format!(
            "news: by monitor. Nothing is typed: the coordinator must run the Monitor tool on `{}` (its guide says how).",
            follow_cmd()
        );
    }
    if wake::by_wait(repo) {
        return format!(
            "news: by wait. Nothing is typed: the coordinator runs `{}` in the background and restarts it after each \
             batch (its guide says how).",
            wait_cmd()
        );
    }
    if wake::by_waiter(repo) {
        if hook::antigravity(repo) {
            return format!(
                "news: by wake. Nothing is typed: a hook in {} keeps `{}` armed in the background so news wakes the \
                 coordinator.",
                hook::AGY_FILE,
                wait_cmd()
            );
        }
        return format!(
            "news: by wake. Nothing is typed and the coordinator starts nothing: a hook in {} parks a waiter \
             each time its turn ends, which wakes it with the news.",
            hook::FILE
        );
    }
    if hook::claude(repo) {
        "news: typed into the coordinator's pane (`bullpen config --news wake`: a hook in Claude Code wakes the \
         coordinator instead, with nothing typed)."
            .into()
    } else if hook::antigravity(repo) {
        "news: typed into the coordinator's pane (`bullpen config --news wake`: a Stop hook in Antigravity keeps a \
         background waiter armed instead, with nothing typed)."
            .into()
    } else {
        "news: typed into the coordinator's pane (`bullpen config --news wait`: the coordinator waits on `bullpen \
         news --wait` in the background instead, with nothing typed)."
            .into()
    }
}

/// Append text to a file, made when missing.
fn append(path: &Path, text: &str) -> Res<()> {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(text.as_bytes())?;
    Ok(())
}

/// Path.touch(): make the file, or update its time when it is there.
pub fn touch(path: &Path) -> Res<()> {
    let f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    f.set_modified(std::time::SystemTime::now())?;
    Ok(())
}

/// Typed news waiting for coordinator cid. Without one: news that came while no
/// coordinator was alive (or there was none), for every one alive when it's typed.
pub fn outbox_path(repo: &Repo, cid: Option<&str>) -> PathBuf {
    match cid {
        Some(cid) if !cid.is_empty() => repo.dir.join(format!("outbox-{}.txt", safe(cid))),
        _ => repo.dir.join("outbox.txt"),
    }
}

/// The outboxes in a repo's state folder, in order (glob outbox*.txt, sorted).
pub fn outboxes(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("outbox") && n.ends_with(".txt") && n.len() >= "outbox.txt".len())
        })
        .collect();
    out.sort();
    out
}

/// Type a line into these coordinators' prompts, now or once their input is empty.
pub fn type_news(repo: &Repo, line: &str, to: &[String]) -> Res<()> {
    std::fs::create_dir_all(&repo.dir)?;
    if to.is_empty() {
        append(&outbox_path(repo, None), &format!("{line}\n"))?;
    }
    for cid in to {
        append(&outbox_path(repo, Some(cid)), &format!("{line}\n"))?;
    }
    if !deliver(repo)? {
        touch(&state().join("outbox"))?; // the watcher retries while this exists
    }
    Ok(())
}

fn take_lines(path: &Path) -> Res<Vec<String>> {
    let lines = match std::fs::read(path) {
        Ok(bytes) => {
            let text = String::from_utf8(bytes).map_err(|e| bullpen_core::Fail(e.to_string()))?;
            splitlines(&text).into_iter().map(String::from).collect()
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e.into()),
    };
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    Ok(lines)
}

fn add_lines(path: &Path, lines: &[String]) -> Res<()> {
    if !lines.is_empty() {
        append(path, &lines.iter().map(|l| format!("{l}\n")).collect::<String>())?;
    }
    Ok(())
}

/// Type each coordinator's waiting news into its pane, oldest first. News for a
/// coordinator whose pane is gone goes to the live ones instead. False if some has to
/// wait: no live coordinator, or the person is typing there.
pub fn deliver(repo: &Repo) -> Res<bool> {
    let files = outboxes(&repo.dir);
    if files.is_empty() {
        return Ok(true);
    }
    let mut live = Vec::new();
    for c in coordinators(repo) {
        if alive(Some(c))? {
            live.push(c);
        }
    }
    if live.is_empty() {
        return Ok(false);
    }
    for path in &files {
        let stem = path
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cid: Option<String> = (stem != "outbox").then(|| stem.chars().skip("outbox-".len()).collect());
        if cid.as_deref().is_some_and(|cid| live.iter().any(|c| s(c, "id") == cid)) {
            continue;
        }
        // shared, or for a coordinator that's gone: the live ones have it
        let lines = take_lines(path)?;
        for c in &live {
            add_lines(&outbox_path(repo, Some(s(c, "id"))), &lines)?;
        }
    }
    let mut done = true;
    for c in &live {
        let path = outbox_path(repo, Some(s(c, "id")));
        if !path.exists() {
            continue;
        }
        if Agent::of(c).has_draft()? {
            done = false;
            continue;
        }
        let lines = take_lines(&path)?;
        for (i, line) in lines.iter().enumerate() {
            if let Err(e) = Agent::of(c).send(&line.replace(LINE_BREAK, "\n")) {
                add_lines(&path, &lines[i..])?;
                return Err(e);
            }
        }
    }
    Ok(done)
}

/// Is something half-typed in the input of the Claude Code on this captured screen (in
/// colour)? Typing news there would send it along (the Rex host's `has_draft`). Faint text
/// there is Claude Code's suggestion or placeholder, not the person's: a suggestion can
/// show for as long as the pane is idle, so it mustn't hold news. An input in shell mode is
/// one, even when it's empty. With no such input, an Antigravity one (`agy_draft_in`).
pub fn draft_in(screen: &str) -> bool {
    in_shell_mode(screen)
        || match input_in(screen) {
        Some(i) => !i.typed.is_empty(),
        None => agy_draft_in(screen),
    }
}

/// Is something half-typed in Antigravity's input: `>` inside the bottom pair of horizontal
/// rules, with at most two footer lines below?
fn agy_draft_in(screen: &str) -> bool {
    let mut style = Style::default();
    let joined = |l: &[(String, Style)]| l.iter().map(|(t, _)| t.as_str()).collect::<String>();
    let non_faint = |l: &[(String, Style)]| {
        l.iter()
            .filter(|(_, s)| !s.faint)
            .map(|(t, _)| t.as_str())
            .collect::<String>()
    };
    let lines: Vec<Vec<(String, Style)>> = splitlines(screen)
        .into_iter()
        .map(|l| styled_line(l, &mut style))
        .filter(|l| !strip(&joined(l)).is_empty())
        .collect();
    let tail = &lines[lines.len().saturating_sub(10)..];
    let is_rule = |l: &[(String, Style)]| crate::screen::prompt::is_rule(&joined(l));
    let Some(bot) = (tail.len().saturating_sub(3)..tail.len()).rev().find(|&i| is_rule(&tail[i])) else {
        return false;
    };
    let Some(top) = (0..bot).rev().find(|&i| is_rule(&tail[i])) else {
        return false;
    };
    let Some((first, rest)) = tail[top + 1..bot].split_first() else {
        return false;
    };
    if !strip(&joined(first)).starts_with('>') {
        return false;
    }
    let typed = non_faint(first);
    let after = typed.split_once('>').map_or(typed.as_str(), |(_, r)| r);
    !strip(after).is_empty() || rest.iter().any(|l| !strip(&non_faint(l)).is_empty())
}

/// What Claude Code puts in an empty input that is no suggestion, by how it starts: a new
/// session's example, queued messages, a message taken back, a teammate's view, what to do
/// after an error, and the first screen's (2.1.333).
const PLACEHOLDERS: &[&str] = &[
    "Try \"",
    "Press up to ",
    "Press Enter to edit ",
    "Taking your message back",
    "Message @",
    "Resend your message to try again",
    "Once fixed, resend your message",
    "Run /rewind to go back",
    "Describe something to build, change, or fix",
];

/// The message Claude Code suggests in the empty input on this captured screen (in colour):
/// the faint text there, when its ❯ isn't faint too (it is while the agent works) and the
/// box is that one line. One cut short (a pane too narrow for it, its end a …) isn't one.
pub fn suggestion_in(screen: &str) -> Option<String> {
    let i = input_in(screen)?;
    let own = PLACEHOLDERS.iter().any(|p| i.faint.starts_with(p));
    (i.typed.is_empty() && i.ready && i.one_line && !i.faint.is_empty() && !i.faint.ends_with('…') && !own)
        .then_some(i.faint)
}

/// Claude Code's input box on a captured screen.
struct Input {
    /// what's typed on its first line
    typed: String,
    /// the faint text there
    faint: String,
    /// its ❯ isn't faint
    ready: bool,
    /// it's a line between its two rules (the one above may have the session's name in it)
    one_line: bool,
}

/// The input box: the last line starting ❯ of the last ten that aren't blank.
fn input_in(screen: &str) -> Option<Input> {
    let mut style = Style::default();
    let lines: Vec<Vec<(String, Style)>> = splitlines(screen)
        .into_iter()
        .map(|l| styled_line(l, &mut style))
        .collect();
    let text = |l: &[(String, Style)]| l.iter().map(|(t, _)| t.as_str()).collect::<String>();
    let lines: Vec<&Vec<(String, Style)>> = lines.iter().filter(|l| !strip(&text(l)).is_empty()).collect();
    let from = lines.len().saturating_sub(10);
    let at = (from..lines.len())
        .rev()
        .find(|&i| strip(&text(lines[i])).starts_with('❯'))?;
    let rule = |l: &[(String, Style)]| strip(&text(l)).chars().all(|c| c == '─');
    let above = at.checked_sub(1).is_some_and(|i| strip(&text(lines[i])).ends_with('─'));
    let mut input = Input {
        typed: String::new(),
        faint: String::new(),
        ready: false,
        one_line: above && lines.get(at + 1).is_some_and(|l| rule(l)),
    };
    let (mut after, mut pieces) = (false, Vec::new());
    for (t, style) in lines[at] {
        match t.split_once('❯').filter(|_| !after) {
            Some((_, rest)) => {
                (after, input.ready) = (true, !style.faint);
                pieces.push((rest, *style));
            }
            None if after => pieces.push((t.as_str(), *style)),
            None => {}
        }
    }
    // a cursor drawn on the faint text's first character isn't faint itself
    let blank = |t: &str| strip(t).is_empty();
    let first = pieces.iter().position(|(t, _)| !blank(t));
    let cursor = first.filter(|&i| {
        let (t, style) = pieces[i];
        let mut rest = pieces[i + 1..].iter().filter(|(t, _)| !blank(t)).peekable();
        style.reversed && t.chars().count() == 1 && rest.peek().is_some() && rest.all(|(_, s)| s.faint)
    });
    for (i, (t, style)) in pieces.iter().enumerate() {
        let faint = style.faint || cursor == Some(i);
        if faint { &mut input.faint } else { &mut input.typed }.push_str(t);
    }
    input.typed = strip(&input.typed).to_string();
    input.faint = strip(&input.faint).to_string();
    Some(input)
}

/// How text is drawn, as far as the input box and the queue above it (screen/queue.rs) go.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Style {
    pub faint: bool,
    pub reversed: bool,
    /// its text's colour, when it has one
    pub colour: Option<Colour>,
    /// it has a background colour of its own
    pub background: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Colour {
    /// one of the terminal's, by its number
    Of(u8),
    Rgb(u8, u8, u8),
}

/// The colour an SGR's 38 names, by the numbers after it.
fn colour(ps: &[&str]) -> Option<Colour> {
    let n = |i: usize| ps.get(i)?.parse::<u8>().ok();
    match n(0)? {
        5 => Some(Colour::Of(n(1)?)),
        2 => Some(Colour::Rgb(n(1)?, n(2)?, n(3)?)),
        _ => None,
    }
}

/// What VT_ESC matched at the start of a string: its length, and what it was.
enum Esc {
    /// `\x1b[<params>m`
    Sgr(String),
    /// `\x1b[<n>C`
    Forward(String),
    Other,
}

/// news.VT_ESC at the start of text: `\x1b\[([0-9;:]*)m|\x1b\[(\d*)C|\x1b\[[0-9;:?<=>]*[ -/]*[@-~]|\x1b[@-_]`,
/// and what's between ESC ] and its end (a link's address).
fn vt_esc(text: &str) -> Option<(usize, Esc)> {
    let b = text.as_bytes();
    if b.first() != Some(&0x1b) {
        return None;
    }
    if b.get(1) == Some(&b'[') {
        let body = &text[2..];
        let n = body
            .bytes()
            .take_while(|c| c.is_ascii_digit() || *c == b';' || *c == b':')
            .count();
        if body.as_bytes().get(n) == Some(&b'm') {
            return Some((2 + n + 1, Esc::Sgr(body[..n].into())));
        }
        let d = body.bytes().take_while(u8::is_ascii_digit).count();
        if body.as_bytes().get(d) == Some(&b'C') {
            return Some((2 + d + 1, Esc::Forward(body[..d].into())));
        }
        let p = body.bytes().take_while(|c| (0x30..=0x3f).contains(c)).count();
        let i = p + body[p..].bytes().take_while(|c| (0x20..=0x2f).contains(c)).count();
        if body.as_bytes().get(i).is_some_and(|c| (0x40..=0x7e).contains(c)) {
            return Some((2 + i + 1, Esc::Other));
        }
    }
    if b.get(1) == Some(&b']') {
        let end = [("\x07", 1), ("\x1b\\", 2)];
        let ends = end.iter().filter_map(|(e, n)| text.find(e).map(|i| i + n));
        if let Some(n) = ends.min() {
            return Some((n, Esc::Other));
        }
    }
    b.get(1)
        .is_some_and(|c| (0x40..=0x5f).contains(c))
        .then_some((2, Esc::Other))
}

/// One line of a `rex capture --format=vt` screen in pieces, each with its style. A style
/// carries on from line to line until reset, so the state is shared: pass the lines of one
/// capture in order.
pub fn styled_line(raw: &str, style: &mut Style) -> Vec<(String, Style)> {
    let mut out: Vec<(String, Style)> = Vec::new();
    let (mut pos, mut i) = (0, 0);
    while i < raw.len() {
        let Some((n, esc)) = vt_esc(&raw[i..]) else {
            i += raw[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        out.push((raw[pos..i].into(), *style));
        pos = i + n;
        i = pos;
        match esc {
            Esc::Sgr(params) => *style = sgr_style(&params, *style),
            Esc::Forward(digits) => {
                let n = if digits.is_empty() {
                    1
                } else {
                    digits.parse().unwrap_or(0)
                };
                out.push((" ".repeat(n), *style)); // cursor forward: a gap
            }
            Esc::Other => {}
        }
    }
    out.push((raw[pos..].replace('\r', ""), *style));
    out.retain(|(t, _)| !t.is_empty());
    out
}

/// The style of text after this SGR (`\x1b[<params>m`).
pub fn sgr_style(params: &str, mut style: Style) -> Style {
    let ps: Vec<&str> = if params.is_empty() {
        vec!["0"]
    } else {
        params.split(';').collect()
    };
    let mut i = 0;
    while i < ps.len() {
        let p = ps[i].split(':').next().unwrap_or("");
        match p {
            "" | "0" => style = Style::default(),
            "2" => style.faint = true,
            "22" => style.faint = false,
            "7" => style.reversed = true,
            "27" => style.reversed = false,
            "38" => style.colour = colour(&ps[i + 1..]).filter(|_| !ps[i].contains(':')),
            "39" => style.colour = None,
            "30" | "31" | "32" | "33" | "34" | "35" | "36" | "37" | "90" | "91" | "92" | "93" | "94" | "95" | "96"
            | "97" => {
                let n: u8 = p.parse().unwrap_or(0);
                style.colour = Some(Colour::Of(if n < 90 { n - 30 } else { n - 82 }));
            }
            "49" => style.background = false,
            "40" | "41" | "42" | "43" | "44" | "45" | "46" | "47" | "48" => style.background = true,
            "100" | "101" | "102" | "103" | "104" | "105" | "106" | "107" => style.background = true,
            _ => {}
        }
        match p {
            "38" | "48" | "58" if !ps[i].contains(':') && i + 1 < ps.len() => {
                i += match ps[i + 1] {
                    "5" => 2,
                    "2" => 4,
                    _ => 1,
                }; // a colour's own numbers
            }
            _ => {}
        }
        i += 1;
    }
    style
}

#[cfg(test)]
#[path = "tests/test_news.rs"]
mod tests;
