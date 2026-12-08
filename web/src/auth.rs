//! Who may use the page, and from where (docs/prd/web.md, Security). Every request must
//! carry a `Tailscale-User-Login` that `web_users` names (unset: the login this machine
//! is logged in to Tailscale as), not be funneled, and have asked for the machine's
//! tailnet name (`web_host`, else Tailscale's) with the page's port (`web_port`, else
//! web_host's, else 443, which may be left out). `tailscale serve` says which name that
//! was in `X-Forwarded-Host`, and sends a Unix socket the `Host` `localhost`. Anything
//! but a GET must come from the page itself (JSON, `X-Bullpen: 1`, same origin).
//! Anything else is a bare 403, logged in `<state>/web.log`. Every answer gets the
//! page's headers (its CSP among them).

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use bullpen_core::json::Obj;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The header `tailscale serve` adds to each request, in place of any the client sent.
pub const LOGIN: &str = "tailscale-user-login";

/// The `Host` the browser asked for, set by `tailscale serve` in place of any the client sent.
const FORWARDED_HOST: &str = "x-forwarded-host";

/// The `Host` `tailscale serve` sends a Unix socket, whatever was asked for: every
/// version that can serve one does, so the page's own name as `Host` isn't from it.
const SOCKET_HOST: &str = "localhost";

/// What `tailscale serve` adds to a request from the internet (Funnel).
const FUNNELED: &str = "tailscale-funnel-request";

/// The page's own: script, style and data from it alone, and never in a frame.
const CSP: &str = "default-src 'self'; frame-ancestors 'none'";

const SVG_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'";

/// Who may connect, to which host, and where refusals are logged.
pub struct Gate {
    users: Vec<String>,
    /// the tailnet name, without a port
    host: String,
    /// the HTTPS port `tailscale serve` gives the page
    port: u16,
    log: PathBuf,
}

impl Gate {
    /// From the global settings, asking Tailscale for what they leave unset.
    pub fn new(state: &Path) -> Result<Gate, String> {
        let cfg = bullpen_core::config::inherited_config().map_err(|e| e.0)?;
        let users = list(text(&cfg, "web_users"));
        let (host, host_port) = split_port(text(&cfg, "web_host"));
        let port = match cfg.get("web_port").filter(|v| !v.is_null()) {
            Some(v) => v
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .filter(|p| *p > 0)
                .ok_or(format!(
                    "web_port is {v}, not a port (1 to 65535): set it with `bullpen config --global --web-port PORT`"
                ))?,
            None => host_port.unwrap_or(443),
        };
        let mut gate = Gate {
            users,
            host: host.trim_end_matches('.').to_lowercase(),
            port,
            log: state.join("web.log"),
        };
        if gate.users.is_empty() || gate.host.is_empty() {
            let me = tailscale_self().map_err(|e| {
                format!(
                    "couldn't ask Tailscale who this machine is ({e}): log in to Tailscale, or set who may \
                     connect and the page's host name with `bullpen config --global --web-users LOGIN --web-host NAME`"
                )
            })?;
            if gate.users.is_empty() {
                gate.users = vec![me.login];
            }
            if gate.host.is_empty() {
                gate.host = me.host;
            }
        }
        Ok(gate)
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The name with its port, as a URL has it: the bare name on 443.
    pub fn address(&self) -> String {
        address(&self.host, self.port)
    }

    pub fn users(&self) -> &[String] {
        &self.users
    }

    /// Why this request is refused, if it is.
    pub fn refusal(&self, method: &Method, headers: &HeaderMap) -> Option<String> {
        if headers.contains_key(FUNNELED) {
            return Some("funneled: it came from the internet, not the tailnet".into());
        }
        let login = value(headers, LOGIN);
        if login.is_empty() {
            return Some("no Tailscale login (not through `tailscale serve`?)".into());
        }
        if !self.users.iter().any(|u| u.eq_ignore_ascii_case(login)) {
            return Some(format!("{login} isn't one of web_users"));
        }
        if let Some(why) = self.other_host(headers) {
            return Some(why);
        }
        if method != Method::GET && method != Method::HEAD {
            return self.cross_site(headers);
        }
        None
    }

    /// Why this request wasn't for the page's host, through `tailscale serve`, if it wasn't:
    /// each header must be there once, since one sent twice has no one value to check.
    fn other_host(&self, headers: &HeaderMap) -> Option<String> {
        let host = only(headers, header::HOST.as_str());
        if host != Some(SOCKET_HOST) {
            return Some(format!(
                "{}, not the {SOCKET_HOST:?} `tailscale serve` sends a socket",
                said(headers, header::HOST.as_str(), "host")
            ));
        }
        if only(headers, FORWARDED_HOST).is_some_and(|h| self.is_host(h)) {
            return None;
        }
        Some(format!(
            "{} isn't {}",
            said(headers, FORWARDED_HOST, "forwarded host"),
            self.address()
        ))
    }

    /// The machine's tailnet name with the page's port (left out: 443).
    fn is_host(&self, host: &str) -> bool {
        let (name, port) = split_port(host);
        port.unwrap_or(443) == self.port && name.trim_end_matches('.').eq_ignore_ascii_case(&self.host)
    }

    /// Why a request that changes something may not be the page's own: a form on
    /// another site can send neither JSON nor a header of its own without a preflight
    /// (which nothing here answers), and the browser says where it comes from.
    fn cross_site(&self, headers: &HeaderMap) -> Option<String> {
        let kind = value(headers, header::CONTENT_TYPE.as_str());
        if kind.split(';').next().map(str::trim) != Some("application/json") {
            return Some(format!("a {kind:?} body, not JSON"));
        }
        if value(headers, "x-bullpen") != "1" {
            return Some("no X-Bullpen: 1".into());
        }
        let site = value(headers, "sec-fetch-site");
        let origin = value(headers, header::ORIGIN.as_str());
        let ours = origin.strip_prefix("https://").is_some_and(|h| self.is_host(h));
        if site == "same-origin" || ours {
            return None;
        }
        Some(format!(
            "from another site (Sec-Fetch-Site {site:?}, Origin {origin:?})"
        ))
    }

    /// A line in web.log for a refusal: when, what was asked, why, who asked, and the host
    /// and forwarded host it came with.
    fn log(&self, method: &Method, path: &str, headers: &HeaderMap, why: &str) {
        let login = value(headers, LOGIN);
        let who = if login.is_empty() {
            "no login".into()
        } else {
            format!("login {login}")
        };
        let line = format!(
            "{} refused {method} {path}: {why} ({who}, {}, {})",
            bullpen_core::timeutil::iso_now(),
            said(headers, header::HOST.as_str(), "host"),
            said(headers, FORWARDED_HOST, "forwarded host"),
        );
        note(&self.log, &line);
    }
}

/// Add a line to web.log.
pub fn note(log: &Path, line: &str) {
    let file = std::fs::OpenOptions::new().create(true).append(true).open(log);
    if let Ok(mut f) = file {
        let _ = f.write_all(printable(line).as_bytes());
    }
}

/// A header's value as text ("" when it's missing or not text).
fn value<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
}

/// A header's value, when it was sent once and is text.
fn only<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut all = headers.get_all(name).iter();
    let one = all.next().filter(|_| all.next().is_none())?;
    one.to_str().ok()
}

/// What was sent as a header, for a refusal: `host "a"`, `host "a", "b"` or `no host`.
fn said(headers: &HeaderMap, name: &str, word: &str) -> String {
    let text = |v: &HeaderValue| format!("{:?}", String::from_utf8_lossy(v.as_bytes()));
    let all: Vec<String> = headers.get_all(name).iter().map(text).collect();
    if all.is_empty() {
        return format!("no {word}");
    }
    format!("{word} {}", all.join(", "))
}

/// A line with no control characters but its newline: what a client sent can't forge
/// lines of the log.
fn printable(line: &str) -> String {
    let body = line.trim_end_matches('\n');
    let clean: String = body.chars().map(|c| if c.is_control() { '?' } else { c }).collect();
    clean + "\n"
}

fn text<'a>(cfg: &'a Obj, key: &str) -> &'a str {
    cfg.get(key).and_then(Value::as_str).unwrap_or("").trim()
}

/// "box.ts.net:8444" as its name and port; a name with no port (or with something after
/// its colon that isn't one) as itself and none.
fn split_port(host: &str) -> (&str, Option<u16>) {
    let port = |p: &str| p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok()).flatten();
    match host.rsplit_once(':').and_then(|(name, p)| Some((name, port(p)?))) {
        Some((name, p)) => (name, Some(p)),
        None => (host, None),
    }
}

/// A host and port as a URL has them: the bare name on 443.
pub fn address(host: &str, port: u16) -> String {
    if port == 443 {
        host.to_string()
    } else {
        format!("{host}:{port}")
    }
}

/// "ann@x.com, bob@y.com" as its logins.
fn list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// This machine as Tailscale knows it: the login it's logged in as, and its tailnet name.
struct Me {
    login: String,
    host: String,
}

fn tailscale_self() -> Result<Me, String> {
    let status = crate::serve::tailscale_json(&["status", "--json"])?;
    me_in(&status).ok_or("`tailscale status --json` names no login or host for this machine".into())
}

/// Self's login (its UserID's entry in User) and its DNSName, from `tailscale status --json`.
fn me_in(status: &Value) -> Option<Me> {
    let me = status.get("Self")?;
    let uid = me.get("UserID")?;
    let user = status.get("User")?.get(uid.to_string())?;
    let login = user.get("LoginName")?.as_str()?.to_string();
    let host = me.get("DNSName")?.as_str()?.trim_end_matches('.').to_lowercase();
    (!login.is_empty() && !host.is_empty()).then_some(Me { login, host })
}

/// The middleware every route goes through: a bare 403 (logged) for a request the gate
/// refuses, and the page's headers on every answer.
pub async fn check(State(gate): State<Arc<Gate>>, req: Request, next: Next) -> Response {
    let mut res = match gate.refusal(req.method(), req.headers()) {
        Some(why) => {
            gate.log(req.method(), req.uri().path(), req.headers(), &why);
            let mut r = Response::new(Body::empty());
            *r.status_mut() = StatusCode::FORBIDDEN;
            r
        }
        None => next.run(req).await,
    };
    let csp = csp_for(res.headers().get(header::CONTENT_TYPE));
    let h = res.headers_mut();
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(csp));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn csp_for(kind: Option<&HeaderValue>) -> &'static str {
    match kind {
        Some(k) if k == crate::page::SVG => SVG_CSP,
        _ => CSP,
    }
}

#[cfg(test)]
#[path = "tests/test_auth.rs"]
mod tests;
