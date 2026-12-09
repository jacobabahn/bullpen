//! The page's files (page/), compiled in, and the screen's stylesheet, made by screen.rs:
//! each is served at its own name, the page itself at `/`. A script is added by writing
//! it, naming it here and in index.html. Also the page's version, made from those files:
//! index.html has the one it was served with, and each event stream says the server's, so
//! an open page knows when there's another (page/update.js). And its icons (docs/web.md,
//! Icons): favicon.svg, and the PNGs and the ICO that web/icons/make.py draws, among them
//! `/favicon.ico`, which browsers ask for unbidden.

use crate::routes::App;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::sync::OnceLock;

const HTML: &str = "text/html; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
pub const SVG: &str = "image/svg+xml";
const PNG: &str = "image/png";
const ICO: &str = "image/x-icon";

/// Each file: where it's served, its type and its text.
const FILES: &[(&str, &str, &str)] = &[
    ("/", HTML, include_str!("page/index.html")),
    ("/app.css", CSS, include_str!("page/app.css")),
    ("/rows.css", CSS, include_str!("page/rows.css")),
    ("/cards.css", CSS, include_str!("page/cards.css")),
    ("/mission.css", CSS, include_str!("page/mission.css")),
    ("/panels.css", CSS, include_str!("page/panels.css")),
    ("/agents.css", CSS, include_str!("page/agents.css")),
    ("/themes.css", CSS, include_str!("page/themes.css")),
    ("/themes.js", JS, include_str!("page/themes.js")),
    ("/base.js", JS, include_str!("page/base.js")),
    ("/width.js", JS, include_str!("page/width.js")),
    ("/bars.js", JS, include_str!("page/bars.js")),
    ("/lanes.js", JS, include_str!("page/lanes.js")),
    ("/sections.js", JS, include_str!("page/sections.js")),
    ("/side.js", JS, include_str!("page/side.js")),
    ("/agents.js", JS, include_str!("page/agents.js")),
    ("/subcard.js", JS, include_str!("page/subcard.js")),
    ("/order.js", JS, include_str!("page/order.js")),
    ("/chat.js", JS, include_str!("page/chat.js")),
    ("/news.js", JS, include_str!("page/news.js")),
    ("/head.js", JS, include_str!("page/head.js")),
    ("/strip.js", JS, include_str!("page/strip.js")),
    ("/stream.js", JS, include_str!("page/stream.js")),
    ("/act.js", JS, include_str!("page/act.js")),
    ("/confirm.js", JS, include_str!("page/confirm.js")),
    ("/handoff.js", JS, include_str!("page/handoff.js")),
    ("/drawers.js", JS, include_str!("page/drawers.js")),
    ("/tour.js", JS, include_str!("page/tour.js")),
    ("/sends.js", JS, include_str!("page/sends.js")),
    ("/steer.js", JS, include_str!("page/steer.js")),
    ("/cards.js", JS, include_str!("page/cards.js")),
    ("/composer.js", JS, include_str!("page/composer.js")),
    ("/suggest.js", JS, include_str!("page/suggest.js")),
    ("/working.js", JS, include_str!("page/working.js")),
    ("/term.js", JS, include_str!("page/term.js")),
    ("/inbox.js", JS, include_str!("page/inbox.js")),
    ("/chief.js", JS, include_str!("page/chief.js")),
    ("/mission.js", JS, include_str!("page/mission.js")),
    ("/tabs.js", JS, include_str!("page/tabs.js")),
    ("/panels.js", JS, include_str!("page/panels.js")),
    ("/jump.js", JS, include_str!("page/jump.js")),
    ("/keys.js", JS, include_str!("page/keys.js")),
    ("/update.js", JS, include_str!("page/update.js")),
    ("/app.js", JS, include_str!("page/app.js")),
    ("/favicon.svg", SVG, include_str!("page/favicon.svg")),
];

const IMAGES: &[(&str, &str, &[u8])] = &[
    ("/favicon-32.png", PNG, include_bytes!("page/favicon-32.png")),
    ("/favicon.ico", ICO, include_bytes!("page/favicon.ico")),
    (
        "/apple-touch-icon.png",
        PNG,
        include_bytes!("page/apple-touch-icon.png"),
    ),
];

/// The routes of the page's files.
pub fn routes() -> Router<App> {
    let css = Router::new().route("/screen.css", get(screen_css));
    let images = IMAGES.iter().fold(css, |r, &(path, kind, bytes)| {
        r.route(
            path,
            get(move || async move { ([(header::CONTENT_TYPE, kind)], bytes) }),
        )
    });
    FILES.iter().fold(images, |r, &(path, kind, text)| {
        let text = text.replace("{{version}}", version()); // index.html's
        r.route(path, get(move || async move { ([(header::CONTENT_TYPE, kind)], text) }))
    })
}

/// The version of the page this program serves: another only when a file of page/ is.
pub fn version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        let texts = FILES.iter().map(|&(path, _, text)| (path, text.as_bytes()));
        let images = IMAGES.iter().map(|&(path, _, bytes)| (path, bytes));
        version_of(texts.chain(images).collect())
    })
}

/// The 64-bit FNV-1a hash of each file's name and bytes, in their names' order. (Rust's own
/// hasher may change with the compiler, and so would the version.)
fn version_of(mut files: Vec<(&str, &[u8])>) -> String {
    files.sort();
    let bytes = files
        .iter()
        .flat_map(|(path, bytes)| [path.as_bytes(), b"\0", bytes, b"\0"])
        .flatten()
        .copied();
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// The classes of a pane's screen, made once.
async fn screen_css() -> Response {
    static TEXT: OnceLock<String> = OnceLock::new();
    let text = TEXT.get_or_init(crate::screen::css).clone();
    ([(header::CONTENT_TYPE, CSS)], text).into_response()
}

#[cfg(test)]
#[path = "tests/test_page.rs"]
mod tests;
