//! The routes (docs/prd/web.md, Routes), each a few lines over the modules that do the
//! work, all behind the checks in auth.rs. The page's files are page.rs's.

use crate::act::Runner;
use crate::auth::{check, Gate};
use crate::chat::{self, Missing, Target};
use crate::events;
use crate::fleet::Latest;
use crate::resume::At;
use crate::screens::Screens;
use crate::sends::Sends;
use crate::suggestions::Suggestions;
use crate::transcripts::{Position, Transcripts};
use crate::workings::Workings;
use axum::extract::{FromRef, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use bullpen_core::chat::Source;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// What the routes share: the snapshot, the transcripts read, what runs bullpen's
/// commands for the page (act.rs), what was sent from it (sends.rs), and the screens, suggestions and turns polled.
#[derive(Clone)]
pub struct App {
    pub latest: Latest,
    pub transcripts: Arc<Transcripts>,
    pub runner: Arc<Runner>,
    pub sends: Arc<Sends>,
    pub screens: Screens,
    pub suggestions: Suggestions,
    pub workings: Workings,
}

impl FromRef<App> for Latest {
    fn from_ref(app: &App) -> Latest {
        app.latest.clone()
    }
}

pub fn app(gate: Arc<Gate>, app: App) -> Router {
    Router::new()
        .route("/api/fleet", get(fleet))
        .route("/api/chat/{repo}/{id}", get(chat_page))
        .route("/api/screen/{repo}/{id}", get(screen))
        .route("/events", get(stream))
        .merge(crate::page::routes())
        .merge(crate::act_routes::routes())
        .fallback(not_found)
        .with_state(app)
        .layer(axum::middleware::from_fn_with_state(gate, check))
}

/// The snapshot as it is now.
async fn fleet(State(latest): State<Latest>) -> Response {
    let json = latest.borrow().json.clone();
    ([(header::CONTENT_TYPE, "application/json")], json).into_response()
}

/// A page of a chat: the last items, or those before `before`.
async fn chat_page(
    State(app): State<App>,
    Path((repo, id)): Path<(String, String)>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let target = match Target::new(&repo, &id, q.get("who").map(String::as_str)) {
        Ok(t) => t,
        Err(e) => return refused(StatusCode::BAD_REQUEST, e),
    };
    let snapshot: Value = serde_json::from_str(&app.latest.borrow().json).unwrap_or_default();
    let place = match chat::locate(&snapshot, &target) {
        Ok(p) => p,
        Err(Missing::Unknown(e)) => return refused(StatusCode::NOT_FOUND, e),
        Err(Missing::Wrong(e)) => return refused(StatusCode::BAD_REQUEST, e),
    };
    let before = q.get("before").cloned();
    let read = tokio::task::spawn_blocking(move || {
        let (path, source) = match place.find() {
            Ok(found) => found,
            Err(why) => return before.is_none().then(|| chat::answer(&place, Err(why), None)),
        };
        let page = app
            .transcripts
            .read_in(&path, source, &place.cwd)
            .page(before.as_deref())?;
        Some(chat::answer(&place, Ok(source), Some(page)))
    });
    match read.await {
        Ok(Some(answer)) => Json(answer).into_response(),
        Ok(None) => refused(StatusCode::NOT_FOUND, format!("no item {} in this chat", q["before"])),
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// The end of a pane's screen, read now: `{lines, at, prompt, error}`.
async fn screen(
    State(app): State<App>,
    Path((repo, id)): Path<(String, String)>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let target = match Target::new(&repo, &id, q.get("who").map(String::as_str)) {
        Ok(t) => t,
        Err(e) => return refused(StatusCode::BAD_REQUEST, e),
    };
    match tokio::task::spawn_blocking(move || app.screens.read(&target)).await {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(Missing::Unknown(e))) => refused(StatusCode::NOT_FOUND, e),
        Ok(Err(Missing::Wrong(e))) => refused(StatusCode::BAD_REQUEST, e),
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// `{error}`, for a request that can't be answered.
fn refused(status: StatusCode, error: String) -> Response {
    (status, Json(json!({ "error": error }))).into_response()
}

/// The event stream, with the chat `watch` names (`{repo}/{id}[/{who}]`), from the
/// offset `cursor` a page of it (of the transcript `transcript`, found as `source` says)
/// was read to, and with `screen=1` its pane's screen. A stream the browser opens again by itself sends the
/// `Last-Event-ID` it got to, which has all of that as it is now; one the page opens
/// has the last event's id, on whatever stream, as `last`: the chat's part of that may
/// be another chat's, so `cursor` says it.
async fn stream(State(app): State<App>, Query(q): Query<HashMap<String, String>>, headers: HeaderMap) -> Response {
    let again = headers
        .get("last-event-id")
        .and_then(|id| id.to_str().ok())
        .map(At::parse);
    let mut at = again
        .clone()
        .or_else(|| q.get("last").map(|id| At::parse(id)))
        .unwrap_or_default();
    let given = q.get("cursor").and_then(|c| c.parse().ok()).map(|cursor| Position {
        cursor,
        transcript: q.get("transcript").cloned().unwrap_or_default(),
        source: q.get("source").and_then(|w| Source::named(w)),
    });
    at.chat = again.and_then(|a| a.chat).or(given);
    let watch = q
        .get("watch")
        .and_then(|w| Target::watched(w))
        .map(|target| events::Watch {
            target,
            screen: q.get("screen").is_some_and(|s| s == "1"),
        });
    events::stream(app, watch, at).into_response()
}

/// Nothing here: a bare 404.
async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}
