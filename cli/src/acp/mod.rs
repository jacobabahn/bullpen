//! `bullpen acp`: bullpen's agents in T3 Code, over the Agent Client Protocol
//! (docs/acp.md; the design is docs/prd/acp.md). T3 runs it as a Local ACP provider, and
//! its sessions are bullpen's agents, which keep running in Rex: T3 only shows them. The
//! server (server.rs) answers T3 over stdio; the mirror (mirror.rs) starts a T3 run for
//! each turn an agent takes, each review round and each time a task becomes ready, which
//! asks the person what to do with it (ready.rs). What the person types in a thread goes
//! to the agent in Rex (typing.rs), and stopping a run there interrupts it. A rebuilt
//! bullpen takes over a running `bullpen acp` between runs (reload.rs). `bullpen acp
//! setup` prints the person's one-time provider setup, and with `--check` makes a thread
//! on the provider to see that it answers.

pub mod agent;
pub mod agy_turn;
pub mod chief;
pub mod group;
pub mod handoff;
pub mod map;
pub mod marker;
pub mod mirror;
pub mod ready;
pub mod reload;
pub mod review;
pub mod rpc;
pub mod server;
pub mod spock;
pub mod stream;
pub mod t3;
pub mod tidy;
pub mod turns;
pub mod typing;
pub mod updates;
pub mod ws;

#[cfg(test)]
#[path = "tests/fake.rs"]
pub mod fake;

#[cfg(test)]
#[path = "tests/test_acp.rs"]
mod tests;

use crate::acp::agent::Homes;
use crate::args::{flag, pos, value, Args, Nargs, SUPPRESS};
use bullpen_core::fail::fail;
use bullpen_core::paths::self_bin;
use bullpen_core::repo::{known_repos, repo_root, repo_root_of};
use bullpen_core::{Repo, Res};
use std::io::{BufReader, Cursor, Read};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ACP: &[crate::args::Arg] = &[
    pos(
        "what",
        Nargs::Maybe,
        "setup: print the T3 provider's setup (run by T3 without it)",
    )
    .choices(&["setup"]),
    flag(
        "--check",
        "with setup: make a thread on the provider in T3, to see that it answers",
    ),
    value("--carry", "FILE", SUPPRESS),
];

pub fn cmd_acp(argv: &[String]) -> Res<i32> {
    let a = Args::parse("acp", argv, ACP);
    if a.arg("what") == Some("setup") {
        return setup(a.flag("--check"));
    }
    let mut carry = match a.opt("--carry") {
        Some(file) => reload::Carry::take(Path::new(file)),
        None => {
            mirror::sweep_soon();
            reload::Carry::default()
        }
    };
    let program = Arc::new(reload::Program::at(crate::build::CLI.installed()));
    let watched = program.clone();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let ctx = Arc::new(server::Ctx {
        homes: Homes::here(),
        pace: stream::PACE,
        repo_of: Box::new(|folder| {
            chief::at(folder).or_else(|| repo_root_of(folder).ok().and_then(|root| Repo::new(root).ok()))
        }),
        repos: Box::new(|| {
            let mut all = known_repos().unwrap_or_default();
            all.push(chief::target());
            all
        }),
        cwd,
        panes: Box::new(typing::InRex),
        commands: Box::new(ready::InBullpen),
        rebuilt: Box::new(move || watched.rebuilt(|| crate::build::building().unwrap_or(true))),
    });
    let out = server::Out::new(std::io::stdout());
    loop {
        let stdin = std::fs::File::from(std::io::stdin().as_fd().try_clone_to_owned()?);
        let pending = Cursor::new(std::mem::take(&mut carry.pending));
        let mut input = BufReader::new(pending.chain(stdin));
        let sessions = std::mem::take(&mut carry.sessions);
        let Some(next) = server::serve(&mut input, out.clone(), ctx.clone(), sessions) else {
            return Ok(0);
        };
        carry = next;
        let err = reload::exec(&program.path, &carry);
        eprintln!("bullpen acp: couldn't start the rebuilt bullpen, so this one carries on: {err}");
    }
}

fn setup(check: bool) -> Res<i32> {
    let me = self_bin().display().to_string();
    println!("In T3 Code: Settings → Providers → Add → Local ACP command.");
    println!("  Command: {me}");
    println!("  Arguments: acp");
    println!("Then, in each repository to show: bullpen config --t3-view on");
    println!(
        "And for the chief: bullpen config --global --t3-view on (every repository without its own too); \
         bullpen adds its folder to T3 as the project `bullpen's chief`"
    );
    let Some(t3) = t3::program() else {
        return fail("T3 isn't installed here: no ~/.t3/runtime/service-state.json names a t3 to run");
    };
    println!("T3: {}", t3.display());
    let found = t3::provider();
    let t3::Provider::Ready(provider) = &found else {
        if check {
            return fail(found.why());
        }
        println!("{}", found.why());
        return Ok(0);
    };
    println!("The provider bullpen sends to: {provider}");
    if !check {
        return Ok(0);
    }
    let root = repo_root()?.display().to_string();
    let args = [
        "thread",
        "start",
        &root,
        "bullpen acp setup check",
        "--provider",
        provider,
        "--model",
        "default",
        "--title",
        "bullpen acp: setup check",
        "--wait",
    ];
    let mut cmd = std::process::Command::new(&t3);
    cmd.args(args);
    let done = bullpen_core::proc::quiet(cmd, 60)?;
    if !done.ok() {
        let said = if done.stderr.trim().is_empty() {
            &done.stdout
        } else {
            &done.stderr
        };
        return fail(format!("T3 didn't run bullpen acp: {}", said.trim()));
    }
    println!("T3 ran bullpen acp on {provider}: the provider works. Its test thread can go.");
    Ok(0)
}
