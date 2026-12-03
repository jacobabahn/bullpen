//! The backstop for the chief's news, run by `_wake_check` (wake.rs) beside the
//! coordinators': a line that wakes the chief, still unread a minute after it was logged,
//! with no live waiter (its Stop hook's: a chief made with `chief up --here` in a pane
//! started elsewhere has none) and nothing in its input, has the whole digest typed into
//! the chief's pane, and the chief's cursors moved past it. While a draft or a menu holds
//! it, it waits.

use super::chief_digest::{self as digest, first_wake};
use super::chief_waiter::{has_waiter, lock_path};
use crate::host::Agent;
use crate::news::wake::UNREAD_FOR;
use bullpen_core::json::s;
use bullpen_core::timeutil::{now, seconds_since};
use bullpen_core::Res;

pub fn check() -> Res<bool> {
    if !super::chief::started_here() {
        return Ok(false);
    }
    let Some(rec) = crate::chief::running()? else {
        return Ok(false);
    };
    let read = digest::unread()?;
    let Some(first) = first_wake(&read) else {
        return Ok(false);
    };
    if seconds_since(first, None) < UNREAD_FOR || has_waiter() {
        return Ok(true);
    }
    let agent = Agent::on_rex(s(&rec, "session"), s(&rec, "block"));
    if agent.holds()?.is_some() {
        return Ok(true);
    }
    let Some(_reading) = bullpen_core::lock::try_lock(&lock_path())? else {
        return Ok(true);
    };
    let read = digest::unread()?;
    let Some(said) = digest::digest(&read, now()) else {
        return Ok(false);
    };
    agent.type_message(&said)?;
    digest::moved(&read)?;
    Ok(false)
}
