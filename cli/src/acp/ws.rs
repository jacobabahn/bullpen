//! Just enough HTTP/1.1 and WebSocket (RFC 6455) client to talk to T3's server on this
//! machine (rpc.rs), on std's TcpStream: a POST that reads its whole answer, and a
//! socket that sends masked text frames and reads the server's, answering its pings and
//! joining its fragments. No TLS, no extensions, no compression: T3 listens on loopback
//! in plain HTTP. Every read and write has a deadline, so a T3 that hangs ends the call.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(10);
const MAX_FRAME: u64 = 16 << 20;

fn connect(addr: SocketAddr) -> std::io::Result<TcpStream> {
    let s = TcpStream::connect_timeout(&addr, LIMIT)?;
    s.set_read_timeout(Some(LIMIT))?;
    s.set_write_timeout(Some(LIMIT))?;
    Ok(s)
}

pub fn reachable(addr: SocketAddr) -> bool {
    TcpStream::connect_timeout(&addr, LIMIT).is_ok()
}

fn bad(what: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, what.into())
}

pub struct Answer {
    pub status: u16,
    pub body: String,
}

pub fn post(addr: SocketAddr, path: &str, headers: &[(&str, &str)]) -> std::io::Result<Answer> {
    let mut s = connect(addr)?;
    let mut req = format!("POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Length: 0\r\nConnection: close\r\n");
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes())?;
    let mut r = BufReader::new(s);
    let (status, head) = read_head(&mut r)?;
    let mut raw = vec![];
    r.read_to_end(&mut raw)?;
    let body = match header(&head, "transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        true => unchunk(&raw)?,
        false => raw,
    };
    Ok(Answer {
        status,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

fn read_head(r: &mut impl BufRead) -> std::io::Result<(u16, Vec<String>)> {
    let mut lines = vec![];
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Err(bad("the server closed before its headers ended"));
        }
        let line = line.trim_end().to_string();
        if line.is_empty() {
            break;
        }
        lines.push(line);
    }
    let status = lines
        .first()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| bad("no HTTP status line"))?;
    Ok((status, lines))
}

fn header<'a>(head: &'a [String], name: &str) -> Option<&'a str> {
    head.iter().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then_some(v.trim())
    })
}

pub fn unchunk(raw: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = vec![];
    let mut rest = raw;
    loop {
        let end = rest
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or_else(|| bad("a chunk without its size"))?;
        let size = String::from_utf8_lossy(&rest[..end]);
        let size = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| bad("a chunk size that isn't hex"))?;
        rest = &rest[end + 2..];
        if size == 0 {
            return Ok(out);
        }
        let chunk = rest.get(..size).ok_or_else(|| bad("a chunk cut short"))?;
        out.extend_from_slice(chunk);
        rest = rest.get(size + 2..).unwrap_or(&[]);
    }
}

pub struct Socket {
    r: BufReader<TcpStream>,
    w: TcpStream,
}

#[derive(Debug, PartialEq)]
pub enum Frame {
    Text(String),
    Closed,
}

impl Socket {
    pub fn open(addr: SocketAddr, path: &str) -> std::io::Result<Socket> {
        let s = connect(addr)?;
        let key = base64(&random16());
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {addr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        let mut w = s.try_clone()?;
        w.write_all(req.as_bytes())?;
        let mut r = BufReader::new(s);
        let (status, _) = read_head(&mut r)?;
        if status != 101 {
            return Err(bad(format!("the server answered the upgrade with {status}")));
        }
        Ok(Socket { r, w })
    }

    pub fn send(&mut self, text: &str) -> std::io::Result<()> {
        self.w.write_all(&frame(0x1, text.as_bytes(), random4()))
    }

    pub fn recv(&mut self) -> std::io::Result<Frame> {
        let mut message = vec![];
        loop {
            let (fin, op, data) = self.read_frame()?;
            match op {
                0x8 => {
                    let _ = self.w.write_all(&frame(0x8, &[], random4()));
                    return Ok(Frame::Closed);
                }
                0x9 => self.w.write_all(&frame(0xA, &data, random4()))?,
                0xA => {}
                _ => {
                    message.extend_from_slice(&data);
                    if fin {
                        return Ok(Frame::Text(String::from_utf8_lossy(&message).into_owned()));
                    }
                }
            }
        }
    }

    pub fn close(mut self) {
        let _ = self.w.write_all(&frame(0x8, &[], random4()));
        let _ = self.w.shutdown(std::net::Shutdown::Both);
    }

    fn read_frame(&mut self) -> std::io::Result<(bool, u8, Vec<u8>)> {
        let mut h = [0u8; 2];
        self.r.read_exact(&mut h)?;
        let len = match h[1] & 0x7f {
            126 => {
                let mut b = [0u8; 2];
                self.r.read_exact(&mut b)?;
                u16::from_be_bytes(b) as u64
            }
            127 => {
                let mut b = [0u8; 8];
                self.r.read_exact(&mut b)?;
                u64::from_be_bytes(b)
            }
            n => n as u64,
        };
        if len > MAX_FRAME {
            return Err(bad(format!("a frame of {len} bytes")));
        }
        let mut mask = [0u8; 4];
        if h[1] & 0x80 != 0 {
            self.r.read_exact(&mut mask)?;
        }
        let mut data = vec![0u8; len as usize];
        self.r.read_exact(&mut data)?;
        for (i, b) in data.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
        Ok((h[0] & 0x80 != 0, h[0] & 0x0f, data))
    }
}

pub fn frame(op: u8, data: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut f = vec![0x80 | op];
    match data.len() {
        n if n < 126 => f.push(0x80 | n as u8),
        n if n <= u16::MAX as usize => {
            f.push(0x80 | 126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            f.push(0x80 | 127);
            f.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    f.extend_from_slice(&mask);
    f.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    f
}

fn random16() -> [u8; 16] {
    let hex = crate::chat_ids::new_id().replace('-', "");
    let mut b = [0u8; 16];
    for (i, x) in b.iter_mut().enumerate() {
        *x = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap_or(0);
    }
    b
}

fn random4() -> [u8; 4] {
    let b = random16();
    [b[0], b[1], b[2], b[3]]
}

pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            match i <= chunk.len() {
                true => out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char),
                false => out.push('='),
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/test_ws.rs"]
mod tests;
