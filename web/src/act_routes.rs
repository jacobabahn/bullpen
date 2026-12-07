//! The routes that act, and those the page reads before it acts (docs/prd/web.md,
//! Routes): `POST /api/act/{repo}/{id}/{action}` (act.rs runs its command), the chief's,
//! `POST /api/act/chief/{action}` and its asks' answers (chief.rs), Keep and Drop on a
//! backlog item (`POST /api/later/{repo}/{item}/{keep|drop}`), Clear on a usage limit
//! (`POST /api/limit/{scope}/clear`), the prompt a
//! watched agent is at, a task's diff and its tour. Each is a few lines over act.rs,
//! prompt.rs and diff.rs, behind the checks in auth.rs like every route.

use crate::act::{self, Runner, Whose};
use crate::chief;
use crate::diff;
use crate::markdown;
use crate::prompt;
use crate::routes::App;
use crate::sends::{self, Answer, Post, Taken};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/prompt/{repo}/{id}", get(read_prompt))
        .route("/api/prompt/chief", get(read_chief_prompt))
        .route("/api/diff/{repo}/{id}", get(read_diff))
        .route("/api/tour/{repo}/{id}", get(read_tour))
        .route("/api/act/{repo}/{id}/{action}", post(act)) // its own prefix: no read can take it
        .route("/api/later/{repo}/{item}/{action}", post(later))
        .route("/api/limit/{scope}/{action}", post(limit))
        .route("/api/act/chief/{action}", post(act_chief))
        .route("/api/act/chief/asks/{ask}/{answer}", post(answer_ask))
}

fn refused(status: StatusCode, error: impl Into<String>) -> Response {
    Answer::refused(status, error).into_response()
}

/// Whom a route names, from the snapshot now (the chief even before it starts); else a 404.
fn named(app: &App, repo: &str, id: &str) -> Result<Whose, Answer> {
    let snapshot: Value = serde_json::from_str(&app.latest.borrow().json).unwrap_or_default();
    if repo.is_empty() && id == "chief" {
        return Ok(chief::whose(&snapshot, app.runner.state()));
    }
    act::whose(&snapshot, repo, id)
        .ok_or_else(|| Answer::refused(StatusCode::NOT_FOUND, format!("no task or coordinator {id} in {repo}")))
}

fn aimed(app: &App, repo: &str, id: &str, action: &str, body: &Value) -> Result<(Whose, Vec<String>), Answer> {
    if action == "up" {
        let snapshot: Value = serde_json::from_str(&app.latest.borrow().json).unwrap_or_default();
        if let Some((w, session)) = act::whose_up(&snapshot, repo, id) {
            return Ok((w, act::up(session)));
        }
    }
    let w = named(app, repo, id)?;
    let args = act::command(action, &w, body).map_err(|e| Answer::refused(StatusCode::BAD_REQUEST, e))?;
    Ok((w, args))
}

/// Run `bullpen ARGS` where w is, off the server's threads.
async fn run(runner: &Arc<Runner>, w: &Whose, args: Vec<String>) -> act::Said {
    let (runner, root) = (runner.clone(), w.root.clone());
    let ran = tokio::task::spawn_blocking(move || runner.run(&root, &args)).await;
    ran.unwrap_or_else(|e| act::Said {
        maybe: true,
        ..act::said(false, "", &e.to_string())
    })
}

/// An action: its command, one at a time per task. A quick one answers with what it
/// said; a slow one answers `{ok, running: true, act}` now, and a `done` event with that
/// `act` later.
async fn act(
    State(app): State<App>,
    Path((repo, id, action)): Path<(String, String, String)>,
    Json(body): Json<Value>,
) -> Response {
    act_on(app, repo, id, action, body).await
}

async fn act_chief(State(app): State<App>, Path(action): Path<String>, Json(body): Json<Value>) -> Response {
    act_on(app, String::new(), "chief".into(), action, body).await
}

async fn act_on(app: App, repo: String, id: String, action: String, body: Value) -> Response {
    if sends::is(&action) {
        // a task of its own: a request that's dropped (its connection lost) stops nothing
        let sent = tokio::spawn(send(app, repo, id, action, body)).await;
        let sent = sent.unwrap_or_else(|_| Answer::unknown("bullpen web failed while this was being sent"));
        return sent.into_response();
    }
    let (w, args) = match aimed(&app, &repo, &id, &action, &body) {
        Ok(a) => a,
        Err(a) => return a.into_response(),
    };
    let claim = match app.runner.claim(&w.key(), &action) {
        Ok(c) => c,
        Err(e) => return refused(StatusCode::CONFLICT, e),
    };
    if act::slow(&action) {
        let runner = app.runner.clone();
        let name = runner.name();
        let answer = json!({"ok": true, "running": true, "act": name});
        tokio::task::spawn_blocking(move || {
            let said = act::told(&action, runner.run(&w.root, &args));
            drop(claim); // free before the event: the page may act again on hearing it
            runner.finished(&name, &w.repo, &w.id, &action, &said);
        });
        return Json(answer).into_response();
    }
    let said = run(&app.runner, &w, args).await;
    drop(claim);
    if said.ok {
        app.workings.typed(&w.repo, &w.id);
    }
    Json(said.json()).into_response()
}

async fn later(State(app): State<App>, Path((repo, item, action)): Path<(String, String, String)>) -> Response {
    let args = match act::later(&item, &action) {
        Ok(a) => a,
        Err(e) => return refused(StatusCode::BAD_REQUEST, e),
    };
    let snapshot: Value = serde_json::from_str(&app.latest.borrow().json).unwrap_or_default();
    let Some(w) = act::whose_item(&snapshot, &repo, &item) else {
        return refused(StatusCode::NOT_FOUND, format!("no repository {repo}"));
    };
    let claim = match app.runner.claim(&w.key(), &action) {
        Ok(c) => c,
        Err(e) => return refused(StatusCode::CONFLICT, e),
    };
    let said = run(&app.runner, &w, args).await;
    drop(claim);
    Json(said.json()).into_response()
}

async fn limit(State(app): State<App>, Path((scope, action)): Path<(String, String)>) -> Response {
    let args = match act::limit(&scope, &action) {
        Ok(a) => a,
        Err(e) => return refused(StatusCode::BAD_REQUEST, e),
    };
    let snapshot: Value = serde_json::from_str(&app.latest.borrow().json).unwrap_or_default();
    let Some(w) = act::whose_limit(&snapshot, &scope) else {
        return refused(StatusCode::NOT_FOUND, "no repository: bullpen knows none to run it in");
    };
    let claim = match app.runner.claim(&w.key(), &action) {
        Ok(c) => c,
        Err(e) => return refused(StatusCode::CONFLICT, e),
    };
    let said = run(&app.runner, &w, args).await;
    drop(claim);
    Json(said.json()).into_response()
}

/// A message: run the first time its ID comes, and answered as it was then any other time.
async fn send(app: App, repo: String, id: String, action: String, body: Value) -> Answer {
    let post = match Post::new(&action, &repo, &id, &body) {
        Ok(p) => p,
        Err(a) => return a,
    };
    let text = body["text"].as_str().unwrap_or("");
    let taken = post.id.as_ref().map(|id| app.sends.take(id, &post, text));
    let end = match taken {
        None => None,
        Some(Taken::First(end)) => Some(end),
        Some(Taken::Again(ended)) => {
            app.sends.note(&post, "again");
            return sends::answered(ended).await;
        }
        Some(Taken::Other) => {
            app.sends.note(&post, "refused");
            return Answer::refused(StatusCode::CONFLICT, "its ID is another message's: nothing was sent");
        }
        Some(Taken::Cant(why)) => {
            app.sends.note(&post, "refused");
            return Answer::refused(StatusCode::INTERNAL_SERVER_ERROR, why);
        }
    };
    let answer = run_send(&app, &repo, &id, &action, &body).await;
    app.sends.note_answer(&post, &answer);
    if let Some(end) = end {
        end.say(&answer);
    }
    answer
}

async fn run_send(app: &App, repo: &str, id: &str, action: &str, body: &Value) -> Answer {
    let w = match named(app, repo, id) {
        Ok(w) => w,
        Err(a) => return a,
    };
    let args = match act::command(action, &w, body) {
        Ok(a) => a,
        Err(e) => return Answer::refused(StatusCode::BAD_REQUEST, e),
    };
    let claim = match app.runner.claim(&w.key(), action) {
        Ok(c) => c,
        Err(e) => return Answer::refused(StatusCode::CONFLICT, e),
    };
    let said = run(&app.runner, &w, args).await;
    drop(claim);
    if said.ok {
        app.workings.typed(&w.repo, &w.id);
    }
    match said.maybe {
        true => Answer::unknown(&said.error),
        false => Answer {
            status: 200,
            body: said.json(),
        },
    }
}

async fn answer_ask(
    State(app): State<App>,
    Path((ask, answer)): Path<(String, String)>,
    _body: Json<Value>,
) -> Response {
    let args = match chief::answer(&ask, &answer) {
        Ok(a) => a,
        Err(e) => return refused(StatusCode::BAD_REQUEST, e),
    };
    let w = match named(&app, "", "chief") {
        Ok(w) => Whose { id: ask.clone(), ..w },
        Err(a) => return a.into_response(),
    };
    let claim = match app.runner.claim(&w.key(), &answer) {
        Ok(c) => c,
        Err(e) => return refused(StatusCode::CONFLICT, e),
    };
    if answer == "yes" {
        let runner = app.runner.clone();
        let name = runner.name();
        let reply = json!({"ok": true, "running": true, "act": name});
        tokio::task::spawn_blocking(move || {
            let said = runner.run(&w.root, &args);
            drop(claim);
            runner.finished(&name, "", &ask, "yes", &said);
        });
        return Json(reply).into_response();
    }
    let said = run(&app.runner, &w, args).await;
    drop(claim);
    Json(said.json()).into_response()
}

async fn read_chief_prompt(State(app): State<App>) -> Response {
    match named(&app, "", "chief") {
        Ok(w) => Json(prompt::read(&app.runner, &w).await).into_response(),
        Err(a) => a.into_response(),
    }
}

/// The prompt it's at now: the card, or null.
async fn read_prompt(State(app): State<App>, Path((repo, id)): Path<(String, String)>) -> Response {
    match named(&app, &repo, &id) {
        Ok(w) => Json(prompt::read(&app.runner, &w).await).into_response(),
        Err(a) => a.into_response(),
    }
}

/// `bullpen diff ID`: its files and their hunks.
async fn read_diff(State(app): State<App>, Path((repo, id)): Path<(String, String)>) -> Response {
    let w = match named(&app, &repo, &id) {
        Ok(w) => w,
        Err(a) => return a.into_response(),
    };
    let said = run(&app.runner, &w, vec!["diff".into(), id]).await;
    if !said.ok {
        return refused(StatusCode::CONFLICT, said.error);
    }
    Json(diff::parse(&said.out)).into_response()
}

/// `bullpen tour ID --show --json`, or with `step`, that step with its hunks.
async fn read_tour(
    State(app): State<App>,
    Path((repo, id)): Path<(String, String)>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let w = match named(&app, &repo, &id) {
        Ok(w) => w,
        Err(a) => return a.into_response(),
    };
    let step = q
        .get("step")
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()));
    let mut args = vec!["tour".to_string(), id, "--json".into()];
    match step {
        Some(n) => args.extend(["--step".into(), n.clone()]),
        None => args.push("--show".into()),
    }
    let said = run(&app.runner, &w, args).await;
    if !said.ok {
        return refused(StatusCode::CONFLICT, said.error);
    }
    match serde_json::from_str::<Value>(&said.out) {
        Ok(v) => Json(tour(v)).into_response(),
        Err(e) => refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("bullpen tour said something else: {e}"),
        ),
    }
}

/// A tour as the page reads it: each note as HTML (`html`, from markdown.rs) in place of
/// its Markdown, each check as HTML too (`check_html`, beside its text, which an Ask
/// quotes), a step's patch as hunks (`change`, diff.rs), and not the tour file's path.
pub fn tour(mut v: Value) -> Value {
    fn html(o: &mut serde_json::Map<String, Value>) {
        let md = |v: &Value| json!(markdown::html(v.as_str().unwrap_or("")));
        if let Some(note) = o.remove("note") {
            o.insert("html".into(), md(&note));
        }
        if let Some(check) = o.get("check") {
            let shown = md(check);
            o.insert("check_html".into(), shown);
        }
    }
    if let Some(o) = v.as_object_mut() {
        o.remove("path");
        if let Some(d) = o.remove("diff") {
            o.insert("change".into(), diff::parse(d.as_str().unwrap_or("")));
        }
        if o.contains_key("note") {
            html(o);
        }
        for st in o.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(st) = st.as_object_mut() {
                html(st);
            }
        }
    }
    v
}

#[cfg(test)]
#[path = "tests/test_act_routes.rs"]
mod tests;
