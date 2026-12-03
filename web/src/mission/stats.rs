//! The Throughput panel (docs/prd/mission-web.md, decision 12), from `bullpen stats --json
//! --since <six days ago>` in each repository (docs/stats.md): the tasks closed in the
//! last 7 days, a bar a day across the fleet by how they closed; the median time from
//! added to closed; where the time went, as shares; review rounds and trips back per
//! task; and each repository's own count and median. A repository's stats are run again
//! only when a task there closes (the snapshot's closed tasks change) or the day does.

use super::Inputs;
use bullpen_core::json::s;
use bullpen_core::timeutil::{day, days_ending, parse, Stamp};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

const DAYS: u64 = 7;
const RETRY: Duration = Duration::from_secs(10);
const SHARES: [(&str, &[&str]); 6] = [
    ("working", &["working", "rebasing"]),
    ("review", &["review", "review_wait"]),
    ("person", &["person"]),
    ("coordinator", &["coordinator"]),
    ("stalled", &["stalled"]),
    ("queued", &["queued"]),
];

pub struct Stats {
    repos: HashMap<String, Ran>,
    retry: Duration,
}

struct Ran {
    key: String,
    stats: Value,
    failed: Option<Instant>,
}

impl Ran {
    fn holds(&self, key: &str, retry: Duration) -> bool {
        self.key == key && self.failed.is_none_or(|at| at.elapsed() < retry)
    }
}

impl Default for Stats {
    fn default() -> Stats {
        Stats {
            repos: HashMap::new(),
            retry: RETRY,
        }
    }
}

impl Stats {
    pub fn panel(&mut self, snapshot: &Value, at: Stamp, run: impl Fn(&Path, &str) -> Result<Value, String>) -> Value {
        let days = days_ending(&at, DAYS);
        let since = days[0].clone();
        let mut seen = HashMap::new();
        let mut each = Vec::new();
        for r in snapshot.get("repos").and_then(Value::as_array).into_iter().flatten() {
            let dir = r.get("dir").and_then(Value::as_str).unwrap_or("").to_string();
            let key = format!("{since} {} {}", closed(r).join(" "), r["broken"]);
            let ran = match self.repos.remove(&dir) {
                Some(ran) if ran.holds(&key, self.retry) => ran,
                _ => {
                    let root = r.get("root").and_then(Value::as_str).unwrap_or("");
                    match run(Path::new(root), &since) {
                        Ok(stats) => Ran {
                            key,
                            stats,
                            failed: None,
                        },
                        Err(e) => Ran {
                            key,
                            stats: json!({ "error": e }),
                            failed: Some(Instant::now()),
                        },
                    }
                }
            };
            each.push((
                r.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                ran.stats.clone(),
            ));
            seen.insert(dir, ran);
        }
        self.repos = seen;
        fleet(&each, &days)
    }
}

fn closed(repo: &Value) -> Vec<String> {
    let tasks = repo.get("tasks").and_then(Value::as_array).into_iter().flatten();
    let done = tasks.filter(|t| t.get("group").and_then(Value::as_str) == Some("done"));
    let mut ids: Vec<String> = done
        .filter_map(|t| t.get("task").and_then(Value::as_object))
        .map(|t| format!("{}:{}", s(t, "id"), s(t, "status")))
        .collect();
    ids.sort();
    ids
}

pub fn run(inputs: &Inputs, root: &Path, since: &str) -> Result<Value, String> {
    let out = std::process::Command::new(&inputs.bullpen)
        .args(["stats", "--json", "--since", since])
        .current_dir(root)
        .env("BULLPEN_STATE", &inputs.state)
        .env_remove("REX_BLOCK")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("couldn't run bullpen stats: {e}"))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        return Err(said.trim().trim_start_matches("bullpen: ").to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("bullpen stats said what isn't JSON: {e}"))
}

pub fn fleet(each: &[(String, Value)], days: &[String]) -> Value {
    let tasks: Vec<&Value> = each
        .iter()
        .flat_map(|(_, st)| st.get("tasks").and_then(Value::as_array).into_iter().flatten())
        .collect();
    let elapsed = |ts: &[&Value]| {
        median(
            ts.iter()
                .filter_map(|t| t.get("elapsed").and_then(Value::as_i64))
                .collect(),
        )
    };
    let rounds: Vec<i64> = tasks
        .iter()
        .filter_map(|t| t.get("review_rounds").and_then(Value::as_i64))
        .collect();
    let timed: i64 = each.iter().map(|(_, st)| int(st.get("with_timeline"))).sum();
    let trips: i64 = each
        .iter()
        .flat_map(|(_, st)| st.get("trips_back").and_then(Value::as_object).into_iter().flatten())
        .map(|(_, n)| int(Some(n)))
        .sum();
    let repos: Vec<Value> = each
        .iter()
        .map(|(name, st)| match st.get("error") {
            Some(e) => json!({"repo": name, "error": e}),
            None => json!({"repo": name, "count": int(st.get("count")), "median": st["elapsed"].get("median")}),
        })
        .collect();
    json!({
        "days": by_day(&tasks, days),
        "count": tasks.len(),
        "median": elapsed(&tasks),
        "shares": shares(each),
        "rounds_per_task": per(rounds.iter().sum(), rounds.len() as i64),
        "trips_per_task": per(trips, timed),
        "repos": repos,
    })
}

fn by_day(tasks: &[&Value], days: &[String]) -> Vec<Value> {
    days.iter()
        .map(|day| {
            let mut counts = Map::new();
            for k in ["accepted", "closed", "dropped"] {
                counts.insert(k.into(), json!(0));
            }
            for t in tasks.iter().filter(|t| closed_on(t).as_ref() == Some(day)) {
                let k = match t.get("outcome").and_then(Value::as_str) {
                    Some("accepted") => "accepted",
                    Some("dropped") => "dropped",
                    _ => "closed",
                };
                counts[k] = json!(int(counts.get(k)) + 1);
            }
            let mut v = Map::new();
            v.insert("day".into(), json!(day));
            v.extend(counts);
            Value::Object(v)
        })
        .collect()
}

fn closed_on(t: &Value) -> Option<String> {
    Some(day(&parse(t.get("closed")?.as_str()?)?))
}

fn shares(each: &[(String, Value)]) -> Value {
    let total = |phases: &[&str]| -> i64 {
        each.iter()
            .filter_map(|(_, st)| st.get("phases"))
            .flat_map(|ph| phases.iter().map(move |p| int(ph.get(*p).and_then(|v| v.get("total")))))
            .sum()
    };
    let totals: Vec<(&str, i64)> = SHARES.iter().map(|(k, phases)| (*k, total(phases))).collect();
    let all: i64 = totals.iter().map(|(_, n)| n).sum();
    let mut out = Map::new();
    for (k, n) in totals {
        out.insert(k.into(), json!(if all > 0 { n * 100 / all } else { 0 }));
    }
    Value::Object(out)
}

fn int(v: Option<&Value>) -> i64 {
    v.and_then(Value::as_i64).unwrap_or(0)
}

fn per(n: i64, of: i64) -> Value {
    if of == 0 {
        return Value::Null;
    }
    json!((n as f64 / of as f64 * 10.0).round() / 10.0)
}

fn median(mut v: Vec<i64>) -> Option<i64> {
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2
    })
}

#[cfg(test)]
#[path = "tests/test_stats.rs"]
mod tests;
