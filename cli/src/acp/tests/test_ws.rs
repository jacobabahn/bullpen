use super::*;
use std::net::TcpListener;
use std::thread::JoinHandle;

#[test]
fn base64_is_rfc_4648s() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    assert_eq!(base64(&[0xff; 16]).len(), 24);
}

fn unmask(f: &[u8]) -> (u8, Vec<u8>) {
    let (len, at) = match f[1] & 0x7f {
        126 => (u16::from_be_bytes([f[2], f[3]]) as usize, 4),
        127 => (u64::from_be_bytes(f[2..10].try_into().unwrap()) as usize, 10),
        n => (n as usize, 2),
    };
    let mask = &f[at..at + 4];
    let data = f[at + 4..at + 4 + len]
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ mask[i % 4])
        .collect();
    (f[0], data)
}

#[test]
fn a_frame_is_final_masked_and_sized_in_the_form_its_length_needs() {
    for n in [0, 125, 126, 65535, 65536] {
        let data = vec![b'x'; n];
        let f = frame(0x1, &data, [1, 2, 3, 4]);
        assert_eq!(f[1] & 0x80, 0x80, "masked");
        assert_eq!(unmask(&f), (0x81, data));
    }
}

#[test]
fn a_chunked_body_is_joined() {
    assert_eq!(
        unchunk(b"5\r\nhello\r\n7;x=1\r\n, world\r\n0\r\n\r\n").unwrap(),
        b"hello, world"
    );
    assert!(unchunk(b"zz\r\n").is_err());
}

fn server(answer: impl FnOnce(TcpStream) + Send + 'static) -> (SocketAddr, JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    (addr, std::thread::spawn(move || answer(l.accept().unwrap().0)))
}

fn head(s: &TcpStream) -> Vec<String> {
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut lines = vec![];
    loop {
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        if l.trim().is_empty() {
            return lines;
        }
        lines.push(l.trim_end().to_string());
    }
}

#[test]
fn a_post_sends_its_headers_and_reads_the_whole_answer() {
    let (addr, srv) = server(|mut s| {
        let h = head(&s);
        assert_eq!(h[0], "POST /api/x HTTP/1.1");
        assert!(h.contains(&"Authorization: Bearer t".to_string()));
        s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{\"a\r\n4\r\n\":1}\r\n0\r\n\r\n")
            .unwrap();
    });
    let got = post(addr, "/api/x", &[("Authorization", "Bearer t")]).unwrap();
    srv.join().unwrap();
    assert_eq!((got.status, got.body.as_str()), (200, "{\"a\":1}"));
}

fn server_frame(fin: bool, op: u8, data: &[u8]) -> Vec<u8> {
    let mut f = vec![(if fin { 0x80 } else { 0 }) | op, data.len() as u8];
    f.extend_from_slice(data);
    f
}

fn read_client_frame(s: &mut TcpStream) -> (u8, Vec<u8>) {
    let mut h = [0u8; 2];
    s.read_exact(&mut h).unwrap();
    let mut rest = vec![0u8; 4 + (h[1] & 0x7f) as usize];
    s.read_exact(&mut rest).unwrap();
    unmask(&[h.to_vec(), rest].concat())
}

#[test]
fn a_socket_upgrades_answers_pings_and_joins_fragments() {
    let (addr, srv) = server(|mut s| {
        let h = head(&s);
        assert_eq!(h[0], "GET /ws?t=1 HTTP/1.1");
        assert!(h.iter().any(|l| l.starts_with("Sec-WebSocket-Key: ") && l.len() == 43));
        s.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n")
            .unwrap();
        assert_eq!(read_client_frame(&mut s), (0x81, b"hi".to_vec()));
        s.write_all(&server_frame(true, 0x9, b"p")).unwrap();
        s.write_all(&server_frame(false, 0x1, b"hel")).unwrap();
        s.write_all(&server_frame(true, 0x0, b"lo")).unwrap();
        assert_eq!(read_client_frame(&mut s), (0x8A, b"p".to_vec()));
        s.write_all(&server_frame(true, 0x8, b"")).unwrap();
    });
    let mut ws = Socket::open(addr, "/ws?t=1").unwrap();
    ws.send("hi").unwrap();
    assert_eq!(ws.recv().unwrap(), Frame::Text("hello".into()));
    assert_eq!(ws.recv().unwrap(), Frame::Closed);
    srv.join().unwrap();
}

#[test]
fn an_upgrade_refused_is_an_error() {
    let (addr, srv) = server(|mut s| {
        head(&s);
        s.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
    });
    assert!(Socket::open(addr, "/ws").is_err());
    srv.join().unwrap();
}
