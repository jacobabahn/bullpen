//! bullpen desktop: a window on `bullpen web`, on Rune. The sidebar has every repository's
//! coordinators and tasks, the main part the open one's chat with a message box under it,
//! both kept up to date by the server's event stream (docs/desktop.md).

mod acts;
mod app;
mod carry;
mod chat;
mod code;
mod diff;
mod dock;
mod fold;
mod html;
mod marks;
mod model;
mod net;
mod order;
mod prompt;
mod rows;
mod sections;
mod send;
mod settings;
mod side;
mod sse;
mod strip;
mod suggest;
mod theme;
mod tour;
mod tour_end;
mod tour_view;
mod touring;
mod width;
mod words;

use rune::{AppSpec, Cx, El, row};

use app::App;

const SERVER: &str = "https://m7.tail745af4.ts.net:8445";

fn server() -> String {
    let args: Vec<String> = std::env::args().collect();
    if let Some(url) = args.iter().position(|a| a == "--server").and_then(|i| args.get(i + 1)) {
        return url.clone();
    }
    if let Some(url) = args.iter().find_map(|a| a.strip_prefix("--server=")) {
        return url.to_string();
    }
    std::env::var("BULLPEN_DESKTOP_SERVER")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| SERVER.to_string())
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let dark = cx.system_dark();
    let p = theme::pal(dark);
    let kit = &s.kits[usize::from(dark)];
    let (window, _) = cx.window_size();
    row()
        .w_full()
        .h_full()
        .fill(p.page)
        .child(side::view(s, &p, cx.titlebar_inset(), window))
        .child(chat::view(s, &p, kit))
        .children(strip::overlays(s, &p))
}

fn main() {
    let base = server();
    let spec = AppSpec {
        setup: Some(app::setup),
        poll: Some(app::poll),
        on_key: Some(app::key),
        ..AppSpec::new("bullpen", (1180.0, 760.0), || unreachable!(), view)
    };
    let app = rune::App::new(spec);
    let handle = app.handle();
    app.init(move || App {
        width: width::Width::kept_in(settings::path()),
        order: order::Order::kept_in(settings::path()),
        tour: tour::Tours::kept_in(settings::path()),
        ..App::new(base)
    })
    .on_ready(move |_| handle.update(|s, _| s.connect()))
    .run();
}
