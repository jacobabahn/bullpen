//! `chief tell`: the person types to the chief, as `say` types to a coordinator (and the
//! page's composer will). Only the person: a worker's or reviewer's words would read as
//! theirs, and from the chief's own pane it's typed there. While something is
//! half-typed in its input, or it's at a menu, nothing is typed: the chief has no
//! watcher to type it later yet (its news, docs/prd/mission-web.md's M5).

use super::running;
use crate::args::{pos, Arg, Args, Nargs};
use crate::host::{Agent, Hold};
use crate::steer::{self, NOW, OTHERS, QUEUED};
use crate::typing::typing;
use bullpen_core::json::s;
use bullpen_core::{fail, Res};

const TELL: &[Arg] = &[pos("text", Nargs::Some, "what to say"), NOW, QUEUED, OTHERS];

const TO: &str = "the chief";

pub fn cmd_tell(argv: &[String]) -> Res<i32> {
    let a = Args::parse("chief tell", argv, TELL);
    let st = steer::asked(&a)?;
    let text = a.args("text").join(" ");
    if text.trim().is_empty() {
        return fail("tell the chief what? give the words to type");
    }
    if crate::persons::chief_here() {
        return fail("this is the chief's own pane: type it here");
    }
    crate::persons::check_anywhere("typing to the chief as the person", crate::persons::SAY)?;
    let Some(rec) = running()? else {
        return fail("no chief is running: `bullpen chief up` starts one");
    };
    let agent = Agent::on_rex(s(&rec, "session"), s(&rec, "block"));
    if st.queued {
        println!("{}", steer::send_queued(&agent, &text, TO, &st)?);
        return Ok(0);
    }
    if let Some(hold) = agent.holds()? {
        return fail(held(hold));
    }
    typing(|| {
        if let Some(why) = agent.tell(&text)? {
            return fail(format!("couldn't type into the chief's pane: {why}"));
        }
        println!("{}", steer::typed(&agent, &text, "typed", TO, &st));
        Ok(())
    })
}

fn held(hold: Hold) -> String {
    match hold {
        Hold::Draft => {
            "something is half-typed in the chief's input: nothing was typed; try again once it's empty".into()
        }
        Hold::Menu => "the chief is at a menu, where Enter would choose: nothing was typed; answer it first".into(),
    }
}
