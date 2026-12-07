//! Running a command on a session's host (`exec_on_session`): through Lua's
//! `rex.exec.session` (Rex 1.0.2, by `rex do -e`), which runs it in a hidden terminal of
//! the session, else here, where bullpen and Rex's server both run. bullpen's own git and
//! tests never go through it: they run where the worktree is, which is here, and through
//! Rex they would only be slower (docs/rex.md, Running a command for a pane). Its output
//! is what a terminal showed, stdout and stderr as one.

use super::{features, rex_argv};
use bullpen_core::fail::Res;
use bullpen_core::proc::run_with;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    pub ok: bool,
    pub code: i64,
    pub output: String,
}

const SESSION_EXEC: &str = "local a = rex.args\n\
    local r, err = rex.exec.session(a.argv, { cwd = a.cwd, timeout = a.timeout })\n\
    if not r then error(err) end\n\
    return { ok = r.ok, code = r.code, output = r.output }";

pub fn exec_on_session(session: &str, argv: &[String], cwd: &Path, timeout: u64) -> Res<Ran> {
    match features::session_exec() {
        true => through_rex(session, argv, cwd, timeout),
        false => here(argv, cwd),
    }
}

fn through_rex(session: &str, argv: &[String], cwd: &Path, timeout: u64) -> Res<Ran> {
    let args = json!({"argv": argv, "cwd": cwd.display().to_string(), "timeout": timeout});
    let args = bullpen_core::json::dumps_line(&args);
    let p = run(&rex_argv(
        session,
        &["do"],
        &["-e", SESSION_EXEC, "--args", &args, "--json"],
    ))?;
    if !p.ok() {
        let said = if p.stderr.is_empty() { &p.stdout } else { &p.stderr };
        return bullpen_core::fail(format!("rex couldn't run it: {}", bullpen_core::text::strip(said)));
    }
    match serde_json::from_str::<Value>(&p.stdout) {
        Ok(v) => Ok(ran_guess102(&v)),
        Err(e) => bullpen_core::fail(format!("rex do said what isn't JSON: {e}")),
    }
}

fn run(argv: &[String]) -> Res<bullpen_core::proc::Done> {
    run_with(argv, None, None, false)
}

pub fn ran_guess102(v: &Value) -> Ran {
    Ran {
        ok: v.get("ok").and_then(Value::as_bool).unwrap_or(false),
        code: v.get("code").and_then(Value::as_i64).unwrap_or(-1),
        output: v.get("output").and_then(Value::as_str).unwrap_or("").to_string(),
    }
}

fn here(argv: &[String], cwd: &Path) -> Res<Ran> {
    let p = run_with(argv, Some(cwd), None, false)?;
    Ok(Ran {
        ok: p.ok(),
        code: p.code as i64,
        output: format!("{}{}", p.stdout, p.stderr),
    })
}

#[cfg(test)]
#[path = "tests/test_exec.rs"]
mod tests;
