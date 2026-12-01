//! What Tailscale already serves on this machine (`tailscale serve status --json`), and
//! so what `bullpen web` says to run to reach it from the tailnet: the `tailscale serve`
//! line for its port when that's free, nothing when this socket is already there, and
//! another port when something else is there or the port is funneled. Tailnet-only: it
//! never suggests Funnel, and it never runs `tailscale serve` itself.

use crate::auth::address;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// Where it looks for a port when its own is taken: the first free one from here up.
const FIRST_SPARE: u16 = 8444;

/// What one port of the serve config has: each handler's path and target (a proxy, a
/// folder, a text, or a TCP forward), and whether Funnel puts it on the internet.
#[derive(Debug, Default, PartialEq)]
pub struct Port {
    pub handlers: Vec<(String, String)>,
    pub funneled: bool,
}

/// What to say about reaching the page, from what Tailscale serves.
#[derive(Debug, PartialEq)]
pub enum Plan {
    /// Nothing is on the port: run the line.
    Serve,
    /// This socket is already there, for the tailnet only: nothing to run.
    Already,
    /// Something else is there, or it's funneled (why, as said): use port `to`, which
    /// is free, or already this socket's for the tailnet only (served).
    Move {
        why: String,
        funneled: bool,
        to: u16,
        served: bool,
    },
}

/// A `tailscale` command's JSON output.
pub fn tailscale_json(args: &[&str]) -> Result<Value, String> {
    let line = format!("`tailscale {}`", args.join(" "));
    let out = std::process::Command::new("tailscale")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("{line}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{line}: {}", err.trim()));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("{line}: {e}"))
}

/// Every port the serve config (and each foreground `tailscale serve`'s) uses.
pub fn ports(status: &Value) -> BTreeMap<u16, Port> {
    let mut ports = BTreeMap::new();
    let foreground = status.get("Foreground").and_then(Value::as_object);
    for cfg in std::iter::once(status).chain(foreground.into_iter().flat_map(|f| f.values())) {
        add_config(cfg, &mut ports);
    }
    ports
}

fn add_config(cfg: &Value, ports: &mut BTreeMap<u16, Port>) {
    for (port, tcp) in entries(cfg, "TCP") {
        let Ok(n) = port.parse() else { continue };
        let p: &mut Port = ports.entry(n).or_default();
        if let Some(to) = tcp.get("TCPForward").and_then(Value::as_str) {
            p.handlers.push((String::new(), format!("a TCP forward to {to}")));
        }
    }
    for (host_port, web) in entries(cfg, "Web") {
        let Some(n) = port_of(host_port) else { continue };
        let p = ports.entry(n).or_default();
        for (path, h) in entries(web, "Handlers") {
            p.handlers.push((path.clone(), target(h)));
        }
    }
    for (host_port, on) in entries(cfg, "AllowFunnel") {
        if let (Some(n), Some(true)) = (port_of(host_port), on.as_bool()) {
            ports.entry(n).or_default().funneled = true;
        }
    }
}

/// An object's entries under key (none when it isn't one).
fn entries<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
    v.get(key).and_then(Value::as_object).into_iter().flatten()
}

/// The port of "box.ts.net:443".
fn port_of(host_port: &str) -> Option<u16> {
    host_port.rsplit_once(':')?.1.parse().ok()
}

/// What a web handler serves: its proxy ("unix:/path" for a socket), folder or text.
fn target(h: &Value) -> String {
    let get = |k| h.get(k).and_then(Value::as_str);
    if let Some(proxy) = get("Proxy") {
        proxy.to_string()
    } else if let Some(path) = get("Path") {
        path.to_string()
    } else if get("Text").is_some() {
        "a text".to_string()
    } else {
        "something".to_string()
    }
}

/// What to say for the page's port, given what's served and the socket it's on.
pub fn plan(ports: &BTreeMap<u16, Port>, port: u16, sock: &Path) -> Plan {
    let Some(p) = ports.get(&port) else {
        return Plan::Serve;
    };
    let ours = format!("unix:{}", sock.display());
    let only_ours = is_ours(p, &ours);
    if only_ours && !p.funneled {
        return Plan::Already;
    }
    let internet = "funneled (on the internet)";
    let why = match &p.handlers[..] {
        _ if only_ours => format!("Tailscale serves this socket on port {port}, but it's {internet}"),
        [] if p.funneled => format!("Port {port} is {internet}"),
        [] => format!("Port {port} is taken: Tailscale uses it"),
        hs => {
            let what: Vec<String> = hs.iter().map(|(path, t)| describe(path, t, &ours)).collect();
            let funnel = if p.funneled {
                format!(", {internet}")
            } else {
                String::new()
            };
            format!(
                "Port {port} is taken: Tailscale serves {} there{funnel}",
                what.join(", ")
            )
        }
    };
    let elsewhere = ports
        .iter()
        .find(|(n, q)| **n != port && !q.funneled && is_ours(q, &ours));
    Plan::Move {
        why,
        funneled: p.funneled,
        to: elsewhere.map_or_else(|| spare(ports), |(n, _)| *n),
        served: elsewhere.is_some(),
    }
}

/// Whether this socket, at "/", is all a port serves.
fn is_ours(p: &Port, ours: &str) -> bool {
    matches!(&p.handlers[..], [(path, target)] if path == "/" && target == ours)
}

/// One handler, as said: "http://127.0.0.1:3000", or "/docs → /srv/docs".
fn describe(path: &str, target: &str, ours: &str) -> String {
    let target = if target == ours { "this socket" } else { target };
    match path {
        "" | "/" => target.to_string(),
        _ => format!("{path} → {target}"),
    }
}

/// The first port from 8444 up that nothing uses and that isn't funneled.
fn spare(ports: &BTreeMap<u16, Port>) -> u16 {
    (FIRST_SPARE..=u16::MAX)
        .find(|n| !ports.contains_key(n))
        .unwrap_or(FIRST_SPARE)
}

/// The line that serves the socket on a port, to the tailnet only.
pub fn serve_line(port: u16, sock: &Path) -> String {
    serve_line_on(cfg!(target_os = "linux"), port, sock)
}

/// On Linux it needs sudo: Tailscale lets only root (or an operator who may `sudo
/// tailscale`) serve a Unix socket there.
fn serve_line_on(linux: bool, port: u16, sock: &Path) -> String {
    let sudo = if linux { "sudo " } else { "" };
    match port {
        443 => format!("{sudo}tailscale serve --bg unix:{}", sock.display()),
        _ => format!("{sudo}tailscale serve --bg --https={port} unix:{}", sock.display()),
    }
}

/// What `bullpen web` prints after where it listens: how to reach it from the tailnet,
/// from the plan (or, when Tailscale couldn't be read, why, and the line for its port).
pub fn say(plan: Result<Plan, String>, host: &str, port: u16, sock: &Path, users: &str) -> Vec<String> {
    let open = |port| format!("https://{}/ (for {users})", address(host, port));
    let stays = "(it stays until `tailscale serve reset`)";
    match plan {
        Ok(Plan::Serve) => vec![
            format!("To reach it from your tailnet, run this once {stays}:"),
            format!("  {}", serve_line(port, sock)),
            format!("then open {}", open(port)),
        ],
        Ok(Plan::Already) => vec![
            format!("Tailscale already serves it on port {port}, to your tailnet only: nothing to run."),
            format!("Open {}", open(port)),
        ],
        Ok(Plan::Move {
            why,
            funneled,
            to,
            served,
        }) => {
            let mut lines = vec![why + "."];
            if funneled {
                lines.push("bullpen web is for your tailnet only: it refuses a funneled port.".into());
            }
            if served {
                lines.extend([
                    format!("Tailscale already serves it on port {to}, to your tailnet only: use that one, run"),
                    format!("  bullpen config --global --web-port {to}"),
                    format!(
                        "then stop this one (ctrl-c), start `bullpen web` again and open {}",
                        open(to)
                    ),
                ]);
                return lines;
            }
            lines.extend([
                format!("Use port {to} instead (free, and not funneled): run these once (the second stays until `tailscale serve reset`):"),
                format!("  bullpen config --global --web-port {to}"),
                format!("  {}", serve_line(to, sock)),
                format!(
                    "then stop this one (ctrl-c), start `bullpen web` again and open {}",
                    open(to)
                ),
            ]);
            lines
        }
        Err(e) => vec![
            format!("Couldn't read what Tailscale serves ({e}), so check that port {port} is free and not funneled,"),
            format!("then, to reach it from your tailnet, run this once {stays}:"),
            format!("  {}", serve_line(port, sock)),
            format!("then open {}", open(port)),
        ],
    }
}

#[cfg(test)]
#[path = "tests/test_serve.rs"]
mod tests;
