//! T3's orchestration commands, which its command line has no words for (a thread's
//! group, settling it), sent as T3's own app sends them (docs/acp.md, How it works): a
//! bearer token from `t3 auth session issue` with only the `orchestration:read` and
//! `orchestration:operate` scopes and a 5-minute life, revoked when the batch is done,
//! even when it failed; a websocket ticket for it (`POST
//! /api/auth/websocket-ticket/rpc`); then T3's RPC socket (`/ws`), with one
//! `orchestration.dispatchCommand` request per command. T3's server is the one its
//! `userdata/server-runtime.json` names, on this machine only. When T3 isn't there, or
//! answers anything else, the commands fail quietly: `dispatch` says which went through.

use super::t3::{run, t3_home};
use super::ws::{post, reachable, Frame, Socket};
use bullpen_core::json::{read_obj, s};
use serde_json::{json, Value};
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

const SCOPES: [&str; 2] = ["orchestration:read", "orchestration:operate"];
const TTL: &str = "5m";
const ANSWER_WITHIN: Duration = Duration::from_secs(20);

pub fn group_set(thread: &str, group: &Value) -> Value {
    json!({"type": "thread.group.set", "commandId": crate::chat_ids::new_id(), "threadId": thread,
        "group": group, "expectedGroup": null})
}

pub fn settle(thread: &str, latest_run: Option<&str>) -> Value {
    let mut c = json!({"type": "thread.settle", "commandId": crate::chat_ids::new_id(), "threadId": thread});
    if let Some(run) = latest_run {
        c["expectedLatestRunId"] = json!(run);
    }
    c
}

pub fn dispatch(commands: &[Value]) -> Vec<bool> {
    let mut done = vec![false; commands.len()];
    let Some(addr) = server().filter(|a| reachable(*a)) else {
        return done;
    };
    let Some(token) = Token::issue() else {
        return done;
    };
    if let Err(e) = send(addr, &token.token, commands, &mut done) {
        println!("T3's RPC: {e}");
    }
    done
}

fn server() -> Option<SocketAddr> {
    let runtime = read_obj(&t3_home().join("userdata/server-runtime.json"))
        .ok()
        .flatten()?;
    local(s(&runtime, "origin"))
}

pub fn local(origin: &str) -> Option<SocketAddr> {
    let hostport = origin.strip_prefix("http://")?.trim_end_matches('/');
    let (host, _) = hostport.rsplit_once(':')?;
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return None;
    }
    hostport.to_socket_addrs().ok()?.find(|a| a.ip().is_loopback())
}

struct Token {
    session: String,
    token: String,
}

impl Token {
    fn issue() -> Option<Token> {
        let mut args = vec!["auth", "session", "issue", "--json", "--ttl", TTL, "--label", "bullpen"];
        for scope in SCOPES {
            args.extend(["--scope", scope]);
        }
        let said: Value = serde_json::from_str(run(&args)?.trim()).ok()?;
        let field = |k: &str| {
            said.get(k)
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        Some(Token {
            session: field("sessionId")?,
            token: field("token")?,
        })
    }
}

impl Drop for Token {
    fn drop(&mut self) {
        if run(&["auth", "session", "revoke", &self.session]).is_none() {
            println!("T3 didn't revoke bullpen's token {}: it ends in {TTL}.", self.session);
        }
    }
}

fn send(addr: SocketAddr, token: &str, commands: &[Value], done: &mut [bool]) -> std::io::Result<()> {
    let bearer = format!("Bearer {token}");
    let got = post(addr, "/api/auth/websocket-ticket/rpc", &[("Authorization", &bearer)])?;
    let ticket = serde_json::from_str::<Value>(&got.body)
        .ok()
        .and_then(|v| v.get("ticket").and_then(Value::as_str).map(str::to_string))
        .filter(|_| got.status == 200)
        .ok_or_else(|| std::io::Error::other(format!("no websocket ticket ({})", got.status)))?;
    let mut ws = Socket::open(addr, &format!("/ws?wsTicket={ticket}&orchestrationProtocol=2"))?;
    for (i, c) in commands.iter().enumerate() {
        ws.send(&request(i, c).to_string())?;
    }
    let until = Instant::now() + ANSWER_WITHIN;
    let mut left = commands.len();
    while left > 0 && Instant::now() < until {
        let Frame::Text(text) = ws.recv()? else {
            break;
        };
        for m in messages(&text) {
            match s(&m, "_tag") {
                "Ping" => ws.send(&json!({"_tag": "Pong"}).to_string())?,
                "Defect" | "ClientProtocolError" => {
                    println!("T3's RPC failed: {}", Value::Object(m.clone()));
                    left = 0;
                }
                _ => {}
            }
            if let Some((i, ok)) = exit(&m).filter(|(i, _)| *i < done.len()) {
                if !ok {
                    println!(
                        "T3 refused {}: {}",
                        commands[i]["type"],
                        m.get("exit").unwrap_or(&Value::Null)
                    );
                }
                done[i] = ok;
                left -= 1;
            }
        }
    }
    ws.close();
    Ok(())
}

pub fn request(i: usize, command: &Value) -> Value {
    json!({"_tag": "Request", "id": (i + 1).to_string(), "tag": "orchestration.dispatchCommand",
        "payload": command, "headers": []})
}

pub fn messages(text: &str) -> Vec<serde_json::Map<String, Value>> {
    let mut out = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        match serde_json::from_str::<Value>(line) {
            Ok(Value::Array(xs)) => out.extend(xs.into_iter().filter_map(|x| x.as_object().cloned())),
            Ok(Value::Object(m)) => out.push(m),
            _ => {}
        }
    }
    out
}

pub fn exit(m: &serde_json::Map<String, Value>) -> Option<(usize, bool)> {
    if s(m, "_tag") != "Exit" {
        return None;
    }
    let i = s(m, "requestId").parse::<usize>().ok()?.checked_sub(1)?;
    let tag = m.get("exit").and_then(|e| e.get("_tag"));
    Some((i, tag.and_then(Value::as_str) == Some("Success")))
}

#[cfg(test)]
#[path = "tests/test_rpc.rs"]
mod tests;
