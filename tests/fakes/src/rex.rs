//! The tests' fake Rex. It logs each call to rex.log in $FAKE_DIR, keeps its blocks,
//! layers and windows in reg.json there (blocks: {id: {label, layer, window}}; layers:
//! {id: state}; windows: [id]; labels: {window: label}; session; sessions: the ones
//! `new` made, [{session_id, label}], which `ls --json` lists; made: {session_id: [window]},
//! the windows of those, all `session.view -s` shows of one), with a file in alive/
//! for each block that's open, and answers from the files the tests put there.
//!
//! The files:
//!
//!   send_fails_<block>      `send` and `send-key` to it fail
//!   key_fails_<block>       `send-key` to it fails (a `send` still types)
//!   send_waits_<block>      the next `send` to it takes this file as `sending_<block>`,
//!                           and goes on once the test removes that (two deliveries at once)
//!   kills_tree_<block>      closing it kills the tree of the command that closed it
//!   screen_<block>, screen  what `capture` shows (one pane's, else every pane's)
//!   on_<key>_<block>        what its screen is once `send-key` pressed that key (a file taken then)
//!   pid_<block>, prog_<block>  the process, and program, a pane runs (`process`)
//!   shell_<block>           the pane is in its login shell, as Rex brings back a pane
//!                           whose program it didn't resume (`process`)
//!   resume_<block>.json     the records `program_resume_records` gives (else none)
//!   status_<block>.json     the record `program_status` gives (else an older Rex)
//!   server_down, server_version, reload_fails, actions.json, focused
//!   select_fails            `do session.select` fails (no app to show a session)
//!   split_fails             `split` fails
//!   lost_<block>            `block inspect --json` can't find it (else it finds a live
//!                           block, and the pane the command runs in, REX_BLOCK)
//!   rex_1_0_2               it is Rex 1.0.2: `send --help` lists `--submit`, which pastes
//!                           and presses Enter as one (`on_enter_<block>` as `send-key`
//!                           enter would); `block call format` with an `area` gives the
//!                           live screen (`live_<block>`, else the screen's last LIVE_ROWS
//!                           lines); and `do -e` with Lua's `rex.exec.session` runs its
//!                           `argv` here, in `cwd`. Without it `--submit` is an unknown flag,
//!                           and `format` ignores `area`, as 1.0.1 does
//!   submit_refused          the server refuses `--submit`, as one older than the CLI would
//!   codex_tui_<block>       the pane runs Codex's composer (`screen_<block>` drawn from it):
//!                           `send` adds to its draft (`codex_draft_<block>`, what it shows in
//!                           `codex_shown_<block>`: a paste of more than 1000 characters as
//!                           `[Pasted Content N chars]`, and with `codex_burst_<block>` its
//!                           first 2 characters typed before Codex saw a paste); Enter sends the
//!                           draft (a JSON line in `codex_sent_<block>`) and empties the composer,
//!                           but an Enter within `codex_enter_window_<block>` ms of a `send` is a
//!                           line break in the draft, as Codex takes one in a paste's burst; with
//!                           `codex_enter_lost_<block>` Enter does nothing at all
//!
//! A `send` of text that starts with `-` fails without `--` before it, as Rex's own does.
//! A `--help` goes to help.log, not rex.log: it asks the CLI, not the server.
//!
//! It stops early (exit 1, reg.json left as it was) where the Python it replaces raised.

use std::path::PathBuf;
use std::process::Command;

use bullpen_fakes::{
    append, broke, dumps, exit_code, exit_msg, fake_dir, finish, loads, print, read_json, read_text, truthy, Fail, Res,
};
use serde_json::{json, Map, Value};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    finish(run(&a))
}

fn run(a: &[String]) -> Res<()> {
    let d = fake_dir()?;
    if a.iter().take_while(|x| *x != "--").any(|x| x == "--help") {
        return help(&d, a);
    }
    append(&d.join("rex.log"), &dumps(&json!(a)))?;
    if a.first().is_some_and(|c| c == "send") {
        wait_while_held(&d, opt(a, "-b")?)?;
    }
    let alive = d.join("alive");
    if !alive.is_dir() {
        std::fs::create_dir(&alive)
            .or_else(|e| if alive.is_dir() { Ok(()) } else { Err(e) })
            .map_err(io)?;
    }
    let reg = d.join("reg.json");
    let r = if reg.exists() {
        read_json(&reg)?
    } else {
        json!({"blocks": {}, "layers": {}, "windows": []})
    };
    let mut rex = Rex { d, alive, reg, r };
    rex.answer(a)?;
    rex.save()
}

const LIVE_ROWS: usize = 24;

fn help(d: &std::path::Path, a: &[String]) -> Res<()> {
    append(&d.join("help.log"), &dumps(&json!(a)))?;
    if a.first().is_some_and(|c| c == "send") {
        let submit = d.join("rex_1_0_2").exists();
        let flag = if submit {
            "      --submit           paste TEXT, then press Enter\n"
        } else {
            ""
        };
        print(&format!(
            "Usage:\n  rex send [TEXT] [flags]\n\nOptions:\n  -b, --block BLOCK      send to block BLOCK\n{flag}"
        ));
    }
    Ok(())
}

fn wait_while_held(d: &std::path::Path, block: &str) -> Res<()> {
    let sending = d.join(format!("sending_{block}"));
    if std::fs::rename(d.join(format!("send_waits_{block}")), &sending).is_err() {
        return Ok(());
    }
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while sending.exists() {
        if std::time::Instant::now() > until {
            return Err(broke("sending_<block> was never removed"));
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Ok(())
}

struct Rex {
    d: PathBuf,
    alive: PathBuf,
    reg: PathBuf,
    r: Value,
}

fn io(e: std::io::Error) -> bullpen_fakes::Fail {
    broke(&e.to_string())
}

/// a[a.index(flag) + 1]
fn opt<'a>(a: &'a [String], flag: &str) -> Res<&'a str> {
    let i = a
        .iter()
        .position(|x| x == flag)
        .ok_or_else(|| broke(&format!("no {flag}")))?;
    a.get(i + 1)
        .map(String::as_str)
        .ok_or_else(|| broke(&format!("nothing after {flag}")))
}

fn arg(a: &[String], i: usize) -> Res<&str> {
    a.get(i).map(String::as_str).ok_or_else(|| broke("too few arguments"))
}

/// v[k], where v must be an object that has k.
fn idx<'a>(v: &'a Value, k: &str) -> Res<&'a Value> {
    v.as_object()
        .and_then(|m| m.get(k))
        .ok_or_else(|| broke(&format!("no {k:?}")))
}

fn idx_mut<'a>(v: &'a mut Value, k: &str) -> Res<&'a mut Value> {
    v.as_object_mut()
        .and_then(|m| m.get_mut(k))
        .ok_or_else(|| broke(&format!("no {k:?}")))
}

fn obj(v: &mut Value) -> Res<&mut Map<String, Value>> {
    v.as_object_mut().ok_or_else(|| broke("not an object"))
}

/// A JSON value used as a key: it must be a string.
fn key(v: &Value) -> Res<&str> {
    v.as_str().ok_or_else(|| broke(&format!("{v} isn't a string")))
}

impl Rex {
    fn save(&self) -> Res<()> {
        std::fs::write(&self.reg, dumps(&self.r)).map_err(io)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.d.join(name)
    }

    fn is_alive(&self, b: &str) -> bool {
        self.alive.join(b).exists()
    }

    fn blocks(&self) -> Res<&Map<String, Value>> {
        idx(&self.r, "blocks")?
            .as_object()
            .ok_or_else(|| broke("blocks isn't an object"))
    }

    fn blocks_mut(&mut self) -> Res<&mut Map<String, Value>> {
        obj(idx_mut(&mut self.r, "blocks")?)
    }

    fn block_mut(&mut self, b: &Value) -> Res<&mut Map<String, Value>> {
        let b = key(b)?.to_string();
        obj(self
            .blocks_mut()?
            .get_mut(&b)
            .ok_or_else(|| broke(&format!("no block {b}")))?)
    }

    fn layers_mut(&mut self) -> Res<&mut Map<String, Value>> {
        obj(idx_mut(&mut self.r, "layers")?)
    }

    fn windows(&self) -> Res<&Vec<Value>> {
        idx(&self.r, "windows")?
            .as_array()
            .ok_or_else(|| broke("windows isn't a list"))
    }

    fn windows_mut(&mut self) -> Res<&mut Vec<Value>> {
        idx_mut(&mut self.r, "windows")?
            .as_array_mut()
            .ok_or_else(|| broke("windows isn't a list"))
    }

    fn new_block(&mut self, label: Value, layer: Value, window: Value) -> Res<String> {
        let b = format!("blk{}", self.blocks()?.len() + 1);
        std::fs::write(self.alive.join(&b), "").map_err(io)?;
        self.blocks_mut()?
            .insert(b.clone(), json!({"label": label, "layer": layer, "window": window}));
        Ok(b)
    }

    fn new_window(&mut self) -> Res<String> {
        let w = format!("w{}", self.windows()?.len() + 1);
        self.windows_mut()?.push(json!(w));
        Ok(w)
    }

    fn made_windows(&self, sid: &Value) -> Option<Vec<Value>> {
        let made = self.r.get("made")?.get(sid.as_str()?)?;
        made.as_array().cloned()
    }

    fn made_mut(&mut self) -> Res<&mut Map<String, Value>> {
        obj(obj(&mut self.r)?.entry("made").or_insert(json!({})))
    }

    fn add_to_made(&mut self, sid: &str, w: &str) -> Res<()> {
        if let Some(Value::Array(ws)) = self.made_mut()?.get_mut(sid) {
            ws.push(json!(w));
        }
        Ok(())
    }

    fn new_layer(&mut self) -> Res<String> {
        let lid = format!("lyr{}", self.layers_mut()?.len() + 1);
        self.layers_mut()?.insert(lid.clone(), json!("normal"));
        Ok(lid)
    }

    fn answer(&mut self, a: &[String]) -> Res<()> {
        let first = arg(a, 0)?;
        let two = |x: &str, y: &str| a.len() >= 2 && a[0] == x && a[1] == y;
        if (first == "send" || first == "send-key") && self.file(&format!("send_fails_{}", opt(a, "-b")?)).exists() {
            return Err(exit_msg("rex: couldn't send to the block")); // what the tests make a pane refuse
        }
        if first == "send" && a[a.len() - 1].starts_with('-') && a[a.len().saturating_sub(2)] != "--" {
            let msg = format!("Error: unknown shorthand flag: ' ' in {}", a[a.len() - 1]);
            return Err(bullpen_fakes::Fail {
                code: 2,
                msg: Some(msg),
            });
        }
        if first == "send" {
            let b = opt(a, "-b")?;
            if self.file(&format!("codex_composer_{b}")).exists() {
                std::fs::write(
                    self.file(&format!("screen_{b}")),
                    format!("────\n› {}\n────\n", a.last().unwrap()),
                )
                .map_err(io)?;
            }
        }
        if first == "send" && self.file(&format!("codex_tui_{}", opt(a, "-b")?)).exists() {
            let b = opt(a, "-b")?;
            return self.codex_paste(b, a.last().map(String::as_str).unwrap_or(""));
        }
        if first == "send-key" && a.last().map(String::as_str) == Some("enter") {
            let b = opt(a, "-b")?;
            if self.file(&format!("codex_tui_{b}")).exists() && !self.file(&format!("key_fails_{b}")).exists() {
                return self.codex_enter(b);
            }
        }
        if first == "send" && a.iter().any(|x| x == "--submit") {
            return self.submit(opt(a, "-b")?);
        }
        if first == "send-key" {
            let b = opt(a, "-b")?;
            if self.file(&format!("key_fails_{b}")).exists() {
                return Err(exit_msg("rex: couldn't press a key in the block"));
            }
            let key = a.last().map(String::as_str).unwrap_or("");
            let on = self.file(&format!("on_{key}_{b}"));
            if on.exists() {
                std::fs::rename(&on, self.file(&format!("screen_{b}"))).map_err(io)?;
            }
        }
        if first == "run" {
            let label = label(a)?;
            let w = self.new_window()?;
            if a.iter().any(|x| x == "-s") {
                let s = opt(a, "-s")?.to_string();
                self.add_to_made(&s, &w)?;
            }
            let b = self.new_block(label, Value::Null, json!(w))?;
            print(&dumps(
                &json!({"window_id": idx(&self.blocks()?[&b], "window")?, "block_ids": [b]}),
            ));
        } else if first == "new" {
            // a session of its own: its label is kept (sessions), its first pane a block
            let label = arg(a, 1)?.to_string();
            let sid = format!("session:{label}");
            let w = self.new_window()?;
            let b = self.new_block(Value::Null, Value::Null, json!(w))?;
            let sessions = obj(&mut self.r)?.entry("sessions").or_insert(json!([]));
            sessions
                .as_array_mut()
                .ok_or_else(|| broke("sessions isn't a list"))?
                .push(json!({"session_id": sid, "label": label}));
            self.made_mut()?.insert(sid.clone(), json!([w]));
            print(&dumps(
                &json!({"session_id": sid, "initial_windows": [{"window_id": w, "block_ids": [b]}]}),
            ));
        } else if first == "ls" {
            let sessions = self.r.get("sessions").cloned().unwrap_or(json!([]));
            print(&dumps(&json!({"sessions": sessions})));
        } else if first == "split" && self.file("split_fails").exists() {
            return Err(exit_msg("rex: couldn't split the block"));
        } else if first == "split" {
            let anchor = if a.iter().any(|x| x == "-b") {
                self.blocks()?.get(opt(a, "-b")?).cloned()
            } else {
                None
            };
            let label = label(a)?;
            let window = match anchor {
                Some(anchor) if truthy(&anchor) => idx(&anchor, "window")?.clone(),
                _ => json!(self.new_window()?),
            };
            let b = self.new_block(label, Value::Null, window)?;
            print(&dumps(&json!({"block_ids": [b]})));
        } else if two("block", "inspect") && a.iter().any(|x| x == "--json") {
            self.inspect(arg(a, 2)?)?;
        } else if two("block", "inspect") {
            return Err(exit_code(if self.is_alive(arg(a, 2)?) { 0 } else { 1 }));
        } else if two("block", "close") {
            let b = arg(a, 2)?;
            let _ = std::fs::remove_file(self.alive.join(b));
            if self.file(&format!("kills_tree_{b}")).exists() {
                self.kill_tree()?;
            }
        } else if two("block", "rename") {
            let (b, label) = (arg(a, a.len() - 2)?.to_string(), json!(a[a.len() - 1]));
            self.block_mut(&json!(b))?.insert("label".into(), label);
        } else if first == "capture" {
            print(&self.screen_of(opt(a, "-b")?)?);
        } else if two("block", "call") && a.iter().any(|x| x == "format") {
            self.format(a)?;
        } else if two("do", "-e") || (first == "do" && a.iter().any(|x| x == "-e")) {
            self.lua(a)?;
        } else if two("block", "call") && a.last().map(String::as_str) == Some("process") {
            self.process(opt(a, "-b")?)?;
        } else if two("block", "call") && a.last().map(String::as_str) == Some("program_status") {
            let rec = self.file(&format!("status_{}.json", opt(a, "-b")?)); // the record the tests give a pane
            if !rec.exists() {
                return Err(exit_msg("rex: no such method")); // an older Rex: bullpen goes by the screen
            }
            print(&dumps(&json!({"records": [read_json(&rec)?]})));
        } else if two("block", "call") && a.last().map(String::as_str) == Some("program_resume_records") {
            let recs = self.file(&format!("resume_{}.json", opt(a, "-b")?)); // the records the tests give a pane
            let records = if recs.exists() { read_json(&recs)? } else { json!([]) };
            print(&dumps(&json!({"records": records})));
        } else if two("server", "status") {
            if self.file("server_down").exists() {
                return Err(exit_msg("rex: no server"));
            }
            let version = self.file("server_version"); // what the tests say the server is; else Rex says nothing
            if version.exists() {
                print(&dumps(&json!({"rex_version": read_text(&version)?})));
            }
        } else if two("config", "reload") && self.file("reload_fails").exists() {
            return Err(exit_msg("rex: no server"));
        } else if two("config", "check") {
            let checked = self.file("config_check.json");
            if checked.exists() {
                print(&read_text(&checked)?);
            }
        } else if first == "actions" {
            let acts = self.file("actions.json"); // the actions the tests say the Rex config defines
            if acts.exists() {
                print(&read_text(&acts)?);
            }
        } else if two("do", "session.select") && self.file("select_fails").exists() {
            return Err(exit_msg("rex: no app client is connected")); // the app can't be asked
        } else if two("api", "call") {
            self.api(&a[2..])?;
        }
        Ok(())
    }

    fn codex_read(&self, name: &str, b: &str) -> Res<String> {
        let f = self.file(&format!("{name}_{b}"));
        if f.exists() {
            read_text(&f)
        } else {
            Ok(String::new())
        }
    }

    fn codex_write(&self, name: &str, b: &str, text: &str) -> Res<()> {
        std::fs::write(self.file(&format!("{name}_{b}")), text).map_err(io)
    }

    fn codex_draw(&self, b: &str) -> Res<()> {
        let shown = self.codex_read("codex_shown", b)?;
        let mut rows = shown.split('\n');
        let first = rows
            .next()
            .filter(|r| !r.is_empty() || !shown.is_empty())
            .unwrap_or("Ask Codex to do anything");
        let mut screen = format!("• Ready.\n\n────\n› {first}\n");
        for row in rows {
            screen.push_str(&format!("  {row}\n"));
        }
        screen.push_str("────\n  ? for shortcuts\n");
        self.codex_write("screen", b, &screen)
    }

    fn codex_paste(&self, b: &str, text: &str) -> Res<()> {
        let n = text.chars().count();
        let shown = if n <= 1000 {
            text.to_string()
        } else if self.file(&format!("codex_burst_{b}")).exists() {
            let head: String = text.chars().take(2).collect();
            format!("{head}[Pasted Content {} chars]", n - 2)
        } else {
            format!("[Pasted Content {n} chars]")
        };
        self.codex_write("codex_draft", b, &(self.codex_read("codex_draft", b)? + text))?;
        self.codex_write("codex_shown", b, &(self.codex_read("codex_shown", b)? + &shown))?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| broke("clock"))?
            .as_millis();
        self.codex_write("codex_pasted_at", b, &now.to_string())?;
        self.codex_draw(b)
    }

    fn codex_enter(&self, b: &str) -> Res<()> {
        if self.file(&format!("codex_enter_lost_{b}")).exists() {
            return Ok(());
        }
        let window: u128 = self.codex_read("codex_enter_window", b)?.trim().parse().unwrap_or(0);
        let at: u128 = self.codex_read("codex_pasted_at", b)?.trim().parse().unwrap_or(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| broke("clock"))?
            .as_millis();
        if now < at + window {
            self.codex_write("codex_draft", b, &(self.codex_read("codex_draft", b)? + "\n"))?;
            self.codex_write("codex_shown", b, &(self.codex_read("codex_shown", b)? + "\n"))?;
            return self.codex_draw(b);
        }
        let draft = self.codex_read("codex_draft", b)?;
        if !draft.trim().is_empty() {
            append(
                &self.file(&format!("codex_sent_{b}")),
                &serde_json::to_string(&draft).map_err(|_| broke("draft"))?,
            )?;
        }
        self.codex_write("codex_draft", b, "")?;
        self.codex_write("codex_shown", b, "")?;
        self.codex_draw(b)
    }

    fn is_new(&self) -> bool {
        self.file("rex_1_0_2").exists()
    }

    fn submit(&self, b: &str) -> Res<()> {
        if !self.is_new() {
            return Err(Fail {
                code: 2,
                msg: Some("Error: unknown flag: --submit".into()),
            });
        }
        if self.file("submit_refused").exists() {
            return Err(exit_msg("Error: bad_request: unknown field \"submit\""));
        }
        let on = self.file(&format!("on_enter_{b}"));
        if on.exists() {
            std::fs::rename(&on, self.file(&format!("screen_{b}"))).map_err(io)?;
        }
        Ok(())
    }

    fn screen_of(&self, b: &str) -> Res<String> {
        let own = self.file(&format!("screen_{b}"));
        let screen = if own.exists() { own } else { self.file("screen") };
        Ok(if screen.exists() {
            read_text(&screen)?
        } else {
            "line one\nline two\n\n".into()
        })
    }

    fn format(&self, a: &[String]) -> Res<()> {
        let b = opt(a, "-b")?;
        let args = a.last().map(|x| loads(x)).transpose()?.unwrap_or(json!({}));
        let whole = self.screen_of(b)?;
        let content = match args.get("area").is_some() && self.is_new() {
            false => whole,
            true => {
                let live = self.file(&format!("live_{b}"));
                if live.exists() {
                    read_text(&live)?
                } else {
                    let lines: Vec<&str> = whole.split_inclusive('\n').collect();
                    lines[lines.len().saturating_sub(LIVE_ROWS)..].concat()
                }
            }
        };
        print(&dumps(&json!({"content": content})));
        Ok(())
    }

    fn lua(&self, a: &[String]) -> Res<()> {
        let code = opt(a, "-e")?;
        if !code.contains("rex.exec.session") {
            return Ok(());
        }
        if !self.is_new() {
            return Err(exit_msg("Error: attempt to call a nil value (field 'session')"));
        }
        let args = loads(opt(a, "--args")?)?;
        let argv: Vec<String> = idx(&args, "argv")?
            .as_array()
            .ok_or_else(|| broke("argv isn't a list"))?
            .iter()
            .map(|x| key(x).map(String::from))
            .collect::<Res<_>>()?;
        let (prog, rest) = argv.split_first().ok_or_else(|| broke("no argv"))?;
        let mut cmd = Command::new(prog);
        cmd.args(rest);
        if let Some(cwd) = args.get("cwd").and_then(Value::as_str) {
            cmd.current_dir(cwd);
        }
        let out = cmd.output().map_err(io)?;
        let code = out.status.code().unwrap_or(-1);
        let output = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        print(&dumps(
            &json!({"ok": code == 0, "code": code, "output": output, "timed_out": false}),
        ));
        Ok(())
    }

    fn inspect(&self, b: &str) -> Res<()> {
        let own = std::env::var("REX_BLOCK").is_ok_and(|v| v == b);
        if self.file(&format!("lost_{b}")).exists() || !(own || self.is_alive(b)) {
            return Err(Fail {
                code: 3,
                msg: Some(format!("Error: block target \"{b}\" not found")),
            });
        }
        let sid = self.r.get("session").cloned().unwrap_or(json!("session:1"));
        let label = self.blocks()?.get(b).and_then(|i| i.get("label")).cloned();
        let mut block = json!({"block_id": b});
        if let Some(label) = label.filter(|l| !l.is_null()) {
            obj(&mut block)?.insert("label".into(), label);
        }
        print(&dumps(&json!({"session_id": sid, "block": block})));
        Ok(())
    }

    /// `block call -b B process`: the process, and program, the tests say pane B runs.
    fn process(&self, b: &str) -> Res<()> {
        let pid = self.file(&format!("pid_{b}")); // a process the tests run on a terminal of their own
        let prog = self.file(&format!("prog_{b}")); // the program the tests say a pane runs
        if self.file(&format!("shell_{b}")).exists() {
            let shell = json!({"pid": 1, "name": "bash", "argv0": "-bash"});
            print(&dumps(&json!({"child": shell, "foreground": shell})));
            return Ok(());
        }
        if !pid.exists() && !prog.exists() {
            return Err(exit_msg("rex: no such block"));
        }
        let mut child = Map::new();
        if pid.exists() {
            let n: i64 = read_text(&pid)?
                .trim()
                .parse()
                .map_err(|_| broke("pid isn't a number"))?;
            child.insert("pid".into(), json!(n));
        }
        if prog.exists() {
            let p = read_text(&prog)?;
            for k in ["path", "invoked_path", "argv0"] {
                child.insert(k.into(), json!(p));
            }
        }
        print(&dumps(&json!({"child": child, "foreground": child})));
        Ok(())
    }

    /// Its program is Claude Code, which kills the tree of the command it ran (the one
    /// closing it, here) as it ends: every descendant by parent, new sessions too. `ps`
    /// lists the processes, here and on macOS alike.
    fn kill_tree(&self) -> Res<()> {
        let out = Command::new("ps")
            .args(["-A", "-o", "pid=,ppid="])
            .output()
            .map_err(io)?;
        let mut kids: std::collections::HashMap<i64, Vec<i64>> = Default::default();
        for row in String::from_utf8_lossy(&out.stdout).lines() {
            let nums: Vec<i64> = row
                .split_whitespace()
                .map(|x| x.parse().map_err(|_| broke("bad ps row")))
                .collect::<Res<_>>()?;
            let [pid, ppid] = nums[..] else {
                return Err(broke("bad ps row"));
            };
            kids.entry(ppid).or_default().push(pid);
        }
        let mut tree = vec![std::os::unix::process::parent_id() as i64];
        let mut i = 0;
        while i < tree.len() {
            tree.extend(kids.get(&tree[i]).into_iter().flatten());
            i += 1;
        }
        self.save()?;
        let me = std::process::id() as i64;
        for pid in tree {
            if pid != me {
                // SAFETY: kill(2) on a pid; it fails harmlessly for one that's gone
                unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
            }
        }
        Err(exit_code(0))
    }

    /// `api call [-s SESSION] METHOD [ARGS]`
    fn api(&mut self, rest: &[String]) -> Res<()> {
        let sid = self.r.get("session").cloned().unwrap_or(json!("session:1"));
        let mut rest = rest;
        let mut made = None;
        if arg(rest, 0)? == "-s" {
            let s = json!(arg(rest, 1)?);
            made = self.made_windows(&s);
            if s != sid && s != json!("main") && (made.is_none() || arg(rest, 2)? != "session.view") {
                return Err(exit_code(1)); // a session that no longer exists
            }
            rest = &rest[2..];
        }
        let method = arg(rest, 0)?;
        let args = if rest.len() > 1 { loads(&rest[1])? } else { json!({}) };
        if let Some(windows) = made {
            let mut view = self.view(sid)?;
            view["windows"]
                .as_array_mut()
                .expect("a list")
                .retain(|w| windows.contains(&w["window_id"]));
            print(&dumps(&view));
            return Ok(());
        }
        match method {
            "session.new_layer" => {
                let lid = self.new_layer()?;
                let label = idx(idx(idx(&args, "layout")?, "block")?, "label")?.clone();
                let window = match args.get("window_id").filter(|w| truthy(w)) {
                    Some(w) => w.clone(),
                    None => match self.windows()?.first() {
                        Some(w) => w.clone(),
                        None => json!(self.new_window()?),
                    },
                };
                let b = self.new_block(label, json!(lid), window)?;
                print(&dumps(&json!({"layer_id": lid, "block_ids": [b]})));
            }
            "session.new_window" => {
                let w = self.new_window()?;
                let label = args.get("window_label").cloned().unwrap_or(Value::Null);
                let root = obj(&mut self.r)?;
                obj(root.entry("labels").or_insert_with(|| json!({})))?.insert(w.clone(), label);
                let block_label = idx(idx(idx(&args, "layout")?, "block")?, "label")?.clone();
                let b = self.new_block(block_label, Value::Null, json!(w))?;
                print(&dumps(&json!({"window_id": w, "block_ids": [b]})));
            }
            "session.new_block" => {
                let b = self.new_block(idx(&args, "label")?.clone(), json!("detached"), Value::Null)?;
                print(&dumps(&json!({"block_id": b})));
            }
            "session.move_block" => {
                self.block_mut(idx(&args, "block_id")?)?;
                let anchor = Value::Object(self.block_mut(idx(&args, "anchor_block_id")?)?.clone());
                // beside a floating block, as in Rex, it joins that block's layer
                let layer = idx(&anchor, "layer")?.clone();
                let layer = if layer == json!("detached") { Value::Null } else { layer };
                let window = idx(&anchor, "window")?.clone();
                let blk = self.block_mut(idx(&args, "block_id")?)?;
                blk.insert("layer".into(), layer);
                blk.insert("window".into(), window);
                print("{}");
            }
            "session.float_block" => {
                let lid = self.new_layer()?;
                self.block_mut(idx(&args, "block_id")?)?
                    .insert("layer".into(), json!(lid));
                print(&dumps(&json!({"layer_id": lid})));
            }
            "session.detach_block" => {
                let blk = self.block_mut(idx(&args, "block_id")?)?;
                blk.insert("layer".into(), json!("detached"));
                blk.insert("window".into(), Value::Null);
                print("{}");
            }
            "session.list_blocks" => print(&dumps(&json!({"blocks": self.list_blocks()?}))),
            "session.close_window" => {
                let w = idx(&args, "window_id")?.clone();
                let windows = self.windows_mut()?;
                let i = windows
                    .iter()
                    .position(|x| *x == w)
                    .ok_or_else(|| broke("no such window"))?;
                windows.remove(i);
                print("{}");
            }
            "session.set_layer_state" => self.set_layer_state(&args)?,
            "session.view" => print(&dumps(&self.view(sid)?)),
            _ => {}
        }
        Ok(())
    }

    fn list_blocks(&self) -> Res<Vec<Value>> {
        let mut out = vec![];
        for (b, info) in self.blocks()? {
            if !self.is_alive(b) {
                continue;
            }
            let layer = idx(info, "layer")?;
            let mut entry = json!({"block_id": b, "label": idx(info, "label")?});
            let m = obj(&mut entry)?;
            if *layer == json!("detached") {
                m.insert("placement".into(), json!("detached"));
            } else {
                m.insert("placement".into(), json!("placed"));
                m.insert("window_id".into(), idx(info, "window")?.clone());
            }
            out.push(entry);
        }
        Ok(out)
    }

    fn set_layer_state(&mut self, args: &Value) -> Res<()> {
        let lid = idx(args, "layer_id")?.clone();
        let blocks = self.blocks()?;
        let mut w = None;
        for info in blocks.values() {
            if *idx(info, "layer")? == lid {
                w = Some(idx(info, "window")?.clone());
                break;
            }
        }
        let w = w.ok_or_else(|| broke("no block in that layer"))?;
        let layers = idx(&self.r, "layers")?;
        let mut up = 0;
        for (b, info) in blocks {
            if *idx(info, "window")? != w || !self.is_alive(b) {
                continue;
            }
            let layer = idx(info, "layer")?;
            if *layer == lid {
                continue;
            }
            if !truthy(layer) || *idx(layers, key(layer)?)? == json!("normal") {
                up += 1;
            }
        }
        let state = idx(args, "state")?.clone();
        if state == json!("minimized") && up == 0 {
            return Err(exit_msg(
                "rex: cannot minimize layer: it has the window's last visible panes",
            ));
        }
        let lid = key(&lid)?.to_string();
        self.layers_mut()?.insert(lid, state);
        print("{}");
        Ok(())
    }

    fn view(&self, sid: Value) -> Res<Value> {
        let mut windows = vec![];
        let labels = self.r.get("labels");
        for w in self.windows()? {
            let mut layers = vec![json!({"layer_id": format!("tiled-{}", key(w)?), "kind": "tiled", "blocks": []})];
            for (b, info) in self.blocks()? {
                if !self.is_alive(b) || *idx(info, "layer")? == json!("detached") || idx(info, "window")? != w {
                    continue;
                }
                let entry = json!({"block_id": b, "label": idx(info, "label")?});
                let layer = idx(info, "layer")?;
                let i = if truthy(layer) {
                    match layers.iter().position(|l| l["layer_id"] == *layer) {
                        Some(i) => i,
                        None => {
                            let state = idx(idx(&self.r, "layers")?, key(layer)?)?;
                            layers.push(json!({"layer_id": layer, "kind": "floating", "state": state, "blocks": []}));
                            layers.len() - 1
                        }
                    }
                } else {
                    0
                };
                layers[i]["blocks"].as_array_mut().expect("a list").push(entry);
            }
            let mut window = json!({"window_id": w, "layers": layers});
            if let Some(label) = labels
                .and_then(|l| l.get(key(w).unwrap_or_default()))
                .filter(|l| truthy(l))
            {
                obj(&mut window)?.insert("label".into(), label.clone());
            }
            windows.push(window);
        }
        let mut view = json!({"session_id": sid, "label": "main", "windows": windows});
        let focused = self.file("focused"); // the block the tests say has focus, in the active window
        if focused.exists() {
            let b = read_text(&focused)?;
            let blk = self.blocks()?.get(&b).ok_or_else(|| broke(&format!("no block {b}")))?;
            let active = idx(blk, "window")?.clone();
            for w in view["windows"].as_array_mut().expect("a list") {
                if w["window_id"] == active {
                    obj(w)?.insert("focused_block_id".into(), json!(b));
                }
            }
            obj(&mut view)?.insert("active_window_id".into(), active);
        }
        Ok(view)
    }
}

fn label(a: &[String]) -> Res<Value> {
    Ok(if a.iter().any(|x| x == "--label") {
        json!(opt(a, "--label")?)
    } else {
        Value::Null
    })
}
