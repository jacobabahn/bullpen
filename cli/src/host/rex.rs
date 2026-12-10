//! Rex as a host: an agent is a pane (a block, in a session), started where its placement
//! puts it (`panes/`). What it's doing and asking is read off its screen and Rex's
//! status record of its program (`screen/`); messages are typed into it. Rex's own
//! commands are `crate::rex`'s. Rex says an Antigravity agent works as long as a command of
//! its own runs in the background, its wait for news too, so its turn and its state are its
//! screen's while Rex says that (`agy_turn`). An OpenCode agent is stopped by an Escape and,
//! once its screen says that armed its interrupt (or `ARMING` on), another: two pressed at once
//! interrupt nothing (docs/opencode.md, Reading its screen).

use super::steer::{Ask, Now};
use super::{Agent, Hold, Host, Running, Sent, State, Turn, SETTLE};
use crate::rex;
use crate::screen::agy_turn::{self, Doing as AgyDoing};
use crate::screen::prompt::{read_prompt, read_prompt_on_screen, Prompt};
use crate::screen::queue::{in_shell_mode, whole_input_box};
use crate::screen::spinner::{spinner_in, Doing, Spinner};
use crate::screen::{agy, compacting_in, opencode, screen_state, shell_running, FOOTER_LINES, STATE_LINES};
use bullpen_core::json::{py_str, truthy, Obj};
use bullpen_core::task::AgentKind;
use bullpen_core::timeutil::{iso_now, seconds_since};
use bullpen_core::{fail, Repo, Res};
use std::time::{Duration, Instant};

/// How long a menu may take to show an arrow that was pressed.
const MOVES: Duration = Duration::from_millis(1500);
const ARMING: Duration = Duration::from_secs(2);

pub struct Rex;

pub static REX: Rex = Rex;

const SHELL_MODE: &str = "its input box is in shell mode, where a message would run as a command";

/// A record's value as text: "" when it's falsy.
fn text_of(r: &Obj, key: &str) -> String {
    r.get(key).filter(|v| truthy(Some(v))).map_or(String::new(), py_str)
}

/// A state with no kind, message or age.
fn bare(state: &'static str) -> State {
    State {
        state,
        kind: String::new(),
        msg: String::new(),
        age: None,
    }
}

/// Does Rex's record of a pane's program say it's Claude Code?
pub fn is_claude(r: &Obj) -> bool {
    let app = match text_of(r, "effective_app") {
        app if app.is_empty() => text_of(r, "app"),
        app => app,
    };
    app == "claude-code"
}

/// A turn, by a record that says working and the screen. The record says that too once the
/// turn is over and something of its own runs on in the background: "1 shell still running"
/// is its message then, or the screen's line says it waits for an agent.
fn turn_of(r: &Obj, screen: &str) -> Turn {
    let msg = text_of(r, "msg");
    let left = msg.starts_with(|c: char| c.is_ascii_digit()) && msg.ends_with(" still running");
    let (secs, line, doing) = match spinner_in(screen) {
        Some(Spinner::Running { secs, doing }) => (secs, true, doing),
        Some(Spinner::Waiting) => return Turn::Idle,
        None if left => return Turn::Idle,
        None => (None, false, None),
    };
    let compacting = compacting_in(&msg, "");
    Turn::Runs(Running {
        secs,
        line,
        doing: if compacting { Some(Doing::Compacting) } else { doing },
        tool: (!msg.is_empty() && !left && !compacting).then(|| (msg, text_of(r, "updated_at"))),
    })
}

fn box_screen(a: &Agent) -> Res<String> {
    match a.kind {
        AgentKind::Agy => rex::capture_vt_enough(&a.within, &a.id, agy::on_screen),
        AgentKind::OpenCode => rex::capture_vt_enough(&a.within, &a.id, opencode::on_screen),
        AgentKind::Claude => rex::capture_vt_enough(&a.within, &a.id, whole_input_box),
    }
}

fn tail(a: &Agent, enough: impl Fn(&str) -> bool) -> Res<String> {
    match a.kind {
        AgentKind::Agy => rex::screen_enough(&a.within, &a.id, agy::on_screen),
        AgentKind::OpenCode => rex::screen_enough(&a.within, &a.id, opencode::on_screen),
        AgentKind::Claude => rex::screen_enough(&a.within, &a.id, enough),
    }
}

fn agy_turn(screen: &str) -> Turn {
    let doing = agy_turn::doing(screen);
    let tool = match &doing {
        Some(AgyDoing::Step(step)) => Some((step.clone(), iso_now())),
        _ => None,
    };
    match agy_turn::runs(screen) {
        Some(false) => Turn::Idle,
        None => Turn::Unknown,
        Some(true) => Turn::Runs(Running {
            secs: None,
            line: false,
            doing: (doing == Some(AgyDoing::Thinking)).then_some(Doing::Thinking),
            tool,
        }),
    }
}

/// What its screen shows it doing.
fn state_in(a: &Agent, text: &str) -> Option<&'static str> {
    match a.kind {
        AgentKind::Agy => agy::state(text),
        AgentKind::OpenCode => opencode::state(text),
        AgentKind::Claude => screen_state(text),
    }
}

impl Rex {
    /// Tab to an OpenCode question's Submit, once its screen shows it there.
    fn to_submit(&self, a: &Agent) -> Res<()> {
        if let Some(why) = rex::press(&a.within, &a.id, &["tab".into()])? {
            return fail(format!("not answered: {why}"));
        }
        let from = Instant::now();
        loop {
            let screen = box_screen(a)?;
            if opencode::shows_menu(&screen) && opencode::read_menu(&screen).is_none() {
                return Ok(());
            }
            if from.elapsed() >= MOVES {
                return fail("not answered: its pane doesn't show the question's Submit");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

fn sorted(keys: &[String]) -> Vec<String> {
    let mut keys = keys.to_vec();
    keys.sort();
    keys
}

impl Host for Rex {
    fn name(&self) -> &'static str {
        "rex"
    }

    fn start(
        &self,
        repo: &Repo,
        t: &Obj,
        within: &str,
        label: &str,
        argv: &[String],
        role: &str,
    ) -> Res<(Agent, &'static str)> {
        let held = crate::opencode_prompt::held(argv);
        let (block, at) = crate::panes::place(repo, t, within, label, argv, role, true, false)?;
        crate::opencode_prompt::send(held, within, &block)?;
        Ok((Agent::on_rex(within, &block), at))
    }

    fn alive(&self, a: &Agent) -> Res<bool> {
        rex::alive(&a.within, &a.id)
    }

    fn tell(&self, a: &Agent, msg: &str) -> Res<Option<String>> {
        if in_shell_mode(&box_screen(a)?) {
            return Ok(Some(SHELL_MODE.into()));
        }
        rex::type_into(&a.within, &a.id, msg)
    }

    fn send_now(&self, a: &Agent, ask: &Ask) -> Res<Now> {
        super::steer::send_now(a, ask)
    }

    fn type_message(&self, a: &Agent, msg: &str) -> Res<Sent> {
        if in_shell_mode(&box_screen(a)?) {
            return fail(SHELL_MODE);
        }
        match rex::submit(&a.within, &a.id, msg)? {
            rex::Typing::Entered => Ok(Sent::Entered),
            rex::Typing::NotTyped(why) => fail(format!("couldn't type into its pane: {why}")),
            rex::Typing::NotEntered(why) => Ok(Sent::NotEntered(why)),
        }
    }

    fn typed_in_box(&self, a: &Agent) -> Res<Option<String>> {
        let screen = box_screen(a)?;
        Ok(match a.kind {
            AgentKind::Agy => agy::typed_in(&screen),
            AgentKind::OpenCode => opencode::typed_in(&screen),
            AgentKind::Claude if in_shell_mode(&screen) => None,
            AgentKind::Claude => crate::news::typed_in(&screen),
        })
    }

    fn enter(&self, a: &Agent) -> Res<()> {
        match rex::press(&a.within, &a.id, &["enter".into()])? {
            Some(why) => fail(format!("Enter wasn't pressed: {why}")),
            None => Ok(()),
        }
    }

    fn interrupt(&self, a: &Agent) -> Res<()> {
        let escape = || match rex::press(&a.within, &a.id, &["escape".into()])? {
            Some(why) => fail(format!("Escape wasn't pressed: {why}")),
            None => Ok(()),
        };
        escape()?;
        if a.kind != AgentKind::OpenCode {
            return Ok(());
        }
        let from = Instant::now();
        while from.elapsed() < ARMING && !opencode::interrupt_armed(&box_screen(a)?) {
            std::thread::sleep(Duration::from_millis(50));
        }
        escape()
    }

    fn read(&self, a: &Agent) -> Res<String> {
        rex::screen(&a.within, &a.id)
    }

    fn read_end(&self, a: &Agent, n: i64, colour: bool) -> Res<Vec<String>> {
        rex::screen_end(&a.within, &a.id, n, colour)
    }

    /// The pane's own program: every process in the pane is under it.
    fn pid(&self, a: &Agent) -> Res<Option<i64>> {
        let p = rex::pane_process(&a.within, &a.id)?;
        Ok(p.and_then(|p| p.get("child")?.get("pid")?.as_i64()))
    }

    fn status(&self, a: &Agent) -> Res<Option<Obj>> {
        rex::program_status(&a.within, &a.id)
    }

    /// By its status record, else its screen.
    fn state(&self, a: &Agent) -> Res<Option<State>> {
        if !self.alive(a)? {
            return Ok(Some(bare("gone")));
        }
        let mut st = match self.status(a)?.filter(|r| !r.is_empty()) {
            Some(r) => {
                let age = truthy(r.get("updated_at")).then(|| seconds_since(&text_of(&r, "updated_at"), None));
                let state = match text_of(&r, "state").as_str() {
                    "working" => "working",
                    "blocked" => "blocked",
                    "error" => "error",
                    _ => "idle",
                };
                if state != "working" && age.is_some_and(|a| a < SETTLE) {
                    // its event may still be on the way (the watcher holds an end of turn back).
                    // Not working: the watcher forwards that at once, and a busy agent's record
                    // is new every few seconds, as its message changes.
                    return Ok(None);
                }
                State {
                    state,
                    kind: text_of(&r, "kind"),
                    msg: text_of(&r, "msg"),
                    age,
                }
            }
            None => match state_in(a, &tail(a, |t| rex::has_filled_lines(t, STATE_LINES))?) {
                Some(state) => bare(state),
                None => return Ok(None),
            },
        };
        if a.kind == AgentKind::Agy && st.state == "working" && agy_turn::runs(&tail(a, |_| true)?) == Some(false) {
            st.state = "idle";
        }
        if st.state == "idle" && self.shell_running(a)? {
            st.state = "shell";
        }
        Ok(Some(st))
    }

    /// Claude Code's status record says only that it's working, so this goes by its
    /// message, else its spinner line: "✽ Compacting conversation…" (or the PreCompact
    /// hooks it runs first).
    fn compacting(&self, a: &Agent, msg: &str) -> Res<bool> {
        if compacting_in(msg, "") {
            return Ok(true);
        }
        Ok(compacting_in("", &tail(a, |t| rex::has_filled_lines(t, STATE_LINES))?))
    }

    fn shell_running(&self, a: &Agent) -> Res<bool> {
        let text = tail(a, |t| t.lines().count() >= FOOTER_LINES)?;
        Ok(match a.kind {
            AgentKind::Agy => agy::task_running(&text),
            AgentKind::OpenCode => opencode::shell_running(&text),
            AgentKind::Claude => shell_running(&text),
        })
    }

    fn question(&self, a: &Agent) -> Res<Option<Prompt>> {
        match a.kind {
            AgentKind::Agy => return Ok(agy::read_menu(&tail(a, |_| true)?)),
            AgentKind::OpenCode => return Ok(opencode::read_menu(&box_screen(a)?)),
            AgentKind::Claude => {}
        }
        if let Some(screen) = rex::read_screen(&a.within, &a.id, rex::Format::Text)? {
            if let Some(found) = read_prompt_on_screen(&screen) {
                return Ok(found);
            }
        }
        Ok(read_prompt(&self.read(a)?))
    }

    /// Press the option's key, as the person would in its pane.
    fn answer(&self, a: &Agent, key: &str) -> Res<()> {
        rex::rex_send(&a.within, &a.id, key)
    }

    /// Move to it with the arrows, and press Enter once its screen says it's there.
    fn choose(&self, a: &Agent, prompt: &Prompt, option: usize) -> Res<()> {
        let at = prompt.chosen.unwrap_or(0);
        let key = match (a.kind, option > at) {
            (AgentKind::OpenCode, true) => "right",
            (AgentKind::OpenCode, false) => "left",
            (_, true) => "down",
            (_, false) => "up",
        };
        for _ in 0..option.abs_diff(at) {
            if let Some(why) = rex::press(&a.within, &a.id, &[key.into()])? {
                return fail(format!("not answered: {why}"));
            }
        }
        let from = Instant::now();
        loop {
            match self.question(a)? {
                Some(p) if p.id == prompt.id && p.chosen == Some(option) => break,
                _ if from.elapsed() >= MOVES => {
                    return fail("not answered: its pane doesn't show that option as the one chosen")
                }
                _ => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        match rex::press(&a.within, &a.id, &["enter".into()])? {
            Some(why) => fail(format!("not answered: {why}")),
            None => Ok(()),
        }
    }

    fn check(&self, a: &Agent, prompt: &Prompt, keys: &[String]) -> Res<()> {
        let now = prompt.checked.clone().unwrap_or_default();
        for (key, _) in &prompt.options {
            if keys.contains(key) == now.contains(key) {
                continue;
            }
            if let Some(why) = rex::press(&a.within, &a.id, std::slice::from_ref(key))? {
                return fail(format!("not answered: {why}"));
            }
        }
        let want = sorted(keys);
        let from = Instant::now();
        loop {
            match self.question(a)? {
                Some(p) if p.id == prompt.id && p.checked.as_ref().is_some_and(|c| sorted(c) == want) => break,
                _ if from.elapsed() >= MOVES => {
                    return fail("not answered: its pane doesn't show those options, and no others, as chosen")
                }
                _ => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        if a.kind == AgentKind::OpenCode {
            self.to_submit(a)?;
        }
        match rex::press(&a.within, &a.id, &["enter".into()])? {
            Some(why) => fail(format!("not answered: {why}")),
            None => Ok(()),
        }
    }

    fn holds(&self, a: &Agent) -> Res<Option<Hold>> {
        let screen = box_screen(a)?;
        Ok(match a.kind {
            AgentKind::Agy if agy::shows_menu(&screen) => Some(Hold::Menu),
            AgentKind::Agy => agy::has_draft(&screen).then_some(Hold::Draft),
            AgentKind::OpenCode if opencode::shows_menu(&screen) => Some(Hold::Menu),
            AgentKind::OpenCode => opencode::has_draft(&screen).then_some(Hold::Draft),
            AgentKind::Claude => crate::news::draft_in(&screen).then_some(Hold::Draft),
        })
    }

    /// Off its screen, which isn't read while its status record says it's working, blocked
    /// or failed; with no record, its screen says that too. Fails when Rex can't say.
    fn suggestion(&self, a: &Agent) -> Res<Option<String>> {
        if !self.alive(a)? {
            return match rex::answers()? && !self.alive(a)? {
                true => Ok(None), // gone
                false => fail("Rex didn't answer"),
            };
        }
        let idle = match self.status(a)?.filter(|r| !r.is_empty()) {
            Some(r) => !matches!(text_of(&r, "state").as_str(), "working" | "blocked" | "error"),
            None => state_in(a, &self.read_end(a, 40, false)?.join("\n")) == Some("idle"),
        };
        if !idle || a.kind != AgentKind::Claude {
            return Ok(None);
        }
        Ok(crate::news::suggestion_in(&self.read_end(a, 40, true)?.join("\n")))
    }

    /// Its status record says whether (and is gone with its program, or its pane: a pane that
    /// is gone works in no turn); the screen is read only while that says working, for the rest.
    fn turn(&self, a: &Agent) -> Res<Turn> {
        let Some(r) = self.status(a)? else {
            let gone = !self.alive(a)? && rex::answers()? && !self.alive(a)?;
            return Ok(if gone { Turn::Idle } else { Turn::Unknown });
        };
        match text_of(&r, "state").as_str() {
            "working" if a.kind == AgentKind::Agy => Ok(agy_turn(&tail(a, |_| true)?)),
            "working" if !is_claude(&r) => Ok(Turn::Runs(Running::default())),
            "working" => Ok(turn_of(&r, &self.read_end(a, 60, false)?.join("\n"))),
            "idle" | "done" | "error" => Ok(Turn::Idle), // error: its turn failed
            _ => Ok(Turn::Unknown),
        }
    }

    fn show(&self, repo: &Repo, a: &Agent) -> Res<()> {
        crate::panes::show(repo, &a.within, &a.id)
    }

    fn hide(&self, repo: &Repo, a: &Agent) -> Res<bool> {
        crate::panes::hide(repo, &a.within, &a.id)
    }

    fn close(&self, a: &Agent, last: bool) -> Res<()> {
        if last {
            rex::close_last(&a.within, &a.id)
        } else {
            rex::rex_close(&a.within, &a.id)
        }
    }

    /// Nothing: a pane's label is how bullpen finds it again after a Rex restart, so it
    /// keeps its own.
    fn set_title(&self, _a: &Agent, _title: &str) -> Res<()> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/test_rex.rs"]
mod tests;
