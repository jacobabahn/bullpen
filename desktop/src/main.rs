//! bullpen desktop: a window on `bullpen web`, on Rune. The sidebar has every repository's
//! coordinators and tasks, the main part the open one's chat with a message box under it,
//! both kept up to date by the server's event stream (docs/desktop.md).

mod acts;
mod agents;
mod agents_view;
mod app;
mod carry;
mod chat;
mod code;
mod diff;
mod dock;
mod fold;
mod html;
mod items;
mod jump;
mod jump_view;
mod keylist;
mod keys;
mod marks;
mod model;
mod net;
mod news;
mod news_view;
mod order;
mod prompt;
mod rows;
mod sections;
mod send;
mod settings;
mod side;
mod side_keys;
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

use rune::{AppSpec, Chrome, Cx, El, row};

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
    let (window, height) = cx.window_size();
    let covered = s.jump.on || s.list.on;
    let under = |e: El| if covered { e.inert() } else { e };
    row()
        .w_full()
        .h_full()
        .fill(p.page)
        .child(under(side::view(s, &p, cx.titlebar_inset(), window)))
        .child(under(chat::view(s, &p, kit)))
        .children(strip::overlays(s, &p).into_iter().map(under))
        .children(agents_view::card(s, &p, window).map(under))
        .children(jump_view::view(s, &p, (window, height)))
        .children(keylist::view(s, &p, (window, height)))
}

fn main() {
    let base = server();
    let spec = AppSpec {
        setup: Some(app::setup),
        poll: Some(app::poll),
        ..AppSpec::new("bullpen", (1180.0, 760.0), || unreachable!(), view)
    };
    let lights = Chrome {
        traffic_lights: Some(side::LIGHTS),
        ..Chrome::DEFAULT
    };
    let app = rune::App::new(spec).chrome(lights).on_key_capture(keys::capture);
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
