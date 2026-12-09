//! The fake t3's server (`t3 serve`), for the commands bullpen sends over T3's RPC: it
//! listens on a port of its own on 127.0.0.1 and names it in
//! $T3CODE_HOME/userdata/server-runtime.json, as T3 does. `POST
//! /api/auth/websocket-ticket/rpc` gives a ticket for a bearer token `t3 auth session
//! issue` gave and nothing revoked, with the `orchestration:operate` scope (else 401);
//! `/ws?wsTicket=…` takes the ticket once and upgrades. Each
//! `orchestration.dispatchCommand` request is logged to t3.log (`["rpc", payload]`) and
//! applied to the threads in t3_state.json: `thread.group.set` sets the group, refused
//! when `expectedGroup` isn't the thread's; `thread.settle` settles it, refused when
//! `expectedLatestRunId` isn't its latest run, and cancels the runs still queued. A Ping goes
//! before each answer, as T3's server sends them. With `t3_refuse` in $FAKE_DIR every
//! command is refused.

use bullpen_fakes::{append, dumps, read_json, Res};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

pub fn serve(d: &Path) -> Res<()> {
    let l = TcpListener::bind("127.0.0.1:0").map_err(|e| bullpen_fakes::broke(&e.to_string()))?;
    let port = l.local_addr().map_err(|e| bullpen_fakes::broke(&e.to_string()))?.port();
    let home = std::env::var_os("T3CODE_HOME").ok_or_else(|| bullpen_fakes::broke("T3CODE_HOME isn't set"))?;
    let runtime = Path::new(&home).join("userdata/server-runtime.json");
    let _ = std::fs::create_dir_all(runtime.parent().unwrap_or(Path::new(".")));
    let said =
        json!({"version": 1, "pid": std::process::id(), "port": port, "origin": format!("http://127.0.0.1:{port}")});
    std::fs::write(&runtime, dumps(&said)).map_err(|e| bullpen_fakes::broke(&e.to_string()))?;
    let mut tickets: Vec<String> = vec![];
    for s in l.incoming().flatten() {
        let _ = answer(d, s, &mut tickets);
    }
    Ok(())
}

fn answer(d: &Path, s: TcpStream, tickets: &mut Vec<String>) -> std::io::Result<()> {
    let mut w = s.try_clone()?;
    let mut r = BufReader::new(s);
    let head = read_head(&mut r)?;
    let line = head.first().cloned().unwrap_or_default();
    let bearer = header(&head, "authorization").unwrap_or_default();
    if line.starts_with("POST /api/auth/websocket-ticket/rpc ") {
        if !may_operate(d, bearer.strip_prefix("Bearer ").unwrap_or("")) {
            return w.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        let ticket = format!("ticket-{}", tickets.len() + 1);
        tickets.push(ticket.clone());
        let body = dumps(&json!({"ticket": ticket}));
        return w.write_all(
            format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
                .as_bytes(),
        );
    }
    let ticket = line
        .split("wsTicket=")
        .nth(1)
        .and_then(|t| t.split(['&', ' ']).next())
        .unwrap_or("");
    let Some(at) = tickets
        .iter()
        .position(|t| t == ticket)
        .filter(|_| line.starts_with("GET /ws?"))
    else {
        return w.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    tickets.remove(at);
    w.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: fake\r\n\r\n")?;
    while let Some((op, data)) = read_frame(&mut r)? {
        match op {
            0x8 => return w.write_all(&[0x88, 0]),
            0x1 => {
                let Some(req) = serde_json::from_slice::<Value>(&data)
                    .ok()
                    .filter(|r| r["_tag"] == "Request")
                else {
                    continue;
                };
                let ok = apply(d, &req["payload"]).is_ok_and(|ok| ok);
                let exit = match ok {
                    true => json!({"_tag": "Success", "value": {"sequence": 1}}),
                    false => json!({"_tag": "Failure", "cause": [{"_tag": "Fail", "error": "refused"}]}),
                };
                send(&mut w, &json!({"_tag": "Ping"}))?;
                send(&mut w, &json!({"_tag": "Exit", "requestId": req["id"], "exit": exit}))?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn may_operate(d: &Path, token: &str) -> bool {
    let tokens = read_json(&d.join("t3_tokens.json")).unwrap_or(json!({}));
    let ours = tokens
        .as_object()
        .into_iter()
        .flatten()
        .find(|(_, t)| t["token"] == token);
    ours.is_some_and(|(_, t)| {
        t["scopes"]
            .as_array()
            .is_some_and(|s| s.contains(&json!("orchestration:operate")))
    })
}

fn apply(d: &Path, c: &Value) -> Res<bool> {
    append(&d.join("t3.log"), &dumps(&json!(["rpc", c])))?;
    if d.join("t3_refuse").exists() {
        return Ok(false);
    }
    let file = d.join("t3_state.json");
    let mut state = read_json(&file).unwrap_or(json!({}));
    let thread = c["threadId"].as_str().unwrap_or("").to_string();
    let t = &mut state[&thread];
    if t.is_null() {
        *t = json!({});
    }
    match c["type"].as_str() {
        Some("thread.group.set") if t.get("group").cloned().unwrap_or(Value::Null) == c["expectedGroup"] => {
            t["group"] = c["group"].clone()
        }
        Some("thread.settle") if c.get("expectedLatestRunId").is_none_or(|r| *r == t["latestRunId"]) => {
            t["settled"] = json!(true);
            t["settledAt"] = json!("2026-12-08T10:00:00.000Z");
            if let Some(queued) = t.get_mut("queued").map(std::mem::take) {
                t["cancelled"] = queued;
            }
        }
        _ => return Ok(false),
    }
    std::fs::write(&file, dumps(&state)).map_err(|e| bullpen_fakes::broke(&e.to_string()))?;
    Ok(true)
}

fn send(w: &mut TcpStream, v: &Value) -> std::io::Result<()> {
    let data = dumps(v).into_bytes();
    let mut f = vec![0x81];
    match data.len() {
        n if n < 126 => f.push(n as u8),
        n => {
            f.push(126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
    }
    f.extend_from_slice(&data);
    w.write_all(&f)
}

fn read_frame(r: &mut impl Read) -> std::io::Result<Option<(u8, Vec<u8>)>> {
    let mut h = [0u8; 2];
    if r.read_exact(&mut h).is_err() {
        return Ok(None);
    }
    let len = match h[1] & 0x7f {
        126 => {
            let mut b = [0u8; 2];
            r.read_exact(&mut b)?;
            u16::from_be_bytes(b) as usize
        }
        127 => {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)?;
            u64::from_be_bytes(b) as usize
        }
        n => n as usize,
    };
    let mut mask = [0u8; 4];
    if h[1] & 0x80 == 0 {
        return Err(std::io::Error::other("a client frame without a mask"));
    }
    r.read_exact(&mut mask)?;
    let mut data = vec![0u8; len];
    r.read_exact(&mut data)?;
    for (i, b) in data.iter_mut().enumerate() {
        *b ^= mask[i % 4];
    }
    Ok(Some((h[0] & 0x0f, data)))
}

fn read_head(r: &mut impl BufRead) -> std::io::Result<Vec<String>> {
    let mut lines = vec![];
    loop {
        let mut l = String::new();
        if r.read_line(&mut l)? == 0 || l.trim().is_empty() {
            return Ok(lines);
        }
        lines.push(l.trim_end().to_string());
    }
}

fn header(head: &[String], name: &str) -> Option<String> {
    head.iter().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string())
    })
}
