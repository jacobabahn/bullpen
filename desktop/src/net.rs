//! Talking to `bullpen web`, off the UI thread: GETs on a worker (`rune::task::serve`), and
//! the event stream on a thread of its own that reconnects from the last event's id. Both
//! put what they heard in one channel and wake the app, whose `poll` takes it in. Each
//! request and stream carries the generation it was made for (which chat was open), so what
//! comes back for a chat that's been left is dropped there. A POST (a message, a reply, a
//! press on a prompt, one of the task's actions) goes on a thread of its own, as the page posts it: JSON, `X-Bullpen: 1`,
//! and the server's own address as its `Origin`, which its same-origin check asks for.

use std::io::{BufRead, BufReader, Read};
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rune::Waker;
use serde_json::Value;

use crate::model::Target;
use crate::prompt::Press;
use crate::send::Answer;
use crate::sse;

const QUIET: Duration = Duration::from_secs(40);
const RETRY: Duration = Duration::from_secs(3);
const LIMIT: u64 = 64 << 20;
const POSTED: Duration = Duration::from_secs(120);
const NO_ANSWER: &str = "The server didn't answer. Is bullpen web still running?";

pub enum Request {
    Chat {
        generation: u64,
        target: Target,
    },
    Earlier {
        generation: u64,
        target: Target,
        before: String,
    },
    Diff {
        n: u64,
        target: Target,
    },
    Tour {
        n: u64,
        target: Target,
    },
    TourStep {
        n: u64,
        step: usize,
        target: Target,
    },
}

pub enum Incoming {
    Chat {
        generation: u64,
        page: Result<Value, String>,
    },
    Earlier {
        generation: u64,
        page: Result<Value, String>,
    },
    Diff {
        n: u64,
        change: Result<Value, String>,
    },
    Tour {
        n: u64,
        tour: Result<Value, String>,
    },
    TourStep {
        n: u64,
        step: usize,
        got: Result<Value, String>,
    },
    Event {
        generation: u64,
        name: String,
        data: Value,
    },
    Down {
        generation: u64,
        why: String,
    },
    Posted {
        what: Posted,
        answer: Answer,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Posted {
    Send { n: u64, turn: u64 },
    Press(Press),
    Act(Target),
    Tour { n: u64, saved: Saved },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Place,
    Comment(usize),
    Ask,
    Removed,
}

#[derive(Clone, Default)]
pub struct Watch {
    pub target: Option<Target>,
    pub cursor: Option<u64>,
    pub transcript: Option<String>,
    pub source: Option<String>,
}

impl Watch {
    pub fn follow(&mut self, chat: &Value) {
        if let Some(c) = chat["cursor"].as_u64() {
            self.cursor = Some(c);
        }
        if let Some(t) = chat["transcript"].as_str() {
            self.transcript = Some(t.to_string());
        }
        if let Some(s) = chat["source"].as_str() {
            self.source = Some(s.to_string());
        }
    }
}

pub struct Net {
    base: String,
    wake: Waker,
    out: Sender<Incoming>,
    requests: Sender<Request>,
    pub inbox: Receiver<Incoming>,
    stream: Arc<AtomicU64>,
}

impl Net {
    pub fn start(base: &str, wake: Waker) -> Net {
        let base = base.trim_end_matches('/').to_string();
        let (out, inbox) = channel();
        let (requests, rx) = channel();
        let (worker_base, worker_out, worker_wake) = (base.clone(), out.clone(), wake.clone());
        let served = rune::task::serve("bullpen-fetch", rx, move |r: Request| {
            let message = fetch(&worker_base, r);
            let sent = worker_out.send(message).is_ok();
            worker_wake();
            if sent {
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            }
        });
        if let Err(e) = served {
            let _ = out.send(Incoming::Down {
                generation: 0,
                why: e.to_string(),
            });
        }
        Net {
            base,
            wake,
            out,
            requests,
            inbox,
            stream: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn ask(&self, request: Request) {
        let _ = self.requests.send(request);
    }

    pub fn post(&self, what: Posted, path: &str, body: serde_json::Value) {
        let (base, out, wake) = (self.base.clone(), self.out.clone(), self.wake.clone());
        let url = format!("{base}{path}");
        let back = what.clone();
        let spawned = std::thread::Builder::new().name("bullpen-post".into()).spawn(move || {
            let answer = post_json(&base, &url, &body);
            let _ = out.send(Incoming::Posted { what, answer });
            wake();
        });
        if spawned.is_err() {
            let _ = self.out.send(Incoming::Posted {
                what: back,
                answer: Answer::none(),
            });
        }
    }

    pub fn watch(&self, generation: u64, watch: Watch) {
        self.stream.store(generation, Ordering::SeqCst);
        let (base, out, wake, live) = (
            self.base.clone(),
            self.out.clone(),
            self.wake.clone(),
            self.stream.clone(),
        );
        let spawned = std::thread::Builder::new()
            .name("bullpen-events".into())
            .spawn(move || stream(&base, generation, watch, &live, &out, &wake));
        if let Err(e) = spawned {
            let _ = self.out.send(Incoming::Down {
                generation,
                why: e.to_string(),
            });
        }
    }
}

fn agent(base: &str, read_timeout: Option<Duration>) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_read(read_timeout)
        .http_status_as_error(false);
    let config = if base.starts_with("https://") {
        config.tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::WebPki)
                .build(),
        )
    } else {
        config
    };
    config.build().into()
}

fn fetch(base: &str, r: Request) -> Incoming {
    match r {
        Request::Chat { generation, target } => {
            let url = format!("{base}/api/chat/{}/{}", enc(&target.repo), enc(&target.id));
            Incoming::Chat {
                generation,
                page: get_json(base, &url),
            }
        }
        Request::Earlier {
            generation,
            target,
            before,
        } => {
            let url = format!(
                "{base}/api/chat/{}/{}?before={}",
                enc(&target.repo),
                enc(&target.id),
                enc(&before)
            );
            Incoming::Earlier {
                generation,
                page: get_json(base, &url),
            }
        }
        Request::Diff { n, target } => {
            let url = format!("{base}/api/diff/{}/{}", enc(&target.repo), enc(&target.id));
            Incoming::Diff {
                n,
                change: read_json(base, &url),
            }
        }
        Request::Tour { n, target } => Incoming::Tour {
            n,
            tour: read_json(base, &tour_url(base, &target)),
        },
        Request::TourStep { n, step, target } => Incoming::TourStep {
            n,
            step,
            got: read_json(base, &format!("{}?step={step}", tour_url(base, &target))),
        },
    }
}

fn tour_url(base: &str, target: &Target) -> String {
    format!("{base}/api/tour/{}/{}", enc(&target.repo), enc(&target.id))
}

fn get(base: &str, url: &str) -> Result<(u16, Vec<u8>), String> {
    let mut resp = agent(base, Some(Duration::from_secs(30)))
        .get(url)
        .header("Accept", "application/json")
        .call()
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let mut body = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(LIMIT)
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    Ok((status, body))
}

fn read_json(base: &str, url: &str) -> Result<Value, String> {
    match get(base, url) {
        Ok((status, body)) => answered(status, &body),
        Err(_) => Err(NO_ANSWER.into()),
    }
}

pub fn answered(status: u16, body: &[u8]) -> Result<Value, String> {
    let json: Option<Value> = serde_json::from_slice(body).ok();
    match json {
        Some(v) if status == 200 => Ok(v),
        v => Err(v
            .and_then(|v| v["error"].as_str().filter(|e| !e.is_empty()).map(String::from))
            .unwrap_or_else(|| format!("It answered {status}."))),
    }
}

pub fn get_json(base: &str, url: &str) -> Result<Value, String> {
    let (status, body) = get(base, url)?;
    if status != 200 {
        return Err(format!("{url} answered {status}"));
    }
    serde_json::from_slice(&body).map_err(|e| format!("{url}: {e}"))
}

fn post_json(base: &str, url: &str, body: &serde_json::Value) -> Answer {
    let sent = agent(base, Some(POSTED))
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header("X-Bullpen", "1")
        .header("Origin", origin(base))
        .send(body.to_string());
    let Ok(mut resp) = sent else {
        return Answer::none();
    };
    let status = resp.status().as_u16();
    let mut read = Vec::new();
    let _ = resp.body_mut().as_reader().take(LIMIT).read_to_end(&mut read);
    let json: Option<serde_json::Value> = serde_json::from_slice(&read).ok();
    Answer::read(status, json.as_ref())
}

pub fn origin(base: &str) -> String {
    let rest = base.split_once("://").map_or(base, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let scheme = base.split_once("://").map_or("https", |(s, _)| s);
    format!("{scheme}://{host}")
}

fn stream(base: &str, generation: u64, mut watch: Watch, live: &AtomicU64, out: &Sender<Incoming>, wake: &Waker) {
    let mut last = String::new();
    let current = || live.load(Ordering::SeqCst) == generation;
    while current() {
        let url = events_url(base, &watch, &last);
        let why = match read_events(base, &url, generation, &current, (&mut last, &mut watch), out, wake) {
            Ok(()) => "the stream ended".to_string(),
            Err(e) => e,
        };
        if !current() || out.send(Incoming::Down { generation, why }).is_err() {
            return;
        }
        wake();
        std::thread::sleep(RETRY);
    }
}

pub fn events_url(base: &str, watch: &Watch, last: &str) -> String {
    let mut q = vec![];
    if let Some(t) = &watch.target {
        q.push(format!(
            "watch={}",
            t.watch().split('/').map(enc).collect::<Vec<_>>().join("/")
        ));
        if let Some(c) = watch.cursor {
            q.push(format!("cursor={c}"));
            if let Some(t) = &watch.transcript {
                q.push(format!("transcript={}", enc(t)));
            }
            if let Some(s) = &watch.source {
                q.push(format!("source={}", enc(s)));
            }
        }
    }
    if !last.is_empty() {
        q.push(format!("last={}", enc(last)));
    }
    if q.is_empty() {
        format!("{base}/events")
    } else {
        format!("{base}/events?{}", q.join("&"))
    }
}

fn read_events(
    base: &str,
    url: &str,
    generation: u64,
    current: &dyn Fn() -> bool,
    (last, watch): (&mut String, &mut Watch),
    out: &Sender<Incoming>,
    wake: &Waker,
) -> Result<(), String> {
    let resp = agent(base, Some(QUIET))
        .get(url)
        .header("Accept", "text/event-stream")
        .call()
        .map_err(|e| e.to_string())?;
    if resp.status().as_u16() != 200 {
        return Err(format!("the stream answered {}", resp.status().as_u16()));
    }
    let mut reader = BufReader::new(resp.into_body().into_reader());
    let mut parser = sse::Parser::default();
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Ok(());
        }
        if !current() {
            return Ok(());
        }
        let Some(event) = parser.line(line.trim_end_matches('\n')) else {
            continue;
        };
        if !event.id.is_empty() {
            *last = event.id.clone();
        }
        let data = serde_json::from_str(&event.data).unwrap_or(Value::Null);
        if event.name == "chat" {
            watch.follow(&data);
        }
        if out
            .send(Incoming::Event {
                generation,
                name: event.name,
                data,
            })
            .is_err()
        {
            return Ok(());
        }
        wake();
    }
}

pub fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/test_net.rs"]
mod tests;
