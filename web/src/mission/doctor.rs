//! `bullpen doctor --all-repos --json` for the Health panel (docs/prd/mission-web.md,
//! decision 38): run in the background, one at a time, at most every 10 minutes while the
//! panel is wanted, and at once on "Check now". What it found is kept as lines, its FAIL
//! and WARN checks with their fix, until the next run says otherwise.

use super::Inputs;
use bullpen_core::timeutil::iso_now;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const EVERY: Duration = Duration::from_secs(600);

pub struct Doctor {
    inputs: Inputs,
    run: Mutex<Run>,
}

#[derive(Default, Clone)]
pub struct Run {
    pub started: Option<Instant>,
    pub running: bool,
    pub at: Option<String>,
    pub lines: Vec<Value>,
    pub error: Option<String>,
}

impl Doctor {
    pub fn new(inputs: Inputs) -> Arc<Doctor> {
        Arc::new(Doctor {
            inputs,
            run: Mutex::default(),
        })
    }

    pub fn when_due(self: &Arc<Self>) {
        let due = {
            let run = self.run.lock().unwrap();
            !run.running && run.started.is_none_or(|s| s.elapsed() >= EVERY)
        };
        if due {
            self.run_now();
        }
    }

    pub fn run_now(self: &Arc<Self>) {
        {
            let mut run = self.run.lock().unwrap();
            if run.running {
                return;
            }
            run.running = true;
            run.started = Some(Instant::now());
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let found = me.doctor();
            let mut run = me.run.lock().unwrap();
            run.running = false;
            run.at = Some(iso_now());
            match found {
                Ok(lines) => (run.lines, run.error) = (lines, None),
                Err(e) => run.error = Some(e),
            }
        });
    }

    pub fn last(&self) -> Run {
        self.run.lock().unwrap().clone()
    }

    fn doctor(&self) -> Result<Vec<Value>, String> {
        let out = std::process::Command::new(&self.inputs.bullpen)
            .args(["doctor", "--all-repos", "--json"])
            .current_dir(&self.inputs.state)
            .env("BULLPEN_STATE", &self.inputs.state)
            .env_remove("REX_BLOCK")
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("couldn't run bullpen doctor: {e}"))?;
        let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| {
            let said = String::from_utf8_lossy(&out.stderr);
            format!("bullpen doctor said no JSON: {}", said.trim())
        })?;
        Ok(lines(&v))
    }
}

pub fn lines(doctor: &Value) -> Vec<Value> {
    let checks = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut all: Vec<(Value, Value)> = checks(&doctor["shared"])
        .into_iter()
        .map(|c| (Value::Null, c))
        .collect();
    for r in doctor.get("repos").and_then(Value::as_array).into_iter().flatten() {
        all.extend(checks(&r["checks"]).into_iter().map(|c| (r["name"].clone(), c)));
    }
    all.into_iter()
        .filter_map(|(repo, c)| {
            let level = c
                .get("state")
                .and_then(Value::as_str)
                .filter(|st| matches!(*st, "fail" | "warn"))?;
            let name = c.get("name").and_then(Value::as_str).unwrap_or("");
            let text = c.get("text").and_then(Value::as_str).unwrap_or("");
            Some(json!({"level": level, "kind": "doctor", "repo": repo, "id": null, "text": format!("{name}: {text}")}))
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/test_doctor.rs"]
mod tests;
