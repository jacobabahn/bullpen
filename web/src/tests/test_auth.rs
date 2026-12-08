use super::*;
use serde_json::json;

fn gate() -> Gate {
    on_port(443)
}

fn on_port(port: u16) -> Gate {
    Gate {
        users: vec!["ann@example.com".into()],
        host: "box.tail1.ts.net".into(),
        port,
        log: PathBuf::from("/nonexistent/web.log"),
    }
}

fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (k, v) in pairs {
        h.append(*k, HeaderValue::from_str(v).unwrap());
    }
    h
}

/// What `tailscale serve` sends the socket for a browser asking for the page.
const OK: [(&str, &str); 3] = [
    (LOGIN, "ann@example.com"),
    ("host", "localhost"),
    (FORWARDED_HOST, "box.tail1.ts.net"),
];

#[test]
fn a_get_needs_a_login_it_names_and_its_host() {
    let g = gate();
    assert_eq!(g.refusal(&Method::GET, &headers(&OK)), None);
    assert_eq!(
        g.refusal(
            &Method::GET,
            &headers(&[
                (LOGIN, "ANN@example.com"),
                OK[1],
                (FORWARDED_HOST, "Box.tail1.ts.net:443")
            ])
        ),
        None
    );
    assert!(g
        .refusal(&Method::GET, &headers(&OK[1..]))
        .unwrap()
        .contains("no Tailscale login"));
    let other = g
        .refusal(&Method::GET, &headers(&[(LOGIN, "bob@example.com"), OK[1], OK[2]]))
        .unwrap();
    assert!(other.contains("bob@example.com isn't one of web_users"), "{other}");
    let host = g
        .refusal(
            &Method::GET,
            &headers(&[OK[0], OK[1], (FORWARDED_HOST, "evil.example")]),
        )
        .unwrap();
    assert!(
        host.contains("forwarded host \"evil.example\" isn't box.tail1.ts.net"),
        "{host}"
    );
}

#[test]
fn the_host_is_localhost_and_the_name_is_forwarded_once() {
    let g = gate();
    let why = |pairs: &[(&'static str, &str)]| {
        let mut all = vec![OK[0]];
        all.extend(pairs);
        g.refusal(&Method::GET, &headers(&all)).unwrap_or_default()
    };
    let name = (FORWARDED_HOST, "box.tail1.ts.net");
    let local = ("host", "localhost");
    assert_eq!(why(&[local, name]), "");
    assert!(why(&[local]).contains("no forwarded host isn't"));
    for forwarded in [
        "",
        "localhost",
        "box.tail1.ts.net, evil.example",
        "evil.example, box.tail1.ts.net",
        "box.tail1.ts.net,",
        "box.tail1.ts.net:443, box.tail1.ts.net:443",
        "box.tail1.ts.net.evil.example",
        "user@box.tail1.ts.net",
        "https://box.tail1.ts.net",
    ] {
        assert!(!why(&[local, (FORWARDED_HOST, forwarded)]).is_empty(), "{forwarded}");
    }
    // sent twice, whether the same or not, and in either order
    for other in ["box.tail1.ts.net", "evil.example"] {
        assert!(!why(&[local, name, (FORWARDED_HOST, other)]).is_empty(), "{other}");
        assert!(!why(&[local, (FORWARDED_HOST, other), name]).is_empty(), "{other}");
    }
    // the page's own name isn't what `tailscale serve` sends a socket
    for host in [
        "box.tail1.ts.net",
        "evil.example",
        "localhost:443",
        "localhost.",
        "LOCALHOST",
        "127.0.0.1",
        "",
    ] {
        let said = why(&[("host", host), name]);
        assert!(
            said.contains(&format!("host {host:?}, not the \"localhost\"")),
            "{said}"
        );
    }
    assert!(why(&[name]).contains("no host, not the"));
    assert!(why(&[local, local, name]).contains("host \"localhost\", \"localhost\", not"));
}

#[test]
fn a_funneled_request_is_refused_whatever_else_it_has() {
    let g = gate();
    for value in ["?1", "?0", ""] {
        let mut h = OK.to_vec();
        h.push((FUNNELED, value));
        for method in [Method::GET, Method::HEAD, Method::POST] {
            assert!(g.refusal(&method, &headers(&h)).unwrap().contains("funneled"));
        }
    }
    // (Tailscale gives it no login, but that isn't why)
    assert!(g
        .refusal(&Method::GET, &headers(&[(FUNNELED, "?1")]))
        .unwrap()
        .contains("funneled"));
}

#[test]
fn the_host_has_the_pages_port_left_out_only_on_443() {
    let get = |g: &Gate, host: &str| g.refusal(&Method::GET, &headers(&[OK[0], OK[1], (FORWARDED_HOST, host)]));
    let g = on_port(8444);
    assert_eq!(get(&g, "box.tail1.ts.net:8444"), None);
    assert_eq!(get(&g, "Box.tail1.ts.net.:8444"), None);
    let bare = get(&g, "box.tail1.ts.net").unwrap();
    assert!(bare.contains("isn't box.tail1.ts.net:8444"), "{bare}");
    assert!(get(&g, "box.tail1.ts.net:443").is_some());
    assert!(get(&g, "box.tail1.ts.net:8445").is_some());
    let g = gate();
    assert!(get(&g, "box.tail1.ts.net:8444").is_some());
    assert!(get(&g, "box.tail1.ts.net:").is_some());
    assert!(get(&g, "box.tail1.ts.net:443x").is_some());
}

#[test]
fn a_web_host_with_a_port_is_its_name_and_port() {
    assert_eq!(split_port("box.ts.net:8444"), ("box.ts.net", Some(8444)));
    assert_eq!(split_port("box.ts.net"), ("box.ts.net", None));
    assert_eq!(split_port("box.ts.net:99999"), ("box.ts.net:99999", None));
    assert_eq!(split_port("box.ts.net:+1"), ("box.ts.net:+1", None));
    assert_eq!(address("box.ts.net", 443), "box.ts.net");
    assert_eq!(address("box.ts.net", 8444), "box.ts.net:8444");
}

#[test]
fn the_origin_has_the_pages_port() {
    let post = |g: &Gate, origin: &str| {
        let mut h = vec![
            (LOGIN, "ann@example.com"),
            ("host", "localhost"),
            (FORWARDED_HOST, "box.tail1.ts.net:8444"),
            ("content-type", "application/json"),
            ("x-bullpen", "1"),
        ];
        h.push(("origin", origin));
        g.refusal(&Method::POST, &headers(&h))
    };
    let g = on_port(8444);
    assert_eq!(post(&g, "https://box.tail1.ts.net:8444"), None);
    assert!(post(&g, "https://box.tail1.ts.net").is_some());
    assert!(post(&g, "http://box.tail1.ts.net:8444").is_some());
    assert!(post(&g, "https://evil.example:8444").is_some());
}

#[test]
fn a_post_must_be_the_pages_own() {
    let g = gate();
    let mut ok = OK.to_vec();
    ok.extend([
        ("content-type", "application/json"),
        ("x-bullpen", "1"),
        ("sec-fetch-site", "same-origin"),
    ]);
    assert_eq!(g.refusal(&Method::POST, &headers(&ok)), None);
    let without = |name: &str| ok.iter().copied().filter(|(k, _)| *k != name).collect::<Vec<_>>();
    assert!(g.refusal(&Method::POST, &headers(&without("x-bullpen"))).is_some());
    assert!(g.refusal(&Method::POST, &headers(&without("content-type"))).is_some());
    assert!(g.refusal(&Method::POST, &headers(&without("sec-fetch-site"))).is_some());
    // an Origin that is the page's does in place of Sec-Fetch-Site
    let mut origin = without("sec-fetch-site");
    origin.push(("origin", "https://box.tail1.ts.net"));
    assert_eq!(g.refusal(&Method::POST, &headers(&origin)), None);
    let mut cross = without("sec-fetch-site");
    cross.extend([("sec-fetch-site", "cross-site"), ("origin", "https://evil.example")]);
    assert!(g
        .refusal(&Method::POST, &headers(&cross))
        .unwrap()
        .contains("another site"));
}

#[test]
fn tailscale_status_names_this_machines_login_and_host() {
    let status = json!({
        "Self": {"UserID": 42, "DNSName": "Box.tail1.ts.net."},
        "User": {"42": {"LoginName": "ann@example.com"}, "7": {"LoginName": "bob@example.com"}},
    });
    let me = me_in(&status).unwrap();
    assert_eq!(
        (me.login.as_str(), me.host.as_str()),
        ("ann@example.com", "box.tail1.ts.net")
    );
    assert!(me_in(&json!({"Self": {"UserID": 1, "DNSName": "x"}, "User": {}})).is_none());
}

#[test]
fn a_log_line_is_one_line() {
    assert_eq!(printable("a\nb\x1b[31m\n"), "a?b?[31m\n");
}

#[test]
fn web_users_is_a_list_of_logins() {
    assert_eq!(list(" ann@x.com, bob@y.com ,,"), ["ann@x.com", "bob@y.com"]);
    assert!(list("").is_empty());
}

#[test]
fn an_svg_may_use_its_own_style_and_nothing_else_does() {
    let csp = |kind: &'static str| csp_for(Some(&HeaderValue::from_static(kind)));
    assert_eq!(csp("image/svg+xml"), SVG_CSP);
    assert!(!SVG_CSP.contains("script") && SVG_CSP.contains("default-src 'none'"));
    for kind in [
        "text/html; charset=utf-8",
        "text/javascript; charset=utf-8",
        "image/png",
        "image/x-icon",
    ] {
        assert_eq!(csp(kind), CSP, "{kind}");
    }
    assert_eq!(csp_for(None), CSP);
}
