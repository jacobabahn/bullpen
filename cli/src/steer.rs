//! `tell --now` and `say --now`: what was typed to a working agent is sent now, not once
//! it's taken in by itself; with --queued, nothing is typed, and a message queued already
//! is. Their flags, and what they print. Pressing it is the host's (host/steer.rs).

use crate::args::{flag, value, Arg, Args};
use crate::host::steer::{Ask, Now};
use crate::host::Agent;
use bullpen_core::{fail, Res};

pub const NOW: Arg = flag(
    "--now",
    "have it take the message in now, if it's working: that cuts short what it writes or reads (a command goes on \
     in the background)",
);
pub const QUEUED: Arg = flag(
    "--queued",
    "with --now: type nothing, the message is queued in its pane already",
);
pub const OTHERS: Arg = value(
    "--others",
    "N",
    "with --now: up to N other messages queued there may go with it (they all go at once; default: none)",
);

/// What --now and the flags with it ask for.
#[derive(Default)]
pub struct Steer {
    pub now: bool,
    pub queued: bool,
    others: usize,
}

pub fn asked(a: &Args) -> Res<Steer> {
    let (now, queued) = (a.flag("--now"), a.flag("--queued"));
    let others = match a.opt("--others").map(str::parse::<usize>) {
        None => 0,
        Some(Ok(n)) => n,
        Some(Err(_)) => return fail("--others is a number: how many other queued messages may go too"),
    };
    if !now && (queued || a.opt("--others").is_some()) {
        return fail("--queued and --others go with --now");
    }
    Ok(Steer { now, queued, others })
}

/// Send now the words queued in the agent's pane already; what to print.
pub fn send_queued(agent: &Agent, words: &str, to: &str, st: &Steer) -> Res<String> {
    let ask = Ask {
        words,
        others: st.others,
        fresh: false,
    };
    match agent.send_now(&ask)? {
        Now::Taken => Ok(format!("sent to {to} now")),
        Now::NotQueued(Some(why)) => fail(format!(
            "{to}'s pane doesn't show that as queued, so nothing was pressed: {why}"
        )),
        Now::NotQueued(None) => fail(format!(
            "{to}'s pane doesn't show that as queued (it may have been taken in, or taken back): nothing was pressed"
        )),
        Now::Left { why, pressed: false } => fail(format!("not sent now, so it's still queued for {to}: {why}")),
        Now::Left { why, .. } => Ok(format!("queued for {to}: {why}")),
    }
}

/// The words were just typed and it's done (verb: "sent", "typed"): with --now, send them
/// now; what to print. Never fails: they were typed, and a failure reads as if they weren't.
pub fn typed(agent: &Agent, words: &str, verb: &str, to: &str, st: &Steer) -> String {
    if !st.now {
        return format!("{verb} to {to}");
    }
    let ask = Ask {
        words,
        others: st.others,
        fresh: true,
    };
    match agent.send_now(&ask) {
        Ok(Now::Taken) => format!("{verb} to {to}, and taken in now"),
        Ok(Now::NotQueued(None)) => format!("{verb} to {to}"),
        Ok(Now::NotQueued(Some(why))) => format!("{verb} to {to}, and whether it's queued there isn't known: {why}"),
        Ok(Now::Left { why, pressed: false }) => format!("queued for {to}, not sent now: {why}"),
        Ok(Now::Left { why, .. }) => format!("queued for {to}: {why}"),
        Err(e) => format!("{verb} to {to}, but whether it was taken in now isn't known: {}", e.0),
    }
}
