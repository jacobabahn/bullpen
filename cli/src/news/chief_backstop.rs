//! The backstop for the chief's news, run by `_wake_check` (wake.rs) beside the
//! coordinators': a line that wakes the chief, still unread a minute after it was logged,
//! with no live waiter (its Stop hook's: a chief made with `chief up --here` in a pane
//! started elsewhere has none) and nothing in its input, has the whole digest typed into
//! the chief's pane, and the chief's cursors moved past it. While a draft or a menu holds
//! it, it waits.

use super::chief_digest::{self as digest, first_wake};
use super::chief_waiter::{has_waiter, lock_path, update_wait, wait_file};
use crate::host::{Agent, Sent};
use crate::news::enter::box_holds_just;
use crate::news::wake::UNREAD_FOR;
use bullpen_core::json::{self, s, Obj};
use bullpen_core::timeutil::{now, seconds_since};
use bullpen_core::Res;
use serde_json::{json, Value};

pub fn check() -> Res<bool> {
    if !super::chief::started_here() {
        return Ok(false);
    }
    let Some(rec) = crate::chief::running()? else {
        return Ok(false);
    };
    let agent = Agent::of(&rec);
    if still_waits_on_enter(&agent)? {
        return Ok(true);
    }
    let read = digest::unread()?;
    let Some(first) = first_wake(&read) else {
        return Ok(false);
    };
    if seconds_since(first, None) < UNREAD_FOR || has_waiter() {
        return Ok(true);
    }
    if agent.holds()?.is_some() {
        return Ok(true);
    }
    let Some(_reading) = bullpen_core::lock::try_lock(&lock_path())? else {
        return Ok(true);
    };
    let read = digest::unread()?;
    let Some(mut said) = digest::digest(&read, now()) else {
        return Ok(false);
    };
    let guide = crate::chief::guide::change();
    if let Some(g) = &guide {
        said = format!("{said}\n{}", g.said);
    }
    let sent = agent.type_message(&said)?;
    guide.iter().for_each(crate::chief::guide::given);
    if let Sent::NotEntered(_) = sent {
        let ends = digest::ends(&read);
        update_wait(|w| {
            w.insert(UNENTERED.into(), json!({"said": said, "ends": ends}));
        })?;
        return Ok(true);
    }
    digest::moved(&read)?;
    Ok(false)
}

const UNENTERED: &str = "unentered";

fn still_waits_on_enter(agent: &Agent) -> Res<bool> {
    let w = wait_file();
    let Some(Value::Object(typed)) = w.get(UNENTERED) else {
        return Ok(false);
    };
    let said = s(typed, "said");
    if agent.typed_in_box()?.is_some_and(|t| box_holds_just(&t, said)) && agent.enter().is_err() {
        return Ok(true);
    }
    let ends: Obj = json::obj(typed, "ends").clone();
    digest::move_forward(&ends)?;
    forget()?;
    Ok(false)
}

pub fn forget() -> Res<()> {
    update_wait(|w| {
        w.remove(UNENTERED);
    })
}
