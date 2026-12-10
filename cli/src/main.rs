//! bullpen's entry (bin/bullpen runs target/bullpen). It looks the command up in the
//! table (commands.rs): no command or `--help` prints the help, a command runs, and a
//! name bullpen doesn't have is one line (an internal one first catches up with a newer
//! build: build::catch_up). A command the chief may not run is refused in its pane
//! before it runs (chief/acts.rs); an act of the chief's is logged once it's done
//! (chief/gate.rs), and the task's hand it took is let go (hands.rs).

#[macro_use]
mod lines; // first: the eprintln! and println! every module below uses

mod accept;
mod acp;
mod agents;
mod agy_hooks;
mod agy_proc;
mod agy_resume;
mod ancestors;
mod answer;
mod args;
mod asked;
mod attribution;
mod auto_accept;
mod backlog;
mod become_ready;
mod board;
mod brief;
mod build;
mod build_watch;
mod chat_ids;
mod check;
mod chief;
mod claude_tmp;
mod close;
mod commands;
mod completions;
mod config;
mod conventional;
mod coordinators;
mod copies;
mod diff;
mod doctor;
mod events;
mod git_names;
mod go;
mod guide;
mod handoff;
mod hands;
mod help;
mod hooks;
mod host;
mod issues;
mod jobs;
mod keep;
mod keys;
mod limit;
mod limit_agy;
mod limit_cmd;
mod limit_opencode;
mod limit_scope;
mod line_edit;
mod mission;
mod modes;
mod news;
mod notes;
mod notifications;
mod opencode_plugin;
mod opencode_prompt;
mod overlap;
mod panes;
mod persons;
mod pick;
mod prompt_view;
mod prs;
mod push_remote;
mod ready;
mod repos;
mod revert;
mod review;
mod rex;
mod risk;
mod risk_late;
mod risk_paths;
mod rules;
mod saves;
mod say;
mod screen;
mod settings_guard;
mod show;
mod start;
mod stats;
mod steer;
mod stepper;
mod stop_hook;
mod stops;
mod suggestion;
mod task_line;
mod tours;
mod triage;
mod turn;
mod typing;
mod up;
mod verify_skill;
mod watcher;
mod web;
mod whose_pane;

// the tests read no settings or state of this machine's (core's isolated.rs)
bullpen_core::isolate_tests!();

use bullpen_core::paths;
use std::ffi::OsString;

/// Run a command: its error is "bullpen: …", exit 1; what its saves set off runs after.
fn run(cmd: &commands::Command, argv: &[OsString]) -> i32 {
    let mut rest: Vec<String> = argv[1..].iter().map(|a| a.to_string_lossy().into_owned()).collect();
    if chief::acts::ACTS.contains(&cmd.name) {
        chief::gate::take_reason(&mut rest);
    }
    let result = chief::acts::check(cmd.name, &rest).and_then(|_| (cmd.run)(&rest));
    chief::gate::finish(cmd.name, &rest, &result);
    hands::release();
    let code = match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("bullpen: {e}");
            1
        }
    };
    saves::run_later();
    code
}

fn main() {
    // die quietly on a closed pipe, as a shell tool does, rather than panic
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    // bullpen's checkout, from this program's path while it still has one (`build` renames a new one over it)
    let _ = paths::home();
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(first) = argv.first().map(|a| a.to_string_lossy().into_owned()) else {
        print!("{}", help::top_help(help::term_width()));
        std::process::exit(2);
    };
    if first == "-h" || first == "--help" {
        print!("{}", help::top_help(help::term_width()));
        std::process::exit(0);
    }
    let Some(cmd) = commands::find(&first) else {
        // returns only when it can't run the call with a newer build
        match build::catch_up(&argv) {
            Ok(true) => eprintln!("{}", build::not_in_build(&first)),
            Ok(false) => eprintln!("{}", help::unknown_command(&first)),
            Err(e) => {
                eprintln!("bullpen: {e}");
                std::process::exit(1);
            }
        }
        std::process::exit(2);
    };
    std::process::exit(run(cmd, &argv));
}
