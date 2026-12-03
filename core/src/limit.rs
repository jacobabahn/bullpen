//! The usage limit noted in <state>/limit.json (`{"at", "resets", "text"}`, written by the
//! command line when an agent hits it): whether it is in force now. `start`, the queue
//! and the waiter go by it, and so does bullpen web's Usage limit panel.

use crate::json::{self, s, truthy, Obj};
use crate::timeutil::{seconds_since, Stamp};
use crate::Res;
use serde_json::Value;

/// Seconds a limit with no known reset time holds `start` back.
pub const LIMIT_FORGET: f64 = 5.0 * 3600.0;

/// The limit noted in a file, if it holds at `at`: until its reset, or LIMIT_FORGET.
pub fn limit_in(file: &std::path::Path, at: Option<Stamp>) -> Res<Option<Obj>> {
    let lim = match json::read(file) {
        Ok(Some(Value::Object(o))) => o,
        Ok(_) => return Ok(None),
        Err(e) => return crate::fail(e),
    };
    if lim.is_empty() {
        return Ok(None);
    }
    Ok(holds(&lim, at).then_some(lim))
}

pub fn holds(lim: &Obj, at: Option<Stamp>) -> bool {
    if truthy(lim.get("resets")) {
        seconds_since(s(lim, "resets"), at) < 0.0
    } else {
        seconds_since(s(lim, "at"), at) < LIMIT_FORGET
    }
}

#[cfg(test)]
#[path = "tests/test_limit.rs"]
mod tests;
