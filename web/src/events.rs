//! The event stream (`GET /events?watch={repo}/{id}[/{who}]`), one per page: on connecting
//! the version of the page this server has, as a `page` event (page.rs); the
//! snapshot as a `fleet` event on connecting and whenever it changes, a `ping` every 15
//! seconds, which keeps proxies and Safari from closing a quiet stream (and tells the
//! page it's open), and the watched chat's `chat` events: what each read of its
//! transcript made or changed; while the watched agent is blocked, its `prompt` card
//! (prompt.rs); the message Claude Code suggests sending it, or null (suggestions.rs);
//! whether it's working, `working` (workings.rs), or with `screen=1` in its place the
//! `screen` event: the pane's screen each time its poll reads it changed (screens.rs); with
//! the chief's chat (`watch=chief`) its asks that wait (`asks`) and the newest of its log
//! (`chief-log`), on connecting and when they change (chief.rs); and a `done` for each slow action that ends (act.rs),
//! for any task. Each event's id says where the stream is (resume.rs): one opened again
//! from it has what it missed, once.

use crate::act::Done;
use crate::chat::{self, Target, Where};
use crate::fleet::{Latest, Snapshot};
use crate::mission::{self, Panel};
use crate::polls;
use crate::resume::At;
use crate::routes::App;
use crate::transcripts::{Missed, Open, Position, Transcripts, Update, Watching};
use crate::workings::{self, Workings};
use axum::response::sse::{Event, Sse};
use bullpen_core::chat::{Source, Unfound};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};
use tokio_stream::wrappers::{BroadcastStream, IntervalStream, ReceiverStream, WatchStream};
use tokio_stream::{Stream, StreamExt};

const PING: Duration = Duration::from_secs(15);
/// How often a watched chat with no transcript yet is looked for again.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// The chat a stream watches: whose, and whether its pane's screen is watched too (`>_`
/// is open).
pub struct Watch {
    pub target: Target,
    pub screen: bool,
}

/// What a stream sends.
pub enum Out {
    Page,
    Fleet(Arc<Snapshot>),
    Chat(Value),
    Prompt(Value),
    Screen(Value),
    Suggestion(Value),
    Working(Value),
    Done(Done),
    Mission(String),
    Asks(Value),
    ChiefLog(Value),
    Ping,
}

/// The stream of a page that is `at` there (a new one: nowhere).
pub fn stream(
    app: App,
    watch: Option<Watch>,
    panels: Option<Vec<Panel>>,
    mut at: At,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let (tx, rx) = mpsc::channel(16);
    let latest = app.latest.clone();
    if let Some(panels) = panels {
        tokio::spawn(follow_mission(app.mission.watch(&panels), panels, tx.clone()));
    }
    if let Some(w) = watch {
        if let Some(whose) = acted_on(&latest, &w.target) {
            tokio::spawn(crate::prompt::follow(
                latest.clone(),
                app.runner.clone(),
                whose,
                tx.clone(),
            ));
        }
        if w.screen {
            tokio::spawn(follow_poll(app.screens.watch(&w.target), Out::Screen, tx.clone()));
        } else {
            let working = app.workings.watch(&w.target);
            tokio::spawn(follow_poll(working, Out::Working, tx.clone()));
        }
        if w.target.is_chief() {
            tokio::spawn(follow_poll(app.asks.watch(), Out::Asks, tx.clone()));
            tokio::spawn(follow_log(latest.clone(), tx.clone()));
        }
        let suggested = app.suggestions.watch(&w.target);
        tokio::spawn(follow_poll(suggested, Out::Suggestion, tx.clone()));
        let edges = (app.transcripts, app.workings);
        tokio::spawn(follow(latest.clone(), edges, w.target, at.chat.clone(), tx));
    }
    let (heard, missed, done) = app.runner.done(at.done);
    at.done = heard;
    // one missed while the stream lagged is gone
    let done = tokio_stream::iter(missed).chain(BroadcastStream::new(done).filter_map(Result::ok));
    let fleet = WatchStream::new(latest).map(Out::Fleet);
    let start = tokio::time::Instant::now() + PING;
    let ping = IntervalStream::new(tokio::time::interval_at(start, PING)).map(|_| Out::Ping);
    let rest = fleet
        .merge(ping)
        .merge(done.map(Out::Done))
        .merge(ReceiverStream::new(rx));
    let out = tokio_stream::once(Out::Page).chain(rest);
    Sse::new(out.map(move |o| Ok(event(&mut at, o))))
}

/// The event as sent, its id where the page is once it has it. The snapshot the page
/// has already is a `ping`: there's nothing to send, and the page hears it's open.
fn event(at: &mut At, out: Out) -> Event {
    let line = bullpen_core::json::dumps_line;
    let (name, data) = match out {
        Out::Page => ("page", line(&json!({ "version": crate::page::version() }))),
        Out::Fleet(snap) if snap.n == at.fleet => ("ping", "{}".into()),
        Out::Fleet(snap) => {
            at.fleet = snap.n;
            ("fleet", snap.json.clone())
        }
        Out::Chat(v) => {
            let had = at.chat.as_ref().and_then(|p| p.source);
            at.chat = v["cursor"].as_u64().map(|cursor| Position {
                cursor,
                transcript: v["transcript"].as_str().unwrap_or("").into(),
                // only a whole chat says it anew
                source: v["source"].as_str().map_or(had, Source::named),
            });
            ("chat", line(&v))
        }
        Out::Prompt(v) => ("prompt", line(&v)),
        Out::Screen(v) => ("screen", line(&v)),
        Out::Suggestion(v) => ("suggestion", line(&v)),
        Out::Working(v) => ("working", line(&workings::event(&v))),
        Out::Done((n, v)) => {
            at.done = n;
            ("done", line(&v))
        }
        Out::Mission(json) => ("mission", json),
        Out::Asks(v) => ("asks", line(&v)),
        Out::ChiefLog(v) => ("chief-log", line(&v)),
        Out::Ping => ("ping", "{}".into()),
    };
    Event::default().event(name).id(at.id()).data(data)
}

/// The transcript a stream follows: its file, its updates, and its watch.
struct On {
    path: PathBuf,
    source: Source,
    open: Arc<Open>,
    rx: broadcast::Receiver<Arc<Update>>,
    _watching: Watching,
}

/// Send the watched chat's `chat` events until the stream goes: on connecting, what
/// changed since the page read it (if it said how far); then each update. When the chat
/// moves to another transcript (its agent's Stop hook moved its `chat`, or it had none
/// and now has one), or turns out to be the one recorded and no guess, or its file is
/// written anew, or the stream fell behind, its chat is sent whole (`reset`), as
/// `/api/chat` has it; empty, once its guess is too old to be its own. An update at a turn's
/// edge has its turn read at once.
async fn follow(
    mut latest: Latest,
    (all, workings): (Arc<Transcripts>, Workings),
    target: Target,
    page: Option<Position>,
    tx: mpsc::Sender<Out>,
) {
    let mut place = locate(&latest, &target);
    let mut on: Option<On> = None;
    let mut old = false; // the page has been told its guess is too old
    if let Some(p) = &place {
        let has = page.as_ref().is_some_and(|p| p.cursor > 0);
        let told = page.as_ref().and_then(|p| p.source);
        match start(&all, p, page).await {
            Ok((mut o, missed)) => {
                match missed {
                    // the page has it as a guess, and it's the one recorded (or the other way)
                    _ if told.is_some_and(|s| s != o.source) => whole(&tx, &mut o, p).await,
                    Missed::Nothing => {}
                    Missed::Items(m) => send(&tx, m).await,
                    Missed::Whole => whole(&tx, &mut o, p).await,
                }
                on = Some(o);
            }
            Err(Unfound::Old) => {
                old = true;
                if has {
                    send(&tx, none(p)).await;
                }
            }
            Err(Unfound::Nothing) => {}
        }
    }
    let mut look = tokio::time::interval(LOOK_EVERY);
    loop {
        let then = tokio::select! {
            _ = tx.closed() => return,
            changed = latest.changed() => {
                if changed.is_err() {
                    return;
                }
                let now = locate(&latest, &target);
                let moved = now.is_some() && now != place;
                place = now.or(place);
                if moved { Then::Look } else { Then::Wait }
            }
            _ = look.tick(), if waits(&on, &place) => Then::Look,
            update = next(&mut on) => match update {
                Ok(u) => match &*u {
                    Update::Items(v) => {
                        workings.heard(&target, v);
                        send(&tx, v.clone()).await;
                        Then::Wait
                    }
                    Update::Anew => Then::Whole,
                },
                Err(broadcast::error::RecvError::Lagged(_)) => Then::Whole,
                Err(broadcast::error::RecvError::Closed) => return,
            },
        };
        match (then, &place) {
            (Then::Wait, _) | (_, None) => continue,
            (Then::Look, Some(p)) => match start(&all, p, None).await {
                Ok((f, _)) => {
                    old = false;
                    let same = |o: &On| o.path == f.path && o.source == f.source;
                    if on.as_ref().is_some_and(same) {
                        continue; // nothing to send
                    }
                    on = Some(f);
                }
                Err(Unfound::Old) if !old => {
                    (on, old) = (None, true);
                    send(&tx, none(p)).await;
                    continue;
                }
                Err(_) => continue, // what's shown stays
            },
            (Then::Whole, _) => {}
        }
        if let (Some(o), Some(p)) = (&mut on, &place) {
            whole(&tx, o, p).await;
        }
    }
}

/// Send the chat whole, as `/api/chat` has it, with `reset: true`.
async fn whole(tx: &mpsc::Sender<Out>, o: &mut On, place: &Where) {
    o.rx = o.rx.resubscribe(); // what's queued is in the chat sent now
    let (open, place, source) = (o.open.clone(), place.clone(), o.source);
    let whole = tokio::task::spawn_blocking(move || reset(chat::answer(&place, Ok(source), open.page(None))));
    if let Ok(v) = whole.await {
        send(tx, v).await;
    }
}

/// An empty chat, as `/api/chat` has it, with `reset: true`: its guess is too old.
fn none(place: &Where) -> Value {
    reset(chat::answer(place, Err(Unfound::Old), None))
}

fn reset(mut answer: Value) -> Value {
    answer["reset"] = Value::Bool(true);
    answer
}

/// Is its transcript looked for again: there's none, or only a guess while the one
/// recorded isn't there yet?
fn waits(on: &Option<On>, place: &Option<Where>) -> bool {
    match (on, place) {
        (Some(o), Some(p)) => p.awaited(o.source),
        (o, _) => o.is_none(),
    }
}

/// What a stream does after what it heard: nothing, look for its transcript again, or
/// send its chat whole.
enum Then {
    Wait,
    Look,
    Whole,
}

/// The task or coordinator a watched chat is, for its prompt; None when the snapshot
/// has neither.
fn acted_on(latest: &Latest, t: &Target) -> Option<crate::act::Whose> {
    let snapshot: Value = serde_json::from_str(&latest.borrow().json).ok()?;
    crate::act::whose(&snapshot, &t.repo, &t.id)
}

/// Where the chat is in the snapshot now; None when it isn't there.
fn locate(latest: &Latest, t: &Target) -> Option<Where> {
    let snapshot: Value = serde_json::from_str(&latest.borrow().json).ok()?;
    chat::locate(&snapshot, t).ok()
}

/// Find its transcript, read it, and start hearing its updates, with what a page that
/// has read this far has missed; why not, when there's none (yet).
async fn start(all: &Arc<Transcripts>, place: &Where, page: Option<Position>) -> Result<(On, Missed), Unfound> {
    let (all, place) = (all.clone(), place.clone());
    let found = tokio::task::spawn_blocking(move || {
        let (path, source) = place.find()?;
        let watching = all.watch(&path);
        let open = all.open_in(&path, source, &place.cwd);
        let (rx, missed) = open.join(page.as_ref());
        Ok((path, source, open, rx, watching, missed))
    });
    let (path, source, open, rx, watching, missed) = found.await.unwrap_or(Err(Unfound::Nothing))?;
    let on = On {
        path,
        source,
        open,
        rx,
        _watching: watching,
    };
    Ok((on, missed))
}

async fn next(on: &mut Option<On>) -> Result<Arc<Update>, broadcast::error::RecvError> {
    match on {
        Some(o) => o.rx.recv().await,
        None => std::future::pending().await,
    }
}

async fn send(tx: &mpsc::Sender<Out>, data: Value) {
    let _ = tx.send(Out::Chat(data)).await;
}

/// Send what a watched pane's poll reads until the stream goes: what it last read on
/// connecting (once it has read it), then each read that changed it. Its watch goes with
/// this, and the poll with the last watch.
async fn follow_poll(mut watching: polls::Watching, out: fn(Value) -> Out, tx: mpsc::Sender<Out>) {
    watching.rx.mark_changed();
    loop {
        tokio::select! {
            _ = tx.closed() => return,
            changed = watching.rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let read = watching.rx.borrow_and_update().clone();
                if let Some(v) = read {
                    let _ = tx.send(out((*v).clone())).await;
                }
            }
        }
    }
}

/// Send the newest page of the chief's log on connecting, and again each time the snapshot
/// says it grew, until the stream goes.
async fn follow_log(mut latest: Latest, tx: mpsc::Sender<Out>) {
    let mut sent: Option<u64> = None;
    loop {
        let (folder, size) = {
            let snapshot: Value = serde_json::from_str(&latest.borrow_and_update().json).unwrap_or_default();
            (
                crate::chief::folder(&snapshot),
                snapshot["chief"]["log"].as_u64().unwrap_or(0),
            )
        };
        if sent != Some(size) {
            let page = match folder {
                Some(f) => tokio::task::spawn_blocking(move || crate::chief::log_page(&f, None))
                    .await
                    .ok(),
                None => Some(json!({"entries": [], "more": false})),
            };
            if let Some(page) = page {
                if tx.send(Out::ChiefLog(page)).await.is_err() {
                    return;
                }
                sent = Some(size);
            }
        }
        tokio::select! {
            _ = tx.closed() => return,
            changed = latest.changed() => if changed.is_err() { return },
        }
    }
}

async fn follow_mission(mut watching: mission::Watching, panels: Vec<Panel>, tx: mpsc::Sender<Out>) {
    watching.rx.mark_changed();
    let mut sent = String::new();
    loop {
        tokio::select! {
            _ = tx.closed() => return,
            changed = watching.rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let now = watching.rx.borrow_and_update().clone();
                if !now.has(&panels) {
                    continue;
                }
                let json = now.answer(&panels);
                if json != sent {
                    sent = json.clone();
                    let _ = tx.send(Out::Mission(json)).await;
                }
            }
        }
    }
}
