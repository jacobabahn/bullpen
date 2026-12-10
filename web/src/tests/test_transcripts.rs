use super::*;
use std::io::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder of the test's own.
fn folder() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("bullpen-web-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn typed(uuid: &str, text: &str) -> String {
    let r = json!({"type": "user", "uuid": uuid, "timestamp": "2026-11-27T10:00:00Z",
        "message": {"role": "user", "content": text}});
    format!("{r}\n")
}

fn append(path: &Path, text: &str) {
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap();
    f.write_all(text.as_bytes()).unwrap();
}

/// How far a page has read, from what it was answered.
fn read_to(v: &Value) -> Position {
    Position {
        cursor: v["cursor"].as_u64().unwrap(),
        transcript: v["transcript"].as_str().unwrap().into(),
        source: None,
    }
}

/// An offset alone, as a page that doesn't say which transcript's it is.
fn offset(cursor: u64) -> Position {
    Position {
        cursor,
        transcript: String::new(),
        source: None,
    }
}

fn texts(v: &Value) -> Vec<&str> {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["text"].as_str().unwrap())
        .collect()
}

#[test]
fn a_read_sends_what_it_made_and_the_first_sends_nothing() {
    let dir = folder();
    let path = dir.join("s.jsonl");
    append(&path, &typed("u1", "one"));
    let all = Transcripts::start();
    let open = all.open(&path, Source::Recorded);
    let mut rx = open.subscribe();
    open.read_on();
    assert!(rx.try_recv().is_err(), "the whole file isn't an update");
    let page = open.page(None).unwrap();
    assert_eq!(texts(&page), ["one"]);
    let page = read_to(&page);
    append(&path, &format!("{}{}", typed("u2", "two"), typed("u3", "three")));
    append(&path, "{\"type\": \"user\", \"half");
    open.read_on();
    let Update::Items(v) = &*rx.try_recv().unwrap() else {
        panic!("not items")
    };
    assert_eq!(texts(v), ["two", "three"]);
    assert!(rx.try_recv().is_err(), "one update a read");
    let Missed::Items(m) = open.since(&page) else {
        panic!("nothing missed")
    };
    assert_eq!(texts(&m), ["two", "three"]);
    assert_eq!(open.since(&read_to(v)), Missed::Nothing);
    assert!(
        v["cursor"].as_u64().unwrap() < std::fs::metadata(&path).unwrap().len(),
        "the half line waits"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn joining_with_a_cursor_has_what_was_missed_once() {
    let dir = folder();
    let path = dir.join("s.jsonl");
    append(&path, &typed("u1", "one"));
    let all = Transcripts::start();
    let open = all.read(&path, Source::Recorded);
    let page = read_to(&open.page(None).unwrap());
    append(&path, &typed("u2", "two")); // written after the page, before the stream
    let (mut rx, missed) = open.join(Some(&page));
    let Missed::Items(m) = missed else {
        panic!("nothing missed")
    };
    assert_eq!(texts(&m), ["two"]);
    assert!(rx.try_recv().is_err(), "what was missed isn't heard as well");
    append(&path, &typed("u3", "three"));
    open.read_on();
    let Update::Items(v) = &*rx.try_recv().unwrap() else {
        panic!("not items")
    };
    assert_eq!(texts(v), ["three"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_cursor_from_before_the_server_read_the_file_has_the_chat_whole() {
    let dir = folder();
    let path = dir.join("s.jsonl");
    append(&path, &typed("u1", "one"));
    let cursor = std::fs::metadata(&path).unwrap().len(); // a page from the server before this one
    append(&path, &typed("u2", "two"));
    let all = Transcripts::start();
    let open = all.read(&path, Source::Recorded);
    assert_eq!(open.since(&offset(cursor)), Missed::Whole);
    assert_eq!(
        open.since(&offset(cursor + 10_000)),
        Missed::Whole,
        "past where it has read to"
    );
    let now = std::fs::metadata(&path).unwrap().len();
    assert_eq!(open.since(&offset(now)), Missed::Nothing);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_written_anew_starts_its_chat_again() {
    let dir = folder();
    let path = dir.join("s.jsonl");
    append(&path, &format!("{}{}", typed("u1", "one"), typed("u2", "two")));
    let all = Transcripts::start();
    let open = all.read(&path, Source::Title);
    let mut rx = open.subscribe();
    std::fs::write(&path, typed("u9", "nine")).unwrap();
    open.read_on();
    assert!(matches!(&*rx.try_recv().unwrap(), Update::Anew));
    assert_eq!(texts(&open.page(None).unwrap()), ["nine"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_transcript_is_watched_while_a_stream_watches_it() {
    let dir = folder();
    let path = dir.join("s.jsonl");
    let all = Transcripts::start();
    let a = all.watch(&path);
    let b = all.watch(&path);
    assert_eq!(all.watched.lock().unwrap().get(&path), Some(&2));
    assert_eq!(all.folders.len(), 1);
    drop(a);
    assert_eq!(all.watched.lock().unwrap().get(&path), Some(&1));
    drop(b);
    assert!(all.watched.lock().unwrap().is_empty());
    assert_eq!(all.folders.len(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn every_watched_transcript_is_read_each_second_whatever_is_heard() {
    let dir = folder();
    let (a, b) = (dir.join("a.jsonl"), dir.join("b.jsonl"));
    append(&a, &typed("u1", "one"));
    let (tx, rx) = channel();
    let all = Arc::new(Transcripts {
        open: Mutex::default(),
        watched: Mutex::default(),
        folders: crate::watch::Folders::new(channel().0),
    });
    let _w = all.watch(&a);
    let mut heard = all.read(&a, Source::Recorded).subscribe();
    append(&a, &typed("u2", "two")); // its change is missed: only b's is heard
    tx.send(b.clone()).unwrap();
    let mut swept = Instant::now();
    assert!(all.read_changed(&rx, &mut swept));
    assert!(heard.try_recv().is_err(), "b heard, a not due yet");
    tx.send(b.clone()).unwrap();
    swept = Instant::now() - EVERY;
    assert!(all.read_changed(&rx, &mut swept));
    let Update::Items(v) = &*heard.try_recv().unwrap() else {
        panic!("not items")
    };
    assert_eq!(texts(v), ["two"]);
    assert!(swept.elapsed() < EVERY, "the sweep's time is kept");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hearing_writes_waits_a_tenth_of_a_second_at_most() {
    let (tx, rx) = channel();
    let all = Arc::new(Transcripts {
        open: Mutex::default(),
        watched: Mutex::default(),
        folders: crate::watch::Folders::new(channel().0),
    });
    std::thread::spawn(move || {
        while tx.send(PathBuf::from("/x")).is_ok() {
            std::thread::sleep(Duration::from_millis(5)); // writes keep coming
        }
    });
    let t = Instant::now();
    assert!(all.read_changed(&rx, &mut Instant::now()));
    assert!(
        t.elapsed() < SETTLE_AT_MOST + Duration::from_millis(50),
        "{:?}",
        t.elapsed()
    );
}

#[test]
fn an_offset_in_another_transcript_or_in_the_file_as_it_was_has_the_chat_whole() {
    let dir = folder();
    let all = Transcripts::start();
    let (one, two) = (dir.join("1.jsonl"), dir.join("2.jsonl"));
    append(&one, &typed("u1", "one"));
    append(&two, &typed("u2", "another conversation"));
    let (a, b) = (all.read(&one, Source::Recorded), all.read(&two, Source::Recorded));
    let was = read_to(&a.page(None).unwrap());
    assert_eq!(a.since(&was), Missed::Nothing);
    // the offset is one of b's too: only the name tells them apart
    append(&two, &typed("u3", "which goes on"));
    b.read_on();
    let there = Position {
        cursor: read_to(&b.page(None).unwrap()).cursor,
        ..was.clone()
    };
    assert_eq!(b.since(&there), Missed::Whole);
    // written anew, and grown past where the page had read to
    std::fs::write(&one, "").unwrap();
    a.read_on();
    append(&one, &typed("u4", &"anew ".repeat(100)));
    a.read_on();
    assert_eq!(a.since(&was), Missed::Whole);
    std::fs::remove_dir_all(dir).unwrap();
}

#[allow(dead_code)]
#[path = "../../../core/src/chat/tests/opencode_db.rs"]
mod opencode_db;

#[test]
fn an_opencode_session_is_a_chat_its_page_has_and_a_write_to_its_database_reads_it_on() {
    let dir = folder();
    let db = dir.join("opencode").join("opencode.db");
    let session = "ses_da3587b82ffeUeWx5J7rmVEQOS";
    let e = opencode_db::load_upto(&db, session, 8);
    let path = db.join(session);
    let all = Transcripts::start();
    let open = all.read(&path, Source::Recorded);
    let page = open.page(None).unwrap();
    let kinds: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["you", "tools", "said", "you", "question", "said"]);
    let question = &page["items"][4];
    assert_eq!(
        question["questions"][0]["options"][1],
        json!({"label": "Blue", "description": "Cool, calm color"})
    );
    assert_eq!(question["answers"], json!({"Which color do you prefer?": "Blue"}));
    let mut rx = open.subscribe();
    let c = opencode_db::connect(&db);
    opencode_db::message(&c, session, 90, &e["messages"][8]);
    open.read_on();
    let Update::Items(v) = &*rx.try_recv().unwrap() else {
        panic!("not items")
    };
    assert_eq!(
        texts(v),
        ["Use the shell tool to run exactly: cat /home/user/notes.log | wc -l"]
    );
    assert_eq!(
        open.since(&read_to(&page)),
        Missed::Items(json!({"items": v["items"], "cursor": v["cursor"], "transcript": v["transcript"]}))
    );
    assert!(written(&path, &dir.join("opencode").join("opencode.db-wal")));
    assert!(!written(&path, &dir.join("opencode").join("other.db-wal")));
    assert_eq!(folder_of(&path), Some(dir.join("opencode").as_path()));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_page_at_an_opencode_calls_offset_gets_the_call_when_its_input_comes() {
    let dir = folder();
    let db = dir.join("opencode").join("opencode.db");
    let session = "ses_da3587b82ffeUeWx5J7rmVEQOS";
    let e = opencode_db::load_upto(&db, session, 1);
    let c = opencode_db::connect(&db);
    let mut step = e["messages"][1].clone();
    step["time"].as_object_mut().unwrap().remove("completed");
    let parts = step["content"].as_array().unwrap().clone();
    step["content"] = json!([]);
    opencode_db::message(&c, session, 20, &step);
    let id = step["id"].as_str().unwrap();
    let mut call = parts[1].clone();
    call["state"] = json!({"status": "running", "input": {}});
    opencode_db::part(&c, session, id, 0, &parts[0], 0);
    opencode_db::part(&c, session, id, 1, &call, 0);
    let open = Transcripts::start().read(&db.join(session), Source::Recorded);
    let page = open.page(None).unwrap();
    call["state"]["input"] = parts[1]["state"]["input"].clone();
    opencode_db::part(&c, session, id, 1, &call, 0);
    open.read_on();
    let Missed::Items(v) = open.since(&read_to(&page)) else {
        panic!("not items")
    };
    assert_eq!(v["cursor"], page["cursor"], "the read stayed where it was");
    assert_eq!(
        v["items"][0]["calls"][0]["what"],
        "touch made-by-oc.txt && sleep 8 && echo finished"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
