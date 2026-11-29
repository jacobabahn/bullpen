use super::*;
use serde_json::json;

const SOCK: &str = "/s/web.sock";

/// What `tailscale serve status --json` says when another app has 443 and 8443, both
/// funneled, and 7448 for the tailnet.
fn others() -> Value {
    json!({
        "TCP": {"443": {"HTTPS": true}, "7448": {"HTTPS": true}, "8443": {"HTTPS": true}},
        "Web": {
            "box.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3100"}}},
            "box.ts.net:7448": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:8890"}}},
            "box.ts.net:8443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3200"}}},
        },
        "AllowFunnel": {"box.ts.net:443": true, "box.ts.net:8443": true},
    })
}

fn plan_for(status: &Value, port: u16) -> Plan {
    plan(&ports(status), port, Path::new(SOCK))
}

#[test]
fn nothing_served_is_the_line_to_run() {
    assert_eq!(plan_for(&json!({}), 443), Plan::Serve);
    assert_eq!(plan_for(&others(), 9000), Plan::Serve);
}

#[test]
fn a_port_another_app_has_and_funnels_moves_to_8444() {
    assert_eq!(
        plan_for(&others(), 443),
        Plan::Move {
            why: "Port 443 is taken: Tailscale serves http://127.0.0.1:3100 there, funneled (on the internet)".into(),
            funneled: true,
            to: 8444,
            served: false,
        }
    );
    match plan_for(&others(), 7448) {
        Plan::Move {
            funneled: false,
            to: 8444,
            served: false,
            why,
        } => assert!(why.contains("http://127.0.0.1:8890"), "{why}"),
        p => panic!("{p:?}"),
    }
}

#[test]
fn the_spare_port_skips_those_in_use() {
    let mut s = others();
    s["TCP"]["8444"] = json!({"HTTPS": true});
    s["Web"]["box.ts.net:8444"] = json!({"Handlers": {"/": {"Proxy": "http://127.0.0.1:1"}}});
    s["TCP"]["8445"] = json!({"TCPForward": "127.0.0.1:22"});
    s["AllowFunnel"]["box.ts.net:8446"] = json!(true);
    match plan_for(&s, 8444) {
        Plan::Move { to: 8447, why, .. } => assert!(why.contains("Port 8444 is taken"), "{why}"),
        p => panic!("{p:?}"),
    }
    let p = ports(&s);
    assert_eq!(
        p[&8445].handlers,
        [(String::new(), "a TCP forward to 127.0.0.1:22".to_string())]
    );
    assert!(p[&8446].funneled && p[&8446].handlers.is_empty());
}

#[test]
fn this_socket_already_there_is_nothing_to_run() {
    let mut s = others();
    s["TCP"]["8444"] = json!({"HTTPS": true});
    s["Web"]["box.ts.net:8444"] = json!({"Handlers": {"/": {"Proxy": format!("unix:{SOCK}")}}});
    assert_eq!(plan_for(&s, 8444), Plan::Already);
    // a foreground `tailscale serve` counts too
    let fg = json!({"Foreground": {"abc": {"Web": {"box.ts.net:443": {"Handlers": {"/": {"Proxy": format!("unix:{SOCK}")}}}}}}});
    assert_eq!(plan_for(&fg, 443), Plan::Already);
}

#[test]
fn this_socket_already_on_another_port_is_the_one_suggested() {
    let mut s = others();
    s["TCP"]["8444"] = json!({"HTTPS": true});
    s["Web"]["box.ts.net:8444"] = json!({"Handlers": {"/": {"Proxy": "http://127.0.0.1:1"}}});
    s["TCP"]["9000"] = json!({"HTTPS": true});
    s["Web"]["box.ts.net:9000"] = json!({"Handlers": {"/": {"Proxy": format!("unix:{SOCK}")}}});
    match plan_for(&s, 443) {
        Plan::Move {
            to: 9000, served: true, ..
        } => {}
        p => panic!("{p:?}"),
    }
    // not when it's funneled there too
    s["AllowFunnel"]["box.ts.net:9000"] = json!(true);
    match plan_for(&s, 443) {
        Plan::Move {
            to: 8445,
            served: false,
            ..
        } => {}
        p => panic!("{p:?}"),
    }
}

#[test]
fn a_port_used_with_no_handler_is_taken_not_funneled() {
    let s = json!({"TCP": {"8444": {"HTTPS": true}}});
    assert_eq!(
        plan_for(&s, 8444),
        Plan::Move {
            why: "Port 8444 is taken: Tailscale uses it".into(),
            funneled: false,
            to: 8445,
            served: false,
        }
    );
}

#[test]
fn this_socket_funneled_is_refused() {
    let mut s = json!({"Web": {"box.ts.net:443": {"Handlers": {"/": {"Proxy": format!("unix:{SOCK}")}}}}});
    s["AllowFunnel"] = json!({"box.ts.net:443": true});
    match plan_for(&s, 443) {
        Plan::Move {
            funneled: true,
            to: 8444,
            served: false,
            why,
        } => assert!(
            why.contains("serves this socket on port 443, but it's funneled"),
            "{why}"
        ),
        p => panic!("{p:?}"),
    }
}

#[test]
fn the_line_has_sudo_on_linux_alone() {
    let line = |linux, port| serve_line_on(linux, port, Path::new(SOCK));
    assert_eq!(line(true, 443), "sudo tailscale serve --bg unix:/s/web.sock");
    assert_eq!(
        line(true, 8444),
        "sudo tailscale serve --bg --https=8444 unix:/s/web.sock"
    );
    assert_eq!(line(false, 443), "tailscale serve --bg unix:/s/web.sock");
    assert_eq!(line(false, 8444), "tailscale serve --bg --https=8444 unix:/s/web.sock");
    assert_eq!(serve_line(443, Path::new(SOCK)), line(cfg!(target_os = "linux"), 443));
}

#[test]
fn it_says_what_to_run_and_never_funnel() {
    let sock = Path::new(SOCK);
    let say = |plan, port| say(plan, "box.ts.net", port, sock, "ann@x.com").join("\n");
    let free = say(Ok(Plan::Serve), 443);
    assert!(free.contains(&format!("\n  {}\n", serve_line(443, sock))), "{free}");
    assert!(
        free.ends_with("then open https://box.ts.net/ (for ann@x.com)"),
        "{free}"
    );
    let free = say(Ok(Plan::Serve), 8444);
    assert!(free.contains(&format!("\n  {}\n", serve_line(8444, sock))), "{free}");
    assert!(free.contains("https://box.ts.net:8444/"), "{free}");
    let there = say(Ok(Plan::Already), 8444);
    assert!(
        there.contains("nothing to run") && !there.contains("tailscale serve --bg"),
        "{there}"
    );
    let moved = say(Ok(plan_for(&others(), 443)), 443);
    for line in [
        "refuses a funneled port",
        "\n  bullpen config --global --web-port 8444\n",
        &format!("\n  {}\n", serve_line(8444, sock)),
        "https://box.ts.net:8444/",
    ] {
        assert!(moved.contains(line), "{line:?} in {moved}");
    }
    let elsewhere = say(
        Ok(Plan::Move {
            why: "Port 443 is taken".into(),
            funneled: false,
            to: 9000,
            served: true,
        }),
        443,
    );
    assert!(elsewhere.contains("already serves it on port 9000"), "{elsewhere}");
    assert!(
        elsewhere.contains("\n  bullpen config --global --web-port 9000\n"),
        "{elsewhere}"
    );
    assert!(!elsewhere.contains("tailscale serve --bg"), "{elsewhere}");
    let unread = say(Err("`tailscale serve status --json`: no such file".into()), 443);
    assert!(
        unread.starts_with("Couldn't read what Tailscale serves (`tailscale"),
        "{unread}"
    );
    assert!(unread.contains(&format!("\n  {}\n", serve_line(443, sock))), "{unread}");
    for said in [free, there, moved, elsewhere, unread] {
        assert!(!said.contains("tailscale funnel"), "{said}");
    }
}
