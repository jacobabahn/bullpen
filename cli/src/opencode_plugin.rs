//! The plugin bullpen has OpenCode load, in a checkout's `.opencode/plugins/bullpen.js`:
//! OpenCode runs every `.js` there, in its server, with no config naming it. Its hooks
//! are kept as agy_hooks.rs keeps Antigravity's (`Hooks`), each under a name of its own
//! (`NEWS` in a repo's root, `WORKER` in a task's worktree), as one line of JSON in the
//! file (`const HOOKS = {...};`), each with an `idle` command, run at a turn's end with
//! the turn on its stdin (its session, the work it left running, its last reply and how
//! it finished), and a `turn` command, run as a turn starts. An `idle` command that
//! answers `{"decision": "continue", "reason": ...}` has the session go on, once, with
//! that reason as its message. Only a session's own turns run them, not its sub-agents'
//! (docs/opencode.md, Its plugin).

use crate::agy_hooks::Hooks;
use bullpen_core::json::Obj;
use bullpen_core::paths::self_bin;
use bullpen_core::text::shell_join;
use bullpen_core::{fail, Res};
use serde_json::{json, Value};
use std::path::Path;

pub const FILE: &str = ".opencode/plugins/bullpen.js";

const TEMPLATE: &str = include_str!("opencode_plugin.js");
const HOOKS: &str = "const HOOKS = ";
const MARK: &str = "# bullpen's plugin for OpenCode; goes when its hooks do";

pub const OPENCODE: Hooks = Hooks {
    file: FILE,
    dir: ".opencode",
    mark: MARK,
    stop_hook: "opencode",
    read,
    write,
    entry,
};

fn entry(command: &str) -> Value {
    let turn = crate::rex::with_state(&[self_bin().display().to_string(), crate::acp::agy_turn::COMMAND.into()]);
    json!({"idle": command, "turn": format!("{} >/dev/null 2>&1", shell_join(&turn))})
}

pub fn text(hooks: &Obj) -> String {
    TEMPLATE.replacen("__HOOKS__", &serde_json::to_string(hooks).unwrap_or_default(), 1)
}

fn read(path: &Path, name: &str) -> Res<Option<Obj>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return fail(format!("{name} can't be read ({e})")),
    };
    let Some(line) = text.lines().find_map(|l| l.strip_prefix(HOOKS)) else {
        return fail(format!("{name} isn't bullpen's plugin"));
    };
    read_named_text(line.trim_end().trim_end_matches(';'), name)
}

fn read_named_text(json: &str, name: &str) -> Res<Option<Obj>> {
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Object(o)) => Ok(Some(o)),
        _ => fail(format!("{name}'s hooks don't parse")),
    }
}

fn write(path: &Path, hooks: &Obj) -> Res<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("js.tmp");
    std::fs::write(&tmp, text(hooks))?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
#[path = "tests/test_opencode_plugin.rs"]
mod tests;
