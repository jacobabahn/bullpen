//! `up`: a repo's coordinator, its board and the watcher.

use crate::args::{flag, value, Arg, Args};
use crate::asked::Asked;
use crate::board::ensure_board;
use crate::build::rebuild_if_stale;
use crate::coordinators::{add_coordinator, coordinator_at, coordinator_mut, coordinators, prune, session_for};
use crate::go::relink::relink;
use crate::guide::{give_guide, guide_text, tell_guide_changes};
use crate::news::news_mode_line;
use crate::news::wake::{after_up, end_pause_at_up};
use crate::panes::gather;
use crate::push_remote::catch_up_push;
use crate::rex::{coordinator_label, rex_run};
use crate::watcher::ensure_watcher;
use bullpen_core::chat::agy::GUIDE_FOLLOWS;
use bullpen_core::json::{s, strs};
use bullpen_core::paths::self_bin;
use bullpen_core::proc::resolve;
use bullpen_core::repo::repo_root;
use bullpen_core::task::{for_folder, AgentKind};
use bullpen_core::text::upper_first;
use bullpen_core::timeutil::iso_now_micro;
use bullpen_core::{fail, Repo, Res};
use serde_json::Value;

const UP: &[Arg] = &[
    flag("--here", "make the agent in this pane the coordinator"),
    value("--session", "SESSION", "Rex session (default: this pane's)"),
    flag("--no-board", "don't open the task board"),
    flag(
        "--verbose",
        "name each pane's block ID, and how news reaches the coordinator",
    ),
];

/// What happened, to what, its block IDs: one line, or a line each with --verbose.
type Said = Vec<(String, String, String)>;

/// `up`: start (or register) this repo's coordinator, its board and the watcher.
pub fn cmd_up(argv: &[String]) -> Res<i32> {
    let a = Args::parse("up", argv, UP);
    let mut repo = Repo::new(repo_root()?)?;
    if a.flag("--here") {
        // an agent's pane made a coordinator's would be an agent's no more (persons.rs)
        crate::persons::check(&repo, "making this pane a coordinator", crate::persons::SAY)?;
    }
    let asked = Asked::default(); // nothing up does changes origin, the base or the base's ref
    let session = session_for(&repo, a.opt("--session"))?;
    if session.is_empty() {
        return fail("not inside Rex: pass --session");
    }
    relink(&mut repo, &session)?;
    prune(&mut repo)?;
    let restart = repo.cfg.shift_remove(crate::agy_resume::RESTART);
    // pruned: only live ones are left
    let live: Vec<(String, String)> = coordinators(&repo)
        .iter()
        .map(|c| (s(c, "id").to_string(), s(c, "block").to_string()))
        .collect();
    let monitor = repo.cfg_str("news") == "monitor";
    let waits = crate::news::hook::waits(&repo);
    let follow = follow(&repo);
    let me = self_bin().display().to_string();
    let mut said: Said = Vec::new();
    let mine: Vec<String> = if a.flag("--here") {
        vec![here(&mut repo, &asked, &session, &live, follow, &me)?]
    } else if !live.is_empty() {
        let name = if live.len() > 1 {
            format!("coordinators {}", ids(&live, " and ", false))
        } else {
            "coordinator".into()
        };
        said.push(("already running".into(), name, ids(&live, ", ", true)));
        live.iter().map(|(id, _)| id.clone()).collect()
    } else {
        let label = coordinator_label(&repo);
        let cmd = strs(&repo.cfg, "coordinator_cmd");
        if waits && monitor {
            return fail(crate::news::hook::no_monitor(&repo));
        }
        let prompt = first_message(&repo.root.display().to_string(), &me, follow);
        let again = restart
            .as_ref()
            .filter(|r| AgentKind::of_cmd(&cmd) == Some(crate::agy_resume::restart_agent(r)));
        let (argv, chat) = match again {
            Some(r) => {
                let mut argv = resolve(&for_folder(&cmd, &repo.root_str()));
                argv.extend(crate::agy_resume::again(r, follow, &guide_text(Some(&repo), &asked)?));
                (argv, r["chat"].as_str().map(String::from))
            }
            None => launch(&repo, &asked, &cmd, &prompt, &label)?,
        };
        let held = crate::opencode_prompt::held(&argv);
        let block = rex_run(&session, &repo.root, &label, &argv, true)?;
        crate::opencode_prompt::send(held, &session, &block)?;
        let cid = add_coordinator(&mut repo, &block, &session)?;
        keep_chat(&mut repo, &cid, chat);
        note_coordinator(&mut repo, &cid, &cmd);
        given_guide(&mut repo, &asked, &cid)?;
        said.push(("started".into(), "coordinator".into(), block));
        vec![cid]
    };
    crate::copies::record_unrecorded(&mut repo);
    repo.save()?;
    crate::copies::clear_note(&repo);
    let mut unpaused = Vec::new();
    for cid in &mine {
        crate::acp::mirror::soon(&repo, cid);
        unpaused.extend(end_pause_at_up(&repo, cid)?);
    }
    after_up(&repo)?;
    let hook = news_hook(&repo);
    tell_guide_changes(&mut repo, &asked); // the others (all of them, without --here), after a pull
    if !a.flag("--no-board") {
        for cid in &mine {
            ensure_board(&mut repo, &session, cid, Some(&mut said))?;
        }
    }
    gather(&repo, &session)?;
    // from the copy this repo's coordinator uses (recorded above); one that is gone is doctor's to say
    let copy = crate::copies::coordinator_copy(&repo).unwrap_or_else(bullpen_core::paths::home);
    if crate::copies::there(&copy) {
        ensure_watcher(&session, &copy, Some(&mut said))?;
    }
    if a.flag("--verbose") {
        for (what, name, ids) in &said {
            println!("{} {what}: {ids}", name.split_whitespace().next().unwrap_or(""));
        }
    } else if !said.is_empty() {
        println!("{}", up_line(&said, !a.flag("--here") && live.is_empty()));
    }
    for line in unpaused.iter().chain(&hook) {
        println!("{line}");
    }
    if let Some(pushed) = catch_up_push(&repo, &asked)? {
        println!("{pushed}");
    }
    if let Some(rebuilt) = rebuild_if_stale(&repo) {
        println!("{rebuilt}");
    }
    if let Some(hint) = crate::doctor::up_hint(&repo.root, &asked) {
        println!("{hint}");
    }
    if a.flag("--verbose") || monitor {
        println!("{}", news_mode_line(&repo));
    }
    crate::backlog::pickup::soon(&repo); // a Rex session now: there may be room
    crate::issues::timer::ensure(&repo)?; // the watcher's file for the issues timer, if it is missing
    Ok(0)
}

/// With news by `wake`: the hook that parks the waiter is in the repo's settings, for
/// the copy of bullpen its coordinator uses (written, or brought up to date). The line
/// saying so, or why it couldn't be; None when it was fine, or isn't wanted.
fn news_hook(repo: &Repo) -> Option<String> {
    if !crate::news::wake::by_waiter(repo) {
        return None;
    }
    match crate::news::hook::install(repo) {
        Ok(false) => None,
        Ok(true) => Some(format!(
            "News hook written to {}: it wakes the coordinator with its news.",
            crate::news::hook::file(repo)
        )),
        Err(e) => Some(format!("The news hook isn't in place: {e}. See `bullpen doctor`.")),
    }
}

pub fn follow(repo: &Repo) -> &'static str {
    match repo.cfg_str("news") {
        "monitor" => "News comes by monitor: start it first",
        "wake" if crate::news::hook::waits(repo) => "News comes by wake: start your wait for it first",
        _ => "",
    }
}

/// What a new coordinator is told first: who it is, where bullpen is, and to read the
/// standing rules (so its briefs don't repeat them) and the tasks before it says it's ready.
pub fn first_message(root: &str, me: &str, follow: &str) -> String {
    let follow = match follow {
        "" => String::new(),
        follow => format!("{follow}, as your guide says. "),
    };
    format!(
        "You are the bullpen coordinator for {root}. The bullpen CLI is {me}. {follow}Run `{me} rules` and \
         `{me} ls`, then say in one short line that you are ready."
    )
}

pub fn launch(
    repo: &Repo,
    asked: &Asked,
    cmd: &[String],
    prompt: &str,
    label: &str,
) -> Res<(Vec<String>, Option<String>)> {
    let mut argv = resolve(&for_folder(cmd, &repo.root_str()));
    let chat = crate::chat_ids::start(cmd).map(|(chat, flags)| {
        argv.extend(flags);
        chat
    });
    let guide = guide_text(Some(repo), asked)?;
    if let Some(flag) = match AgentKind::of_cmd(cmd) {
        Some(AgentKind::Agy) => Some("--prompt-interactive"),
        Some(AgentKind::OpenCode) => Some("--prompt"),
        _ => None,
    } {
        // it has no file for a system prompt
        argv.extend([flag.into(), format!("{prompt}{GUIDE_FOLLOWS}\n\n{guide}")]);
    } else {
        argv.extend([
            "-n".into(),
            label.into(),
            "--append-system-prompt".into(),
            guide,
            prompt.into(),
        ]);
    }
    Ok((argv, chat))
}

/// `up --here`: the agent in this pane is a coordinator (it may be one already). Says
/// so, and how to read the guide; its ID.
fn here(
    repo: &mut Repo,
    asked: &Asked,
    session: &str,
    live: &[(String, String)],
    follow: &str,
    me: &str,
) -> Res<String> {
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    if block.is_empty() {
        return fail("--here needs REX_BLOCK (run it from the agent's own Rex pane)");
    }
    let known = coordinator_at(repo, &block, false).map(|c| s(c, "id").to_string());
    let cid = match known {
        Some(cid) => {
            if let Some(c) = coordinator_mut(repo, &cid) {
                c.insert("session".into(), Value::String(session.into()));
                crate::copies::record(c); // its agent ran this copy's bullpen
            }
            keep_chat(repo, &cid, crate::chat_ids::own());
            print!("coordinator {cid}: this pane ({block}), already. ");
            cid
        }
        None => {
            let cid = add_coordinator(repo, &block, session)?;
            keep_chat(repo, &cid, crate::chat_ids::own());
            let others = if live.is_empty() {
                String::new()
            } else {
                format!(
                    " The other coordinators stay: {}. Tasks you add are yours.",
                    ids(live, ", ", true)
                )
            };
            print!("coordinator {cid}: this pane ({block}).{others} ");
            cid
        }
    };
    let agent = if crate::chat_ids::in_agy() {
        vec!["agy".to_string()]
    } else {
        vec![]
    };
    note_coordinator(repo, &cid, &agent);
    given_guide(repo, asked, &cid)?; // it's told to read it now
    let follow = match follow {
        "" => String::new(),
        follow => format!(" {follow}, as the guide says."),
    };
    println!("Run `{me} guide` to read the coordinator's guide.{follow}");
    Ok(cid)
}

/// Coordinator cid has the guide as it is now.
pub fn given_guide(repo: &mut Repo, asked: &Asked, cid: &str) -> Res<()> {
    let text = guide_text(Some(repo), asked)?;
    if let Some(c) = coordinator_mut(repo, cid) {
        give_guide(c, &text)?;
    }
    Ok(())
}

/// The coordinators' IDs, joined; with their blocks: "c1 (blk1)".
fn ids(live: &[(String, String)], sep: &str, blocks: bool) -> String {
    let each = live.iter().map(
        |(id, block)| {
            if blocks {
                format!("{id} ({block})")
            } else {
                id.clone()
            }
        },
    );
    each.collect::<Vec<_>>().join(sep)
}

/// `up`'s one line for people: "Coordinator, board and watcher started. Tell the
/// coordinator what you want." on a first run, else what started or was running
/// already.
pub fn up_line(said: &[(String, String, String)], fresh: bool) -> String {
    let mut by: Vec<(&str, Vec<&str>)> = Vec::new();
    for (what, name, _) in said {
        match by.iter_mut().find(|(w, _)| w == what) {
            Some((_, names)) => names.push(name),
            None => by.push((what, vec![name])),
        }
    }
    let parts = by.iter().map(|(what, names)| {
        let who = match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => names.join(""),
        };
        format!("{} {what}.", upper_first(&who))
    });
    let mut line = parts.collect::<Vec<_>>().join(" ");
    let started = by.iter().find(|(w, _)| *w == "started");
    if fresh && started.is_some_and(|(_, names)| names.contains(&"coordinator")) {
        line += " Tell the coordinator what you want.";
    }
    line
}

/// Keep the coordinator's conversation (chat_ids.rs) on its entry, when it is known, and
/// when: its Stop hook's is the newer one after that (bullpen_core::chat::coordinator).
fn keep_chat(repo: &mut Repo, cid: &str, chat: Option<String>) {
    if let (Some(c), Some(chat)) = (coordinator_mut(repo, cid), chat) {
        c.insert("chat".into(), Value::String(chat));
        c.insert("chat_at".into(), Value::String(iso_now_micro()));
    }
}

/// Which agent the coordinator is (core's AgentKind::note).
fn note_coordinator(repo: &mut Repo, cid: &str, cmd: &[String]) {
    if let Some(c) = coordinator_mut(repo, cid) {
        AgentKind::note(c, cmd);
    }
}

#[cfg(test)]
#[path = "tests/test_up.rs"]
mod tests;
