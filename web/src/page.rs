//! The page's files (page/), compiled in, and the screen's stylesheet, made by screen.rs:
//! each is served at its own name, the page itself at `/`. A script is added by writing
//! it, naming it here and in index.html.

use crate::routes::App;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::sync::OnceLock;

const HTML: &str = "text/html; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";

/// Each file: where it's served, its type and its text.
const FILES: &[(&str, &str, &str)] = &[
    ("/", HTML, include_str!("page/index.html")),
    ("/app.css", CSS, include_str!("page/app.css")),
    ("/themes.css", CSS, include_str!("page/themes.css")),
    ("/themes.js", JS, include_str!("page/themes.js")),
    ("/base.js", JS, include_str!("page/base.js")),
    ("/width.js", JS, include_str!("page/width.js")),
    ("/sections.js", JS, include_str!("page/sections.js")),
    ("/side.js", JS, include_str!("page/side.js")),
    ("/order.js", JS, include_str!("page/order.js")),
    ("/chat.js", JS, include_str!("page/chat.js")),
    ("/head.js", JS, include_str!("page/head.js")),
    ("/strip.js", JS, include_str!("page/strip.js")),
    ("/stream.js", JS, include_str!("page/stream.js")),
    ("/act.js", JS, include_str!("page/act.js")),
    ("/drawers.js", JS, include_str!("page/drawers.js")),
    ("/sends.js", JS, include_str!("page/sends.js")),
    ("/cards.js", JS, include_str!("page/cards.js")),
    ("/composer.js", JS, include_str!("page/composer.js")),
    ("/suggest.js", JS, include_str!("page/suggest.js")),
    ("/term.js", JS, include_str!("page/term.js")),
    ("/jump.js", JS, include_str!("page/jump.js")),
    ("/keys.js", JS, include_str!("page/keys.js")),
    ("/app.js", JS, include_str!("page/app.js")),
];

/// The routes of the page's files.
pub fn routes() -> Router<App> {
    let css = Router::new().route("/screen.css", get(screen_css));
    FILES.iter().fold(css, |r, &(path, kind, text)| {
        r.route(path, get(move || async move { ([(header::CONTENT_TYPE, kind)], text) }))
    })
}

/// The classes of a pane's screen, made once.
async fn screen_css() -> Response {
    static TEXT: OnceLock<String> = OnceLock::new();
    let text = TEXT.get_or_init(crate::screen::css).clone();
    ([(header::CONTENT_TYPE, CSS)], text).into_response()
}
