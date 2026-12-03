//! `say`: the person says something to a repo's coordinator, from any pane. It's typed
//! into the coordinator's pane as if typed there, once its input is empty (as typed
//! news waits), whatever the repo's news setting: it's the person talking, not news.
//! From the chief's pane it's the chief talking: bullpen types `Chief: ` before its words
//! (FROM_CHIEF), so the chief can't leave it out, and a message without it is the person's;
//! and it goes in the chief's log (chief/gate.rs).

use crate::args::{pos, value, Arg, Args, Nargs};
use crate::coordinators::{alive, calling_coordinator, coordinator, coordinators};
use crate::go::relink::relink;
use crate::go::repo_or_here;
use crate::host::{Agent, Hold};
use crate::news::{delivery_lock, type_news, LINE_BREAK};
use crate::persons;
use crate::steer::{self, Steer, NOW, OTHERS, QUEUED};
use crate::typing::typing;
use bullpen_core::json::{s, Obj};
use bullpen_core::{fail, lock, Repo, Res};
use std::time::Duration;

const SAY: &[Arg] = &[
    pos("text", Nargs::Some, "what to say"),
    NOW,
    QUEUED,
    OTHERS,
    value(
        "--coordinator",
        "ID",
        "the coordinator (default: the repository's only one)",
    ),
    value(
        "--repo",
        "REPO",
        "the repository (default: the pane's, else this folder's)",
    ),
];

/// `say`: type TEXT into a repo's coordinator's pane.
pub fn cmd_say(argv: &[String]) -> Res<i32> {
    let a = Args::parse("say", argv, SAY);
    let st = steer::asked(&a)?;
    let text = a.args("text").join(" ");
    if text.trim().is_empty() {
        return fail("say what? give the words to type");
    }
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    let repo = repo_or_here(a.opt("--repo").unwrap_or(""), &block)?;
    persons::check_agents(&repo, "typing to the coordinator as the person", persons::SAY)?;
    let chief = persons::chief_here();
    let text = if chief { from_chief(&text) } else { text };
    let cid = which(&repo, a.opt("--coordinator").unwrap_or(""))?;
    if chief {
        crate::chief::gate::saying(&repo, &cid, &text);
    }
    if calling_coordinator(&repo).is_some_and(|c| s(c, "id") == cid) {
        return fail(format!("this is {cid}'s own pane: type it here"));
    }
    let (repo, c) = running(repo, &cid)?;
    say_to(&repo, &c, &text, &st)
}

const FROM_CHIEF: &str = "Chief: ";

fn from_chief(words: &str) -> String {
    match words.starts_with(FROM_CHIEF) {
        true => words.to_string(),
        false => format!("{FROM_CHIEF}{words}"),
    }
}

/// What `say` says of a message held back from to's pane.
fn held(hold: Hold, to: &str) -> String {
    match hold {
        Hold::Draft => format!("something is half-typed in {to}'s input: this is typed once it's empty"),
        Hold::Menu => format!("{to} is at a menu, where Enter would choose: this is typed once it's answered"),
    }
}

/// Coordinator cid's entry, its pane running: after a Rex restart its pane is found
/// again first (its ID changed, and maybe its session's), so the repo comes back read
/// anew. Fails when its pane is gone.
pub fn running(mut repo: Repo, cid: &str) -> Res<(Repo, Obj)> {
    if !alive(coordinator(&repo, cid))? {
        let stored = coordinator(&repo, cid).map(|c| s(c, "session").to_string());
        relink(&mut repo, &stored.unwrap_or_default())?;
        repo = Repo::new(&repo.root)?;
    }
    let c = match coordinator(&repo, cid) {
        Some(c) if alive(Some(c))? => c.clone(),
        _ => {
            return fail(format!(
                "{cid}'s pane in {} is gone: `bullpen up` there starts a coordinator again",
                repo.name()
            ))
        }
    };
    Ok((repo, c))
}

/// The coordinator named, else the repo's only one.
pub fn which(repo: &Repo, named: &str) -> Res<String> {
    let ids: Vec<&str> = coordinators(repo).iter().map(|c| s(c, "id")).collect();
    let name = repo.name();
    if ids.is_empty() {
        return fail(format!("{name} has no coordinator: `bullpen up` there starts one"));
    }
    if !named.is_empty() {
        if ids.contains(&named) {
            return Ok(named.into());
        }
        return fail(format!("{name} has no coordinator {named}; it has {}", ids.join(", ")));
    }
    if ids.len() > 1 {
        return fail(format!(
            "{name} has {} coordinators ({}): say which with --coordinator",
            ids.len(),
            ids.join(", ")
        ));
    }
    Ok(ids[0].into())
}

const WAIT_FOR_A_DELIVERY_UNDER_WAY_UP_TO: Duration = Duration::from_secs(2);

/// Type text into c's pane now, or, while something is half-typed there, once it's
/// empty, and at a menu of Antigravity's, once that's answered (the watcher types it, as
/// it does news; then nothing is sent now). With --queued it's typed already.
fn say_to(repo: &Repo, c: &Obj, text: &str, st: &Steer) -> Res<i32> {
    let (cid, agent) = (s(c, "id"), Agent::of(c));
    let to = format!("{cid} in {}", repo.name());
    let Some(alone) = lock::take_within(&delivery_lock(repo), WAIT_FOR_A_DELIVERY_UNDER_WAY_UP_TO)? else {
        let busy = format!("something is being typed to {}'s coordinators", repo.name());
        if st.queued {
            return fail(format!(
                "{busy}, so nothing was pressed in {cid}'s pane: try again in a moment"
            ));
        }
        let said = format!("{busy}: this is typed into {cid}'s pane once that's done");
        return leave_to_watcher(repo, cid, text, &said);
    };
    if st.queued {
        println!("{}", steer::send_queued(&agent, text, &to, st)?);
        return Ok(0);
    }
    if let Some(hold) = agent.holds()? {
        drop(alone);
        return leave_to_watcher(repo, cid, text, &held(hold, &to));
    }
    typing(|| {
        if let Some(why) = agent.tell(text)? {
            return fail(format!("couldn't type into {to}'s pane: {why}"));
        }
        println!("{}", steer::typed(&agent, text, "typed", &to, st));
        Ok(())
    })
}

fn leave_to_watcher(repo: &Repo, cid: &str, text: &str, said: &str) -> Res<i32> {
    let line = text.replace("\r\n", "\n").replace('\n', LINE_BREAK);
    typing(|| {
        type_news(repo, &line, &[cid.to_string()])?;
        println!("{said}");
        Ok(())
    })
}
