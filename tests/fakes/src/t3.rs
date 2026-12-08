//! The tests' fake t3 (T3 Code's command line), for bullpen's mirror into T3 threads. It
//! logs each call to t3.log in $FAKE_DIR, a JSON list of its arguments a line, and answers
//! as T3 0.1.16 does: `thread start … --json` prints the new thread's ID (`thread-1`,
//! `thread-2`, … by how many it made), `thread send` prints "Sent.". With `t3_away` in
//! $FAKE_DIR, T3 isn't running: every call fails. With `t3_slow`, each call takes that
//! many seconds first, as a busy T3 does.

use bullpen_fakes::{append, broke, dumps, exit_msg, fake_dir, finish, print, read_text, Res};
use serde_json::json;

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    finish(run(&argv))
}

fn run(argv: &[String]) -> Res<()> {
    let d = fake_dir()?;
    if d.join("t3_away").exists() {
        return Err(exit_msg("Could not connect to the T3 Code server. Is it running?"));
    }
    if let Ok(secs) = read_text(&d.join("t3_slow")) {
        std::thread::sleep(std::time::Duration::from_secs_f64(secs.trim().parse().unwrap_or(1.0)));
    }
    append(&d.join("t3.log"), &dumps(&json!(argv)))?;
    let words: Vec<&str> = argv.iter().take(2).map(String::as_str).collect();
    match words.as_slice() {
        ["thread", "start"] => {
            let made = d.join("t3_threads");
            let n = match made.exists() {
                true => {
                    read_text(&made)?
                        .trim()
                        .parse::<u32>()
                        .map_err(|e| broke(&format!("t3_threads: {e}")))?
                        + 1
                }
                false => 1,
            };
            std::fs::write(&made, n.to_string()).map_err(|e| broke(&format!("t3_threads: {e}")))?;
            print(&dumps(
                &json!({"threadId": format!("thread-{n}"), "projectId": "p1", "runId": format!("run-{n}")}),
            ));
        }
        ["thread", "send"] => print("Sent."),
        _ => {}
    }
    Ok(())
}
