//! The tests' fake t3 (T3 Code's command line), for bullpen's mirror into T3 threads. It
//! logs each call to t3.log in $FAKE_DIR, a JSON list of its arguments a line, and answers
//! as T3 0.1.16 does: `thread start … --json` prints the new thread's ID (`thread-1`,
//! `thread-2`, … by how many it made), `thread send` prints "Sent.". With `t3_away` in
//! $FAKE_DIR, T3 isn't running: every call fails. With `t3_slow`, each call takes that
//! many seconds first, as a busy T3 does. `auth session issue --json` gives a token
//! (`session-1`/`token-1`, …) and `auth session revoke` takes it back, both kept in
//! t3_tokens.json; `thread show --json` shows a thread's group, whether it's settled and
//! its run going (`activeRunId`) and its latest (`latestRunId`, which `thread send` moves
//! on: its run ends at once, and unsettles the thread) from t3_state.json, which the
//! tests may write first. With `t3_queued`, a send's run stays queued instead (`queued`,
//! its status `queued`, no `activeRunId`), as a busy T3 holds it, and a settle cancels
//! the runs still queued (`cancelled`);
//! `project add PATH` makes PATH a project (kept in t3_projects.json; one there already
//! fails, as T3's does: its error and then its stack, all on stdout), and with
//! `t3_project_broke` it fails so with that file's error instead; `thread start` fails, as
//! T3's does, for a folder in no project and no git repository, and with `t3_start_fails`;
//! `serve` is T3's server, for the commands bullpen sends over its RPC (t3_serve.rs).

use bullpen_fakes::{
    append, broke, dumps, exit_code, exit_msg, fake_dir, finish, print, read_json, read_text, Fail, Res,
};
use serde_json::json;
use std::path::Path;

#[path = "t3_serve.rs"]
mod serve;

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    finish(run(&argv))
}

fn run(argv: &[String]) -> Res<()> {
    let d = fake_dir()?;
    if d.join("t3_away").exists() {
        return Err(exit_msg("Could not connect to the T3 Code server. Is it running?"));
    }
    if let Ok(secs) = read_text(&d.join("t3_slow")) {
        std::thread::sleep(std::time::Duration::from_secs_f64(secs.trim().parse().unwrap_or(1.0)));
    }
    append(&d.join("t3.log"), &dumps(&json!(argv)))?;
    let words: Vec<&str> = argv.iter().take(2).map(String::as_str).collect();
    match words.as_slice() {
        ["project", "add"] => project_add(&d, &argv[2..])?,
        ["thread", "start"] => {
            let at = argv.get(2).map_or("", String::as_str);
            if d.join("t3_start_fails").exists() {
                return Err(exit_msg("Provider session failed to start."));
            }
            if !in_a_project(&d, at) {
                return Err(exit_msg(&format!(
                    "No T3 Code project matches '{at}'. Pass a project id or a path inside a project."
                )));
            }
            let made = d.join("t3_threads");
            let n = match made.exists() {
                true => {
                    read_text(&made)?
                        .trim()
                        .parse::<u32>()
                        .map_err(|e| broke(&format!("t3_threads: {e}")))?
                        + 1
                }
                false => 1,
            };
            std::fs::write(&made, n.to_string()).map_err(|e| broke(&format!("t3_threads: {e}")))?;
            print(&dumps(
                &json!({"threadId": format!("thread-{n}"), "projectId": "p1", "runId": format!("run-{n}")}),
            ));
        }
        ["thread", "send"] => {
            sent(&d, argv.get(2).map_or("", String::as_str))?;
            print("Sent.")
        }
        ["thread", "show"] => show(&d, argv.get(2).map_or("", String::as_str))?,
        ["auth", "session"] => session(&d, &argv[2..])?,
        ["serve"] => serve::serve(&d)?,
        _ => {}
    }
    Ok(())
}

fn project_add(d: &Path, args: &[String]) -> Res<()> {
    let flag = |i: usize| args[i].starts_with("--") || (i > 0 && args[i - 1].starts_with("--"));
    let path = (0..args.len()).find(|&i| !flag(i)).map_or("", |i| args[i].as_str());
    if let Ok(error) = read_text(&d.join("t3_project_broke")) {
        return Err(t3_error(error.trim()));
    }
    let file = d.join("t3_projects.json");
    let mut projects = read_json(&file).unwrap_or(json!([]));
    let all = projects
        .as_array_mut()
        .ok_or_else(|| broke("t3_projects.json isn't a list"))?;
    if all.iter().any(|p| p == path) {
        return Err(t3_error(&format!(
            "ProjectAlreadyExistsError: An active project already exists for '{path}'."
        )));
    }
    all.push(json!(path));
    std::fs::write(&file, dumps(&projects)).map_err(|e| broke(&e.to_string()))?;
    print(&format!("Added project {path}."));
    Ok(())
}

fn t3_error(error: &str) -> Fail {
    print(&format!("ERROR (#2): {error}"));
    for frame in ["projectAddMutation", "runProjectMutation (definition)"] {
        print(&format!("    at {frame} (file:///t3/dist/binCli.mjs:1:1)"));
    }
    exit_code(1)
}

fn in_a_project(d: &Path, path: &str) -> bool {
    let projects = read_json(&d.join("t3_projects.json")).unwrap_or(json!([]));
    let added = projects.as_array().into_iter().flatten().filter_map(|p| p.as_str());
    let path = Path::new(path);
    added.map(Path::new).any(|p| path.starts_with(p)) || path.ancestors().any(|a| a.join(".git").exists())
}

fn sent(d: &Path, thread: &str) -> Res<()> {
    let file = d.join("t3_state.json");
    let mut state = read_json(&file).unwrap_or(json!({}));
    let t = &mut state[thread];
    let runs = t["runs"].as_u64().unwrap_or(0) + 1;
    t["runs"] = json!(runs);
    t["latestRunId"] = json!(format!("run-{thread}-{runs}"));
    if d.join("t3_queued").exists() {
        let mut queued = t["queued"].as_array().cloned().unwrap_or_default();
        queued.push(t["latestRunId"].clone());
        t["queued"] = json!(queued);
    }
    t["settled"] = json!(false);
    t["settledAt"] = serde_json::Value::Null;
    std::fs::write(&file, dumps(&state)).map_err(|e| broke(&e.to_string()))
}

fn show(d: &Path, thread: &str) -> Res<()> {
    let state = read_json(&d.join("t3_state.json")).unwrap_or(json!({}));
    let t = state.get(thread).cloned().unwrap_or(json!({}));
    let queued = t["queued"].as_array().is_some_and(|q| !q.is_empty());
    let status = if queued { "queued" } else { "completed" };
    let mut shown = json!({"threadId": thread, "status": status, "activeRunId": t["activeRunId"],
        "latestRunId": t["latestRunId"],
        "settled": t["settled"].as_bool().unwrap_or(false), "settledAt": t["settledAt"]});
    if !t["group"].is_null() {
        shown["group"] = t["group"].clone();
    }
    print(&dumps(&json!({"thread": shown, "error": null})));
    Ok(())
}

fn session(d: &Path, args: &[String]) -> Res<()> {
    let file = d.join("t3_tokens.json");
    let mut tokens = read_json(&file).unwrap_or(json!({}));
    let all = tokens
        .as_object_mut()
        .ok_or_else(|| broke("t3_tokens.json isn't an object"))?;
    match args.first().map(String::as_str) {
        Some("issue") => {
            let n = d.join("t3_issued");
            let n = read_text(&n)
                .ok()
                .and_then(|t| t.trim().parse::<u32>().ok())
                .unwrap_or(0)
                + 1;
            std::fs::write(d.join("t3_issued"), n.to_string()).map_err(|e| broke(&e.to_string()))?;
            let scopes: Vec<&String> = args.windows(2).filter(|w| w[0] == "--scope").map(|w| &w[1]).collect();
            let token = json!({"sessionId": format!("session-{n}"), "token": format!("token-{n}"), "scopes": scopes});
            all.insert(format!("session-{n}"), token.clone());
            print(&dumps(&token));
        }
        Some("revoke") => {
            let id = args.get(1).cloned().unwrap_or_default();
            match all.shift_remove(&id) {
                Some(_) => print(&format!("Revoked session {id}.")),
                None => print(&format!("No active session found for {id}.")),
            }
        }
        _ => return Ok(()),
    }
    std::fs::write(&file, dumps(&tokens)).map_err(|e| broke(&e.to_string()))
}
