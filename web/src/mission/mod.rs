//! The Mission view's four panels, as the server works them out (docs/prd/mission-web.md,
//! decision 38): `GET /api/mission?panels=limit,stats,backlog,health` and the `mission`
//! event of a stream that watches them (`/events?watch=mission&panels=…`). Each panel is
//! worked out only while some page wants it: a stream that watches it, or a request
//! waiting for it. One worker, once a second and whenever the snapshot changes, works out
//! the panels wanted (limit.rs, stats.rs, backlog.rs, health.rs, with doctor.rs's
//! background runs) and sends them on when one changed; a panel no one wants is dropped
//! with what it kept, so it costs nothing.

pub mod backlog;
pub mod doctor;
pub mod health;
pub mod limit;
pub mod stats;

use crate::fleet::Latest;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{watch, Notify};

const EVERY: Duration = Duration::from_secs(1);
const ANSWER_WITHIN: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Limit,
    Stats,
    Backlog,
    Health,
}

impl Panel {
    pub const ALL: [Panel; 4] = [Panel::Limit, Panel::Stats, Panel::Backlog, Panel::Health];

    pub fn name(self) -> &'static str {
        match self {
            Panel::Limit => "limit",
            Panel::Stats => "stats",
            Panel::Backlog => "backlog",
            Panel::Health => "health",
        }
    }

    fn at(self) -> usize {
        self as usize
    }
}

pub fn panels(list: &str) -> Result<Vec<Panel>, String> {
    let mut out = Vec::new();
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let p = Panel::ALL
            .into_iter()
            .find(|p| p.name() == name)
            .ok_or_else(|| format!("no panel {name}: there are limit, stats, backlog and health"))?;
        if !out.contains(&p) {
            out.push(p);
        }
    }
    Ok(out)
}

#[derive(Debug, Default)]
pub struct Panels {
    pub n: u64,
    pub json: [Option<Arc<str>>; 4],
}

impl Panels {
    pub fn has(&self, ps: &[Panel]) -> bool {
        ps.iter().all(|p| self.json[p.at()].is_some())
    }

    pub fn answer(&self, ps: &[Panel]) -> String {
        let each: Vec<String> = ps
            .iter()
            .map(|p| format!("\"{}\":{}", p.name(), self.json[p.at()].as_deref().unwrap_or("null")))
            .collect();
        format!("{{{}}}", each.join(","))
    }
}

#[derive(Clone)]
pub struct Inputs {
    pub state: PathBuf,
    pub bullpen: PathBuf,
}

pub struct Mission {
    wanted: Mutex<[usize; 4]>,
    tx: watch::Sender<Arc<Panels>>,
    wake: Notify,
    doctor: Arc<doctor::Doctor>,
    rounds: AtomicU64,
}

pub struct Watching {
    pub rx: watch::Receiver<Arc<Panels>>,
    _wanting: Wanting,
}

struct Wanting {
    mission: Arc<Mission>,
    panels: Vec<Panel>,
}

impl Drop for Wanting {
    fn drop(&mut self) {
        let mut wanted = self.mission.wanted.lock().unwrap();
        for p in &self.panels {
            wanted[p.at()] -= 1;
        }
    }
}

impl Mission {
    pub fn start(inputs: Inputs, latest: Latest) -> Arc<Mission> {
        let (tx, _) = watch::channel(Arc::new(Panels::default()));
        let mission = Arc::new(Mission {
            wanted: Mutex::default(),
            tx,
            wake: Notify::new(),
            doctor: doctor::Doctor::new(inputs.clone()),
            rounds: AtomicU64::new(0),
        });
        tokio::spawn(mission.clone().work(inputs, latest));
        mission
    }

    pub fn watch(self: &Arc<Self>, panels: &[Panel]) -> Watching {
        {
            let mut wanted = self.wanted.lock().unwrap();
            for p in panels {
                wanted[p.at()] += 1;
            }
        }
        self.wake.notify_one();
        Watching {
            rx: self.tx.subscribe(),
            _wanting: Wanting {
                mission: self.clone(),
                panels: panels.to_vec(),
            },
        }
    }

    pub async fn answer(self: &Arc<Self>, panels: &[Panel]) -> Option<String> {
        let mut w = self.watch(panels);
        let got = tokio::time::timeout(ANSWER_WITHIN, w.rx.wait_for(|p| p.has(panels))).await;
        let panels_now = got.ok()?.ok()?.clone();
        Some(panels_now.answer(panels))
    }

    pub fn check_now(&self) {
        self.doctor.run_now();
        self.wake.notify_one();
    }

    fn wanted(&self) -> [bool; 4] {
        self.wanted.lock().unwrap().map(|n| n > 0)
    }

    async fn work(self: Arc<Self>, inputs: Inputs, mut latest: Latest) {
        let kept = Arc::new(Mutex::new(Kept::default()));
        loop {
            let wanted = self.wanted();
            if !wanted.contains(&true) {
                *kept.lock().unwrap() = Kept::default();
                self.send(Default::default());
                self.wake.notified().await;
                continue;
            }
            self.rounds.fetch_add(1, Ordering::Relaxed);
            let snapshot = latest.borrow_and_update().clone();
            let (kept, inputs, doctor) = (kept.clone(), inputs.clone(), self.doctor.clone());
            let worked =
                tokio::task::spawn_blocking(move || kept.lock().unwrap().work(wanted, &snapshot, &inputs, &doctor));
            if let Ok(json) = worked.await {
                self.send(json);
            }
            tokio::select! {
                _ = tokio::time::sleep(EVERY) => {}
                _ = self.wake.notified() => {}
                changed = latest.changed() => if changed.is_err() { return },
            }
        }
    }

    fn send(&self, json: [Option<Arc<str>>; 4]) {
        self.tx.send_if_modified(|p| {
            if p.json == json {
                return false;
            }
            *p = Arc::new(Panels { n: p.n + 1, json });
            true
        });
    }
}

#[derive(Default)]
struct Kept {
    snapshot_n: u64,
    snapshot: Value,
    stats: stats::Stats,
    backlog: backlog::Backlogs,
}

impl Kept {
    fn work(
        &mut self,
        wanted: [bool; 4],
        snapshot: &crate::fleet::Snapshot,
        inputs: &Inputs,
        doctor: &Arc<doctor::Doctor>,
    ) -> [Option<Arc<str>>; 4] {
        if snapshot.n != self.snapshot_n || self.snapshot.is_null() {
            self.snapshot = serde_json::from_str(&snapshot.json).unwrap_or_default();
            self.snapshot_n = snapshot.n;
        }
        let at = bullpen_core::timeutil::now();
        let snap = &self.snapshot;
        let line = |v: Value| Some(Arc::<str>::from(bullpen_core::json::dumps_line(&v)));
        let mut out: [Option<Arc<str>>; 4] = Default::default();
        if wanted[Panel::Limit.at()] {
            out[Panel::Limit.at()] = line(limit::panel(&inputs.state.join("limit.json"), snap, at));
        }
        if wanted[Panel::Stats.at()] {
            let run = |root: &std::path::Path, since: &str| stats::run(inputs, root, since);
            out[Panel::Stats.at()] = line(self.stats.panel(snap, at, run));
        } else {
            self.stats = stats::Stats::default();
        }
        if wanted[Panel::Backlog.at()] {
            out[Panel::Backlog.at()] = line(self.backlog.panel(snap));
        } else {
            self.backlog = backlog::Backlogs::default();
        }
        if wanted[Panel::Health.at()] {
            doctor.when_due();
            out[Panel::Health.at()] = line(health::panel(snap, &doctor.last(), at));
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/test_mission.rs"]
mod tests;
