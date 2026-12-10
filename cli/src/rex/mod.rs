//! Rex: bullpen's one adapter to it. Every `rex` the command line runs goes through here:
//! resolving a pane (`resolve_block`, `find_pane` by ID or label in the session's view),
//! typing into it (`input.rs`: `submit`, `press`), reading it (`read.rs`: `read_screen`,
//! the live screen; `read_all`, the whole scrollback), running a command on its session's
//! host (`exec.rs`: `exec_on_session`), and focusing, placing and closing panes, its
//! terminal and program. What the Rex here can do beyond 1.0.1 is found once a run
//! (`features.rs`). An agent on Rex is reached through the host interface (host/rex.rs),
//! which calls these; the Rex-only code (panes, boards, the watcher) calls them itself.
//! A session or block that Python has as None is "" here: Rex is given `-s` only for a
//! session there is. docs/rex.md lists each place bullpen talks to Rex.
//!
//! A pane Rex starts doesn't inherit bullpen's environment: its settings (`state_env`,
//! BULLPEN_BOARD too, so a board runs the program doctor and `up` expect of it) go to Rex
//! as `--env` (`pane_env`) or the terminal's `env` (`terminal`), which Rex keeps with the
//! terminal through a restart, and the command is the program itself, which Rex's resume
//! rules go by. Only a hook's command, run by a shell, starts with `env` (`with_state`).
//! An Antigravity agent's pane also has AGY_QUIET (`pane_env`): Antigravity's own notice
//! that its conversation has been idle 30 minutes with a command in the background, a
//! turn each time for an agent whose `news --wait` runs there, comes once a year instead
//! (docs/antigravity.md, How it's started). An OpenCode agent's has OPENCODE_DB, a
//! database of bullpen's own in its state, and its model, which its TUI takes from config
//! alone: a `--model` bullpen gives it goes into OPENCODE_CONFIG_CONTENT (`pane_argv`
//! takes it out of the command; docs/opencode.md, How it's started).
//! A pane whose program a Rex restart didn't resume comes back as a bare shell
//! (`bare_shell`: its shell in front, and no resume record); `still_running` closes such a
//! pane of bullpen's label, and leaves one made bullpen's with `--here` to the person
//! (docs/rex-restarts.md).

use bullpen_core::fail::Res;
use bullpen_core::json::{py_str, s, truthy, Obj};
use bullpen_core::paths::rex;
use bullpen_core::proc::{run, Done};
pub use bullpen_core::rex::{resolve_block, session_here};
use bullpen_core::task::{is_antigravity, is_opencode, model_in, with_model};
use bullpen_core::Repo;
pub use exec::exec_on_session;
pub use input::{press, rex_send, submit, type_into, Typing};
pub use labels::{is_label, HIDE_HINT};
pub use read::{
    capture_vt, capture_vt_enough, forward_as_spaces, has_filled_lines, read_all, read_enough, read_screen, screen,
    screen_end, screen_enough, without_sgr, Format, Read,
};
use serde_json::{json, Value};
use std::path::Path;

pub mod cmd;
pub mod exec;
pub mod features;
pub mod input;
pub mod labels;
pub mod read;

/// rex, the words before, `-s session` when there's one, then the words after.
fn rex_argv(session: &str, before: &[&str], after: &[&str]) -> Vec<String> {
    let mut argv = vec![rex()];
    argv.extend(before.iter().map(|s| s.to_string()));
    if !session.is_empty() {
        argv.extend(["-s".to_string(), session.to_string()]);
    }
    argv.extend(after.iter().map(|s| s.to_string()));
    argv
}

pub fn alive(session: &str, block: &str) -> Res<bool> {
    if block.is_empty() {
        return Ok(false);
    }
    let mut argv = vec![rex(), "block".into(), "inspect".into(), block.into()];
    if !session.is_empty() {
        argv.extend(["-s".into(), session.into()]);
    }
    Ok(run(&argv, false)?.ok())
}

pub fn answers() -> Res<bool> {
    Ok(server_status()?.ok())
}

pub fn server_status() -> Res<Done> {
    run(&[rex().as_str(), "server", "status", "--json"], false)
}

pub fn actions() -> Res<Done> {
    run(&[rex().as_str(), "actions", "--json"], false)
}

pub fn config_check() -> Res<Done> {
    run(&[rex().as_str(), "config", "check", "--json"], false)
}

pub fn reload_config() -> Res<Done> {
    run(&[rex().as_str(), "config", "reload"], false)
}

pub struct Split<'a> {
    pub session: &'a str,
    pub beside: &'a str,
    pub ratio: u32,
    pub label: &'a str,
    pub cwd: &'a str,
}

pub fn rex_split(at: &Split, argv: &[String]) -> Res<String> {
    let mut cmd: Vec<String> = [
        rex().as_str(),
        "split",
        "--json",
        "--focus=false",
        "-s",
        at.session,
        "-b",
    ]
    .iter()
    .map(|a| a.to_string())
    .collect();
    cmd.extend([at.beside.to_string(), "--split=right".into()]);
    cmd.extend([
        "--ratio".into(),
        at.ratio.to_string(),
        "--label".into(),
        at.label.into(),
    ]);
    cmd.extend(["-c".into(), at.cwd.into()]);
    cmd.extend(as_flags(pane_env(argv)));
    cmd.push("--".into());
    cmd.extend(pane_argv(argv));
    first_block(&run(&cmd, true)?.stdout)
}

/// Call a Rex server API method; -s fills in session_id. None when it fails or says
/// nothing; JSON that doesn't parse is an error, as json.loads raises.
pub fn rex_api(session: &str, method: &str, args: &Value, check: bool) -> Res<Option<Value>> {
    let args = bullpen_core::json::dumps_line(args);
    let p: Done = run(&rex_argv(session, &["api", "call"], &[method, &args]), check)?;
    if !p.ok() || p.stdout.trim().is_empty() {
        return Ok(None);
    }
    match serde_json::from_str(&p.stdout) {
        Ok(v) => Ok(Some(v)),
        Err(e) => bullpen_core::fail(format!("rex api {method} said what isn't JSON: {e}")),
    }
}

/// The session's windows, layers and blocks, or None if Rex can't say.
pub fn rex_view(session: &str) -> Res<Option<Obj>> {
    let v = rex_api(session, "session.view", &Value::Object(Obj::new()), false)?;
    Ok(match v {
        Some(Value::Object(o)) if o.contains_key("windows") => Some(o),
        _ => None,
    })
}

/// The terminal device of a pane's program, or None.
pub fn pane_tty(session: &str, block: &str) -> Res<Option<String>> {
    let p = run(&rex_argv(session, &["block", "call"], &["-b", block, "process"]), false)?;
    if !p.ok() || p.stdout.trim().is_empty() {
        return Ok(None);
    }
    let v: Value = match serde_json::from_str(&p.stdout) {
        Ok(v) => v,
        Err(e) => return bullpen_core::fail(format!("rex said what isn't JSON: {e}")),
    };
    let pid = v.get("child").and_then(|c| c.get("pid")).filter(|p| truthy(Some(p)));
    let Some(pid) = pid else { return Ok(None) };
    let pid = bullpen_core::json::py_str(pid);
    let tty = run(&["ps", "-o", "tty=", "-p", &pid], false)?.stdout;
    let tty = tty.trim();
    Ok(if tty.is_empty() || tty.starts_with('?') {
        None
    } else if tty.starts_with('/') {
        Some(tty.into())
    } else {
        Some(format!("/dev/{tty}"))
    })
}

pub fn state_env() -> Vec<String> {
    env_of(|k| std::env::var(k).ok())
}

fn env_of(var: impl Fn(&str) -> Option<String>) -> Vec<String> {
    ["BULLPEN_STATE", "BULLPEN_GH", "BULLPEN_REX", "BULLPEN_BOARD"]
        .iter()
        .filter_map(|k| var(k).filter(|v| !v.is_empty()).map(|v| format!("{k}={v}")))
        .collect()
}

pub const AGY_QUIET: &str = "AGY_CLI_BACKGROUND_TASK_IDLE_NUDGE_SECONDS=31536000";

pub fn pane_env(argv: &[String]) -> Vec<String> {
    let mut env = state_env();
    if is_antigravity(argv) {
        env.push(AGY_QUIET.into());
    }
    if is_opencode(argv) {
        let db = opencode_db();
        if let Some(dir) = db.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        env.push(format!("OPENCODE_DB={}", db.display()));
        if let Some(model) = model_in(argv) {
            env.push(format!("OPENCODE_CONFIG_CONTENT={}", json!({ "model": model })));
        }
    }
    env
}

pub fn opencode_db() -> std::path::PathBuf {
    bullpen_core::chat::opencode::db()
}

pub fn pane_argv(argv: &[String]) -> Vec<String> {
    match is_opencode(argv) {
        true => with_model(argv, Some("default")),
        false => argv.to_vec(),
    }
}

fn as_flags(env: Vec<String>) -> Vec<String> {
    env.into_iter().flat_map(|e| ["--env".to_string(), e]).collect()
}

pub fn terminal(argv: &[String], cwd: &str) -> Value {
    terminal_with(&pane_argv(argv), cwd, &pane_env(argv))
}

fn terminal_with(argv: &[String], cwd: &str, env: &[String]) -> Value {
    let mut options = json!({"command": argv, "cwd": cwd});
    let vars: serde_json::Map<String, Value> = env
        .iter()
        .filter_map(|e| e.split_once('='))
        .map(|(k, v)| (k.to_string(), json!(v)))
        .collect();
    if !vars.is_empty() {
        options["env"] = Value::Object(vars);
    }
    options
}

pub fn with_state(argv: &[String]) -> Vec<String> {
    with_env(argv, &state_env())
}

fn with_env(argv: &[String], env: &[String]) -> Vec<String> {
    if env.is_empty() {
        return argv.to_vec();
    }
    let mut out = vec!["env".to_string()];
    out.extend(env.iter().cloned());
    out.extend(argv.iter().cloned());
    out
}

/// `rex run`: argv in a new tab, labelled label, in cwd; its block.
pub fn rex_run(session: &str, cwd: &Path, label: &str, argv: &[String], focus: bool) -> Res<String> {
    let focus = format!("--focus={}", if focus { "true" } else { "false" });
    let cwd = cwd.display().to_string();
    let mut cmd = vec![
        rex(),
        "run".into(),
        "--json".into(),
        focus,
        "--label".into(),
        label.into(),
    ];
    cmd.extend(["-c".into(), cwd]);
    if !session.is_empty() {
        cmd.extend(["-s".into(), session.into()]);
    }
    cmd.extend(as_flags(pane_env(argv)));
    cmd.push("--".into());
    cmd.extend(pane_argv(argv));
    first_block(&run(&cmd, true)?.stdout)
}

pub fn run_in_own_session(name: &str, window: &str, cwd: &Path, label: &str, argv: &[String]) -> Res<(String, String)> {
    if let Some(session) = session_named(name)? {
        let block = rex_run(&session, cwd, label, argv, true)?;
        return Ok((session, block));
    }
    let mut cmd = vec![rex(), "new".into(), name.into(), "--json".into()];
    cmd.extend(["--window".into(), window.into(), "-c".into()]);
    cmd.push(cwd.display().to_string());
    cmd.extend(as_flags(pane_env(argv)));
    cmd.push("--".into());
    cmd.extend(pane_argv(argv));
    let out = run(&cmd, true)?.stdout;
    let v: Value = match serde_json::from_str(&out) {
        Ok(v) => v,
        Err(e) => return bullpen_core::fail(format!("rex new said what isn't JSON: {e}")),
    };
    let session = v.get("session_id").and_then(Value::as_str);
    let block = v.pointer("/initial_windows/0/block_ids/0").and_then(Value::as_str);
    let (Some(session), Some(block)) = (session, block) else {
        return bullpen_core::fail("rex new said no session or block");
    };
    rename_block(session, block, label)?;
    Ok((session.into(), block.into()))
}

fn session_named(name: &str) -> Res<Option<String>> {
    let p = run(&[rex(), "ls".into(), "--json".into()], false)?;
    let v: Value = serde_json::from_str(&p.stdout).unwrap_or(Value::Null);
    let sessions = v.get("sessions").and_then(Value::as_array);
    let found = sessions
        .into_iter()
        .flatten()
        .find(|x| x.get("label").and_then(Value::as_str) == Some(name));
    Ok(found
        .and_then(|x| x.get("session_id"))
        .and_then(Value::as_str)
        .map(String::from))
}

/// The first of block_ids in what `rex run` or `rex split` printed.
pub fn first_block(out: &str) -> Res<String> {
    let v: Value = match serde_json::from_str(out) {
        Ok(v) => v,
        Err(e) => return bullpen_core::fail(format!("rex said what isn't JSON: {e}")),
    };
    match v.get("block_ids").and_then(|b| b.get(0)) {
        Some(b) => Ok(py_str(b)),
        None => bullpen_core::fail("rex said no block_ids"),
    }
}

pub fn rex_focus(session: &str, block: &str) -> Res<()> {
    run(&rex_argv(session, &["focus"], &[block]), true)?;
    Ok(())
}

/// Have the Rex app show a session (on this window, when given): `rex do session.select`.
/// Focusing a pane changes only its own session, not the session the app is showing.
/// The app is REX_CLIENT's, else the one connected. None if it went, else why not.
pub fn rex_select(session: &str, window: Option<&str>) -> Res<Option<String>> {
    let mut argv = vec![
        rex(),
        "do".into(),
        "session.select".into(),
        format!("session_id={session}"),
    ];
    if let Some(w) = window.filter(|w| !w.is_empty()) {
        argv.push(format!("window_id={w}"));
    }
    let p = run(&argv, false)?;
    if p.ok() {
        return Ok(None);
    }
    let said = bullpen_core::text::squash(if p.stderr.is_empty() { &p.stdout } else { &p.stderr });
    Ok(Some(if said.is_empty() {
        "Rex didn't say why".into()
    } else {
        said
    }))
}

pub fn close_last(session: &str, block: &str) -> Res<()> {
    crate::saves::run_later();
    let _ = std::io::Write::flush(&mut std::io::stdout());
    rex_close(session, block)
}

pub fn rex_close(session: &str, block: &str) -> Res<()> {
    if !block.is_empty() {
        let mut argv = vec![rex(), "block".into(), "close".into(), block.into()];
        if !session.is_empty() {
            argv.extend(["-s".into(), session.into()]);
        }
        run(&argv, false)?;
    }
    Ok(())
}

/// Where a pane is, as find_pane gives it: its window (none for a detached one), its
/// layer (as the view has it; {"kind": "detached"} for a detached one) and its block.
#[derive(Debug, Clone, PartialEq)]
pub struct Where {
    pub window: Option<String>,
    pub layer: Obj,
    pub block: String,
}

impl Where {
    /// The layer's kind ("tiled", "floating", "detached"), "" if it has none.
    pub fn kind(&self) -> &str {
        s(&self.layer, "kind")
    }

    pub fn layer_id(&self) -> String {
        self.layer.get("layer_id").map_or(String::new(), py_str)
    }
}

/// The view's windows, layers and blocks, each with its window ID and layer.
fn placed(view: Option<&Obj>) -> Vec<(String, &Obj, &Obj)> {
    let mut out = Vec::new();
    let windows = view.and_then(|v| v.get("windows")).and_then(Value::as_array);
    for w in windows.into_iter().flatten().filter_map(Value::as_object) {
        let wid = w.get("window_id").map_or(String::new(), py_str);
        let layers = w.get("layers").and_then(Value::as_array);
        for layer in layers.into_iter().flatten().filter_map(Value::as_object) {
            let blocks = layer.get("blocks").and_then(Value::as_array);
            for b in blocks.into_iter().flatten().filter_map(Value::as_object) {
                out.push((wid.clone(), layer, b));
            }
        }
    }
    out
}

fn where_of(wid: String, layer: &Obj, b: &Obj) -> Where {
    let block = b.get("block_id").map_or(String::new(), py_str);
    Where {
        window: Some(wid),
        layer: layer.clone(),
        block,
    }
}

/// Where a placed block is, by ID, else (no ID given) by label.
pub fn find_pane(view: Option<&Obj>, block: &str, label: &str) -> Option<Where> {
    placed(view)
        .into_iter()
        .find(|(_, _, b)| {
            if block.is_empty() {
                is_label(b, label)
            } else {
                b.get("block_id").and_then(Value::as_str) == Some(block)
            }
        })
        .map(|(w, l, b)| where_of(w, l, b))
}

pub fn label_in(view: Option<&Obj>, block: &str) -> Option<String> {
    placed(view)
        .into_iter()
        .find(|(_, _, b)| b.get("block_id").and_then(Value::as_str) == Some(block))
        .and_then(|(_, _, b)| b.get("label").and_then(Value::as_str).map(String::from))
}

pub fn rename_block(session: &str, block: &str, label: &str) -> Res<()> {
    run(&rex_argv(session, &["block", "rename"], &[block, label]), false)?;
    Ok(())
}

/// Where every placed block with this label is.
pub fn find_panes(view: Option<&Obj>, label: &str) -> Vec<Where> {
    placed(view)
        .into_iter()
        .filter(|(_, _, b)| is_label(b, label))
        .map(|(w, l, b)| where_of(w, l, b))
        .collect()
}

/// Set a floating layer's state ("normal", "minimized"); did Rex take it?
pub fn set_layer(session: &str, layer_id: &str, state: &str, focus: bool) -> Res<bool> {
    let mut args = json!({"layer_id": layer_id, "state": state});
    if focus {
        args["focus"] = json!(true);
    }
    Ok(rex_api(session, "session.set_layer_state", &args, false)?.is_some())
}

pub fn coordinator_label(repo: &Repo) -> String {
    format!("bullpen: {}", repo.name())
}

pub fn board_label(repo: &Repo) -> String {
    format!("bullpen: {} board", repo.name())
}

pub fn review_label(t: &Obj) -> String {
    format!("bullpen: {} review", s(t, "id"))
}

/// The JSON a pane's program is, as `rex block call … process` says (its "child"), or
/// None when Rex can't say.
pub fn pane_process(session: &str, block: &str) -> Res<Option<Value>> {
    let p = run(&rex_argv(session, &["block", "call"], &["-b", block, "process"]), false)?;
    if !p.ok() {
        return Ok(None);
    }
    Ok(serde_json::from_str(&p.stdout).ok())
}

const SHELLS: [&str; 12] = [
    "bash", "zsh", "fish", "nu", "sh", "ash", "dash", "ksh", "mksh", "oksh", "pdksh", "yash",
];

pub fn bare_shell(session: &str, block: &str) -> Res<bool> {
    if !pane_process(session, block)?.is_some_and(|p| in_shell(&p)) {
        return Ok(false);
    }
    let p = run(
        &rex_argv(session, &["block", "call"], &["-b", block, "program_resume_records"]),
        false,
    )?;
    let records: Option<Value> = p.ok().then(|| serde_json::from_str(&p.stdout).ok()).flatten();
    Ok(records
        .as_ref()
        .and_then(|r| r.get("records"))
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty))
}

fn in_shell(p: &Value) -> bool {
    let (Some(child), Some(fg)) = (p.get("child"), p.get("foreground")) else {
        return false;
    };
    let shell = ["name", "argv0"].iter().any(|k| {
        let v = child.get(*k).and_then(Value::as_str).unwrap_or("");
        SHELLS.contains(&v.rsplit('/').next().unwrap_or("").trim_start_matches('-'))
    });
    let pid = child.get("pid");
    pid.is_some() && pid == fg.get("pid") && shell
}

pub fn still_running(session: &str, block: &str, label: &str) -> Res<bool> {
    let Some(b) = inspect(session, block)? else {
        return Ok(false);
    };
    if !is_label(&b, label) || !bare_shell(session, block)? {
        return Ok(true);
    }
    rex_close(session, block)?;
    Ok(false)
}

fn inspect(session: &str, block: &str) -> Res<Option<Obj>> {
    Ok(resolve_block(session, block)?.map(|found| found.block))
}

/// The program's own (root) status record in the pane, as Rex keeps it, or None.
pub fn program_status(session: &str, block: &str) -> Res<Option<Obj>> {
    let p = run(
        &rex_argv(session, &["block", "call"], &["-b", block, "program_status"]),
        false,
    )?;
    if !p.ok() {
        return Ok(None);
    }
    let Ok(v) = serde_json::from_str::<Value>(&p.stdout) else {
        return Ok(None);
    };
    let records = v.as_object().and_then(|o| o.get("records")).and_then(Value::as_array);
    Ok(records
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .find(|r| !truthy(r.get("id")))
        .cloned())
}

#[cfg(test)]
#[path = "tests/test_rex.rs"]
mod tests;
