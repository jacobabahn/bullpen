//! Starting the chief: `chief up`, and `bullpen chief` when none runs. It is Claude Code or
//! Antigravity (agy.rs), run as `chief_cmd` says, else the global `coordinator_cmd`, in its
//! own folder (<state>/chief/); in a tab of the `chief` session (a new session when there
//! is none). Claude Code is named LABEL, with a session ID bullpen picks and its guide as its
//! system prompt. `chief up --here` makes the agent in this pane the chief instead: an
//! Antigravity one only when it runs in the chief's folder, where the hooks that guard it are
//! (agy_proc.rs reads its folder and command line).
//!
//! An Antigravity chief keeps `--dangerously-skip-permissions` only from `chief_cmd`, never
//! from the `coordinator_cmd` it falls back to, and its record says so (`unasked`), which
//! `chief up` and `bullpen chief` tell the person (agy::UNASKED).
//!
//! For Claude Code its folder's `.claude/settings.local.json` denies it the tools that write
//! files (DENIED), whatever else the file holds. The record notes the agent (`agent: "agy"`)
//! and the guide it was given (`guide`, its hash: chief/guide.rs tells it what changed). Its pane goes into the pane index as the
//! chief's, with the process it runs, so `persons::chief_here` knows its commands. Once
//! it runs, every coordinator's guide has its section (prompts/coordinator/chief.md):
//! each running coordinator is told.

use super::{folder, guide, record, running, running_or_closed, save, LABEL, ROLE, SESSION};
use crate::args::{flag, Arg, Args};
use crate::host::Agent;
use crate::rex::run_in_own_session;
use bullpen_core::config::inherited_config;
use bullpen_core::json::{s, strs, Obj};
use bullpen_core::paths::self_bin;
use bullpen_core::proc::resolve;
use bullpen_core::repo::{block_entry, index_unowned};
use bullpen_core::task::{is_antigravity, is_claude, AgentKind};
use bullpen_core::timeutil::iso_now_micro;
use bullpen_core::{fail, Res};
use serde_json::json;

const UP: &[Arg] = &[flag("--here", "make the agent in this pane the chief")];

const DENIED: &[&str] = &["Write", "Edit", "NotebookEdit"];

pub fn cmd_up(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief up", argv, UP);
    if a.flag("--here") {
        return here();
    }
    match up()? {
        (rec, false) => println!("the chief is running already: {}", s(&rec, "block")),
        (rec, true) => {
            println!("the chief started: {}", s(&rec, "block"));
            say_unasked(&rec);
        }
    }
    Ok(0)
}

pub fn say_unasked(rec: &Obj) {
    if rec.get("unasked") == Some(&json!(true)) {
        println!("Note: {}.", super::agy::UNASKED);
    }
}

pub fn up() -> Res<(Obj, bool)> {
    let rec = super::record();
    let gone = || crate::rex::bare_shell(s(&rec, "session"), s(&rec, "block")).unwrap_or(false);
    let restart = crate::agy_resume::restart_of(&rec, String::new).filter(|_| gone());
    Ok(match running_or_closed()? {
        Some(rec) => (rec, false),
        None => (start(restart)?, true),
    })
}

pub fn start(restart: Option<serde_json::Value>) -> Res<Obj> {
    let cmd = command()?;
    let dir = folder();
    let me = self_bin().display().to_string();
    let text = guide::text_for(is_antigravity(&cmd))?;
    let again = restart.filter(|r| is_antigravity(&cmd) && crate::agy_resume::restart_agent(r) == AgentKind::Agy);
    let (argv, chat) = match (is_antigravity(&cmd), &again) {
        (true, Some(r)) => {
            let flags = crate::agy_resume::again(r, super::agy::FOLLOW, &text);
            (
                super::agy::argv_with(&cmd, flags)?,
                r["chat"].as_str().map(String::from),
            )
        }
        (true, None) => (super::agy::argv(&cmd, &super::agy::first_message(&me), &text)?, None),
        (false, _) => claude(&cmd, &me)?,
    };
    let (session, block) = run_in_own_session(SESSION, "Chief", &dir, LABEL, &argv)?;
    let rec = keep(&session, &block, chat, &cmd, &text)?;
    told_coordinators();
    Ok(rec)
}

fn claude(cmd: &[String], me: &str) -> Res<(Vec<String>, Option<String>)> {
    deny_writes()?;
    crate::news::chief::install_hook()?;
    super::agy::unguard()?;
    let mut argv = resolve(cmd);
    let chat = crate::chat_ids::start(cmd).map(|(chat, flags)| {
        argv.extend(flags);
        chat
    });
    argv.extend(["-n".into(), LABEL.into(), "--append-system-prompt".into()]);
    argv.extend([guide::text_for(false)?, first_message(me)]);
    Ok((argv, chat))
}

pub fn command() -> Res<Vec<String>> {
    let cfg = inherited_config()?;
    let own = strs(&cfg, "chief_cmd");
    let cmd = if own.is_empty() {
        super::agy::inherited(strs(&cfg, "coordinator_cmd"))
    } else {
        own
    };
    if !is_claude(&cmd) && !is_antigravity(&cmd) {
        return fail(format!(
            "the chief runs Claude Code or Antigravity, and its command is `{}`: set `chief_cmd` in the global \
             config.json to a claude or agy command",
            cmd.join(" ")
        ));
    }
    if is_antigravity(&cmd) {
        super::agy::check(&cmd)?;
    }
    Ok(cmd)
}

pub fn first_message(me: &str) -> String {
    format!(
        "You are the bullpen chief. The bullpen CLI is {me}. Run `{me} repos` and `{me} ls --all-repos`, then say \
         in one short line that you are ready."
    )
}

fn keep(session: &str, block: &str, chat: Option<String>, cmd: &[String], guide: &str) -> Res<Obj> {
    let mut rec = Obj::new();
    AgentKind::note(&mut rec, cmd);
    if is_antigravity(cmd) && super::agy::unasked(cmd) {
        rec.insert("unasked".into(), json!(true));
    }
    crate::guide::give_guide(&mut rec, guide)?;
    rec.insert("session".into(), json!(session));
    rec.insert("block".into(), json!(block));
    if let Some(chat) = chat {
        rec.insert("chat".into(), json!(chat));
        rec.insert("chat_at".into(), json!(iso_now_micro()));
    }
    rec.insert("started".into(), json!(iso_now_micro()));
    save(&rec)?;
    crate::news::chief_backstop::forget()?;
    crate::news::chief_waiter::update_wait(|w| w.remove(bullpen_core::fleet::chief::NUDGED))?;
    index_unowned(block, ROLE)?;
    crate::persons::note_agent_process(&Agent::on_rex(session, block))?;
    crate::acp::chief::soon();
    Ok(rec)
}

fn deny_writes() -> Res<()> {
    let path = folder().join(crate::news::hook::FILE);
    let mut settings = crate::news::hook::read(&path)?.unwrap_or_default();
    let permissions = settings.entry("permissions").or_insert_with(|| json!({}));
    let Some(permissions) = permissions.as_object_mut() else {
        return fail(format!("{}: its permissions aren't an object", path.display()));
    };
    let deny = permissions.entry("deny").or_insert_with(|| json!([]));
    let Some(deny) = deny.as_array_mut() else {
        return fail(format!("{}: its permissions.deny isn't a list", path.display()));
    };
    let missing: Vec<&&str> = DENIED.iter().filter(|t| !deny.contains(&json!(t))).collect();
    if missing.is_empty() && path.exists() {
        return Ok(());
    }
    deny.extend(missing.into_iter().map(|t| json!(t)));
    crate::news::hook::write(&path, &settings)
}

fn here() -> Res<i32> {
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    if block.is_empty() {
        return fail("--here needs REX_BLOCK (run it from the agent's own Rex pane)");
    }
    let session = crate::rex::session_here();
    if session.is_empty() {
        return fail(format!(
            "--here: Rex can't say which session holds this pane ({block}); is its server up?"
        ));
    }
    crate::persons::check_anywhere("making this pane the chief", crate::persons::SAY)?;
    let agy = match crate::chat_ids::in_agy() {
        true => Some(agy_here()?),
        false => None,
    };
    let role = s(&block_entry(&block), "role").to_string();
    if !role.is_empty() && role != ROLE {
        return fail(format!(
            "this pane is bullpen's already (its {role}'s): make the chief in a pane of its own"
        ));
    }
    let rec = record();
    if role == ROLE && s(&rec, "block") == block {
        println!("the chief: this pane ({block}), already.");
    } else {
        if let Some(other) = running()? {
            return fail(format!(
                "the chief runs already, in {}: there is one for each state folder. Close its pane first",
                s(&other, "block")
            ));
        }
        let cmd = agy.clone().unwrap_or_default();
        match agy.is_some() {
            true => super::agy::guard()?,
            false => {
                deny_writes()?;
                crate::news::chief::install_hook()?;
            }
        }
        keep(
            &session,
            &block,
            crate::chat_ids::own(),
            &cmd,
            &guide::text_for(agy.is_some())?,
        )?;
        told_coordinators();
        println!("the chief: this pane ({block}).");
        if agy.is_some() && super::agy::unasked(&cmd) {
            println!(
                "{}",
                super::agy::UNASKED.replace("as chief_cmd says", "as it was started")
            );
        }
    }
    let me = self_bin().display().to_string();
    println!("Run `{me} chief guide` to read the chief's guide, and follow it.");
    Ok(0)
}

fn agy_here() -> Res<Vec<String>> {
    let dir = folder();
    let Some(p) = crate::agy_proc::above() else {
        return fail(format!(
            "this pane runs Antigravity, and the folder it runs in can't be read, so it can't be told to be the \
             chief's ({}): `bullpen chief up` starts an Antigravity chief there",
            dir.display()
        ));
    };
    let same = |a: &std::path::Path, b: &std::path::Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same(&p.cwd, &dir) {
        return fail(format!(
            "this Antigravity runs in {}: an Antigravity chief runs in the chief's folder, {}, where bullpen's hook \
             refuses its file writes. Start agy there (`cd {} && agy`) and run this again, or `bullpen chief up` starts \
             one",
            p.cwd.display(),
            dir.display(),
            dir.display()
        ));
    }
    Ok(p.argv)
}

fn told_coordinators() {
    crate::guide::tell_guide_changes_everywhere();
}
