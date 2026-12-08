//! A working task's running sub-agents as the board shows them (docs/board.md): read with
//! core's keeper (chat/keeper.rs, bullpen web's too) each time the tasks are, from where
//! each transcript was last read. Their count is a badge in the task's age's place, and
//! the selected task has a line each: its role, what it does now and how long it has run.

use super::task::Task;
use bullpen_core::chat::keeper::Keeper;
use bullpen_core::timeutil::Stamp;
use std::path::Path;
use std::time::SystemTime;

/// Give each of the repo's tasks (in state folder `dir`) its running sub-agents.
pub fn fill_agents(keeper: &mut Keeper, dir: &Path, tasks: &mut [Task], now: SystemTime) {
    let dir = dir.display().to_string();
    let mut read = keeper.read(tasks.iter().map(|t| (dir.as_str(), t.obj())), now);
    for t in tasks.iter_mut() {
        t.agents = read.remove(&(dir.clone(), t.id.clone())).unwrap_or_default();
    }
}

/// The text board's badge for `n` sub-agents, in the age's place: "↳2".
pub fn agents_badge(n: usize) -> String {
    format!("↳{n}")
}

/// What a sub-agent does now, as a line under its role says it: "editing model.rs".
pub fn agent_doing(doing: &str) -> String {
    let mut chars = doing.chars();
    chars.next().map_or(String::new(), |c| c.to_lowercase().chain(chars).collect())
}

/// How long a sub-agent started at `at` has run, as a task's age says it: "now", "4m",
/// "2h", "1d"; "" when its start isn't known.
pub fn agent_age(at: &str, now: Stamp) -> String {
    match bullpen_core::timeutil::parse(at) {
        Some(_) => bullpen_core::words::ago_since(at, Some(now)),
        None => String::new(),
    }
}

#[cfg(test)]
#[path = "tests/test_agents.rs"]
mod tests;
