//! `handoff`: swap a coordinator between agents in place (docs/handoff.md). It keeps its
//! ID, its place in the layout (the new agent's pane is split off the outgoing one, which
//! then closes), its tasks, news cursor, board, chief routing and T3 thread, all of which go
//! by the ID (acp/handoff.rs). The outgoing agent writes `handoff.md` (graceful), or bullpen does from its
//! state (cold: note.rs). The new agent resumes its own conversation of this coordinator
//! when it had one, told what changed while it was away (away.rs), else starts anew with
//! the guide and handoff.md.
//!
//! The coordinator's entry keeps a session per agent, `sessions: {<agent>: {"chat",
//! "stepped_down_at", "news_cursor", "cmd", "guide"}}` (agents.rs names them), and its last
//! handoff, `handoff: {"from", "to", "at", "how", "why"}`, which `--back` goes by. The
//! repo's `coordinator_cmd` becomes the new agent's command, so its hooks (news by `wake`)
//! and its guide are that agent's; the workers' and reviewers' commands stay as they are.
//! A repository's coordinators share that command, so a handoff refuses while another is
//! running.
//!
//! Run in the coordinator's own pane, it goes on in the background (`_handoff`): that pane
//! closes with it, and the coordinator is to end its turn so it can write handoff.md.

mod agents;
mod away;
mod note;

use crate::args::{flag, usage_error, value, Arg, Args};
use crate::asked::Asked;
use crate::coordinators::{alive, calling_coordinator, coordinator, coordinator_mut, coordinators, session_for};
use crate::guide::{guide_hash, guide_text};
use crate::host::Agent;
use crate::jobs::{background, Job};
use crate::rex::{coordinator_label, rex_close, rex_run, rex_split, Split};
use agents::Kind as Handed;
use bullpen_core::chat::agy::{brain, GUIDE_FOLLOWS};
use bullpen_core::chat::coordinator as conversation;
use bullpen_core::json::{obj, s, strs, Obj};
use bullpen_core::paths::self_bin;
use bullpen_core::proc::resolve;
use bullpen_core::repo::{index_block, repo_root, unindex_block};
use bullpen_core::task::AgentKind;
use bullpen_core::task::{for_folder, with_model};
use bullpen_core::timeutil::{iso_now, iso_now_micro};
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};

const HANDOFF: &[Arg] = &[
    value("--agent", "AGENT", "the agent to hand the coordinator to: claude, agy or opencode").choices(agents::NAMES),
    flag("--back", "hand it back to the agent it had before its last handoff"),
    value("--model", "MODEL", "the new agent's --model (default: what it had, else its command's own)"),
    flag(
        "--fresh",
        "a new conversation, seeded with handoff.md, even where the agent has one of this coordinator's to resume",
    ),
    flag(
        "--cold",
        "don't ask the outgoing coordinator to write handoff.md: bullpen writes it from tasks, backlog, news and its conversation",
    ),
    value(
        "--coordinator",
        "ID",
        "the coordinator to hand off (default: this pane's, else the repository's only one)",
    ),
];

struct Plan {
    cid: String,
    from: &'static Handed,
    to: &'static Handed,
    model: Option<String>,
    fresh: bool,
    cold: bool,
}

pub fn cmd_handoff(argv: &[String]) -> Res<i32> {
    let a = Args::parse("handoff", argv, HANDOFF);
    let repo = Repo::new(repo_root()?)?;
    crate::persons::check(&repo, "handing a coordinator off", crate::persons::SAY)?;
    let plan = plan(&repo, &a, "handoff")?;
    if calling_coordinator(&repo).is_some_and(|c| s(c, "id") == plan.cid) {
        let mut job_argv = vec![self_bin().display().to_string(), "_handoff".into()];
        job_argv.extend(argv.iter().cloned());
        job_argv.extend(["--coordinator".into(), plan.cid.clone()]);
        let log = repo.dir.join("jobs.log");
        let job = Job {
            argv: job_argv,
            cwd: &repo.root,
            log: &log,
            what: format!("Handing {} to {}", plan.cid, plan.to.name()),
            task: None,
            pass_fds: vec![],
        };
        background(&job, false);
        let ask = match plan.cold {
            true => "",
            false => ", and write handoff.md when bullpen asks",
        };
        println!(
            "Handing {} to {} in the background: end your turn now{ask}. This pane closes when {} starts in its place.",
            plan.cid,
            plan.to.name(),
            plan.to.name()
        );
        return Ok(0);
    }
    run(repo, plan)
}

pub fn cmd_handoff_bg(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_handoff", argv, HANDOFF);
    let repo = Repo::new(repo_root()?)?;
    let plan = plan(&repo, &a, "_handoff")?;
    run(repo, plan)
}

fn plan(repo: &Repo, a: &Args, cmd: &str) -> Res<Plan> {
    let back = a.flag("--back");
    match (a.opt("--agent"), back) {
        (None, false) => usage_error(cmd, HANDOFF, "say which agent: --agent claude|agy|opencode, or --back"),
        (Some(_), true) => usage_error(cmd, HANDOFF, "--agent or --back, not both"),
        _ => {}
    }
    let c = which(repo, a.opt("--coordinator"))?;
    let cid = s(c, "id").to_string();
    let others: Vec<&str> = coordinators(repo)
        .into_iter()
        .filter(|o| s(o, "id") != cid && alive(Some(o)).unwrap_or(false))
        .map(|o| s(o, "id"))
        .collect();
    if !others.is_empty() {
        return fail(format!(
            "{}'s coordinators share one agent (coordinator_cmd), and {} runs too: a handoff swaps a \
             repository's only running coordinator",
            repo.name(),
            others.join(", ")
        ));
    }
    let from = agents::of_record(c);
    let to = match a.opt("--agent") {
        Some(name) => agents::named(name).expect("a choice"),
        None => match agents::named(s(obj(c, "handoff"), "from")) {
            Some(k) => k,
            None => return fail(format!("{cid} has no agent to go back to: it was never handed off")),
        },
    };
    let fresh = a.flag("--fresh");
    if to.name() == from.name() && !fresh {
        return fail(format!(
            "{cid} runs {} already: `--fresh` starts it a new conversation, seeded with handoff.md",
            to.name()
        ));
    }
    Ok(Plan {
        cid,
        from,
        to,
        model: a.opt("--model").filter(|m| !m.is_empty()).map(String::from),
        fresh,
        cold: a.flag("--cold"),
    })
}

fn which<'a>(repo: &'a Repo, named: Option<&str>) -> Res<&'a Obj> {
    if let Some(cid) = named.filter(|c| !c.is_empty()) {
        return match coordinator(repo, cid) {
            Some(c) => Ok(c),
            None => fail(format!("{} has no coordinator {cid}", repo.name())),
        };
    }
    if let Some(c) = calling_coordinator(repo) {
        return Ok(c);
    }
    let all = coordinators(repo);
    match all.as_slice() {
        [] => fail(format!("{} has no coordinator: `bullpen up` starts one", repo.name())),
        [c] => Ok(c),
        _ => {
            let ids: Vec<&str> = all.iter().map(|c| s(c, "id")).collect();
            fail(format!(
                "{} has {} coordinators ({}): say which with --coordinator",
                repo.name(),
                ids.len(),
                ids.join(", ")
            ))
        }
    }
}

fn run(repo: Repo, p: Plan) -> Res<i32> {
    let c = coordinator(&repo, &p.cid).cloned().unwrap_or_default();
    let note = note::path(&repo);
    let cold = match note::cold_why(&repo, &c, p.cold)? {
        Some(why) => Some(why),
        None => note::ask(&repo, &c, p.to)?.err(),
    };
    if let Some(why) = &cold {
        note::write_cold(&repo, &c, p.from, p.to, why)?;
    }
    let mut repo = Repo::new(&repo.root)?;
    let Some(c) = coordinator(&repo, &p.cid).cloned() else {
        return fail(format!("{} is no longer a coordinator of {}", p.cid, repo.name()));
    };
    let asked = Asked::default();
    let was_cmd = strs(&repo.cfg, "coordinator_cmd");
    let sessions = obj(&c, "sessions").clone();
    let outgoing_chat = outgoing_chat(&repo, &c);
    let saved = obj(&sessions, p.to.name()).clone();
    let cmd = command(p.to, &saved, &was_cmd, p.model.as_deref());
    repo.set("coordinator_cmd", json!(cmd));
    let mut said = news_fits(&mut repo, p.to);
    let label = coordinator_label(&repo);
    let follow = crate::up::follow(&repo);
    let resume = Some(s(&saved, "chat")).filter(|id| !id.is_empty() && !p.fresh);
    let (argv, chat) = match resume {
        Some(id) => {
            let msg = away::message(&repo, &p.cid, p.from.name(), &saved, &note, follow)?;
            (
                resume_argv(&repo, &asked, p.to, &cmd, id, &msg, &label, s(&saved, "guide"))?,
                Some(id.to_string()),
            )
        }
        None => {
            let me = self_bin().display().to_string();
            let first = crate::up::first_message(&repo.root_str(), &me, follow);
            let prompt = format!("{first} {}", away::took_over(&p.cid, p.from.name(), &note));
            crate::up::launch(&repo, &asked, &cmd, &prompt, &label)?
        }
    };
    let old = Agent::of(&c);
    let in_place = old.alive()?;
    match crate::news::hook::sync(&repo) {
        Ok(Some(done)) => said.push(format!("News hook: {done}.")),
        Ok(None) => {}
        Err(e) => said.push(format!("The news hook isn't in place: {e}. See `bullpen doctor`.")),
    }
    let runs = AgentKind::of_cmd(&cmd).unwrap_or_default();
    let t3 = crate::acp::handoff::begin(&repo, &p.cid, resume.map(|id| (id, runs)));
    let (session, block) = match place(&repo, &old, in_place, &label, &argv) {
        Ok(placed) => placed,
        Err(e) => {
            if let Err(again) = Repo::new(&repo.root).and_then(|was| crate::news::hook::sync(&was)) {
                eprintln!("bullpen: the news hook wasn't put back for {}: {again}", p.from.name());
            }
            return Err(e);
        }
    };
    let outgoing = json!({
        "chat": outgoing_chat,
        "stepped_down_at": iso_now(),
        "news_cursor": crate::news::read::news_size(&repo),
        "cmd": was_cmd,
        "guide": s(&c, "guide"),
    });
    let how = match &cold {
        None => json!({"from": p.from.name(), "to": p.to.name(), "at": iso_now(), "how": "graceful"}),
        Some(why) => json!({"from": p.from.name(), "to": p.to.name(), "at": iso_now(), "how": "cold", "why": why}),
    };
    if let Some(e) = coordinator_mut(&mut repo, &p.cid) {
        Agent::on_rex(&session, &block).record(e);
        AgentKind::note(e, &cmd);
        let mut sessions = sessions.clone();
        sessions.insert(p.from.name().into(), outgoing);
        sessions.insert(
            p.to.name().into(),
            json!({"chat": chat.clone().unwrap_or_default(), "cmd": cmd}),
        );
        e.insert("sessions".into(), Value::Object(sessions));
        e.insert("handoff".into(), how.clone());
        match &chat {
            Some(chat) => _ = e.insert("chat".into(), json!(chat)),
            None => _ = e.shift_remove("chat"),
        }
        e.insert("chat_at".into(), json!(iso_now_micro()));
        e.insert("started".into(), json!(iso_now()));
        crate::copies::record(e);
    }
    crate::up::given_guide(&mut repo, &asked, &p.cid)?;
    crate::news::wake::forget_agent(&repo, &p.cid)?;
    unindex_block(&old.id)?;
    index_block(&block, &repo, "coordinator")?;
    repo.save()?;
    if let Some(begun) = t3 {
        crate::acp::handoff::noted(begun, &repo, &p.cid, &how, resume.is_some());
    }
    if in_place {
        rex_close(&old.within, &old.id)?;
    }
    crate::acp::mirror::soon(&repo, &p.cid);
    let started = match resume {
        Some(id) => format!("resumed its own conversation ({id}), told what changed while it was away"),
        None => "in a new conversation, seeded with the guide and handoff.md".into(),
    };
    let written = match &cold {
        None => format!("written by {}", p.from.name()),
        Some(why) => format!("written by bullpen, cold: {why}"),
    };
    let place = match in_place {
        true => format!("in pane {block}, in place of {}", old.id),
        false => format!("in a new pane, {block}"),
    };
    println!(
        "{} handed from {} to {}: {started}, {place}.",
        p.cid,
        p.from.name(),
        p.to.name()
    );
    println!("handoff.md ({written}): {}", note.display());
    if let Some(m) = p
        .model
        .as_deref()
        .filter(|m| *m != "default" && !cmd.iter().any(|w| w == m))
    {
        println!("{} takes no model called {m}: it picks its own.", p.to.name());
    }
    for line in said {
        println!("{line}");
    }
    Ok(0)
}

fn place(repo: &Repo, old: &Agent, in_place: bool, label: &str, argv: &[String]) -> Res<(String, String)> {
    let held = crate::opencode_prompt::held(argv);
    let (session, block) = open(repo, old, in_place, label, argv)?;
    crate::opencode_prompt::send(held, &session, &block)?;
    Ok((session, block))
}

fn open(repo: &Repo, old: &Agent, in_place: bool, label: &str, argv: &[String]) -> Res<(String, String)> {
    if in_place {
        let root = repo.root_str();
        let at = Split {
            session: &old.within,
            beside: &old.id,
            ratio: 50,
            label,
            cwd: &root,
        };
        return Ok((old.within.clone(), rex_split(&at, argv)?));
    }
    let session = session_for(repo, Some(&old.within).filter(|w| !w.is_empty()).map(String::as_str))?;
    let block = rex_run(&session, &repo.root, label, argv, true)?;
    Ok((session, block))
}

fn command(to: &Handed, saved: &Obj, was: &[String], model: Option<&str>) -> Vec<String> {
    let had = strs(saved, "cmd");
    let base = if to.runs(&had) {
        had
    } else if to.runs(was) {
        was.to_vec()
    } else {
        agents::default_cmd(to)
    };
    with_model(&base, model)
}

fn news_fits(repo: &mut Repo, to: &Handed) -> Vec<String> {
    let mode = repo.cfg_str("news").to_string();
    let why = match mode.as_str() {
        "monitor" if to.agent != AgentKind::Claude => Some(format!(
            "news by monitor needs Claude Code's Monitor tool (`bullpen config --news wake` has {} wait for it)",
            to.name()
        )),
        "wake" => crate::news::hook::refusal(repo),
        _ => None,
    };
    let Some(why) = why else {
        return Vec::new();
    };
    repo.set("news", Value::from("type"));
    vec![format!("News for {} now comes typed, not by {mode}: {why}", to.name())]
}

#[allow(clippy::too_many_arguments)]
fn resume_argv(
    repo: &Repo,
    asked: &Asked,
    to: &Handed,
    cmd: &[String],
    id: &str,
    msg: &str,
    label: &str,
    had_guide: &str,
) -> Res<Vec<String>> {
    let mut argv = resolve(&for_folder(cmd, &repo.root_str()));
    argv.extend((to.resume)(id));
    let guide = guide_text(Some(repo), asked)?;
    if let Some(first) = to.first {
        let msg = match guide_hash(&guide) == had_guide {
            true => msg.to_string(),
            false => format!("{msg}{GUIDE_FOLLOWS}\n\n{guide}"),
        };
        argv.extend([first.into(), msg]);
    } else {
        argv.extend([
            "-n".into(),
            label.into(),
            "--append-system-prompt".into(),
            guide,
            msg.into(),
        ]);
    }
    Ok(argv)
}

fn outgoing_chat(repo: &Repo, c: &Obj) -> String {
    let own = conversation::own(&repo.dir, c).session;
    if !own.is_empty() {
        return own;
    }
    let found =
        crate::acp::agent::named(repo, s(c, "id")).and_then(|a| a.transcript(&crate::acp::agent::Homes::here()));
    let Some(path) = found else {
        return String::new();
    };
    match path.strip_prefix(brain()) {
        Ok(rest) => rest.iter().next().map(|id| id.to_string_lossy().into_owned()),
        Err(_) => path.file_stem().map(|id| id.to_string_lossy().into_owned()),
    }
    .unwrap_or_default()
}
