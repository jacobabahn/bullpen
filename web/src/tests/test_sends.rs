use super::*;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("bullpen-sends-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const ID: &str = "0b3c1e9a-1111-4222-8333-444455556666";

fn post(action: &str, id: &str) -> Post {
    Post::new(action, "proj", id, &json!({"send": ID})).ok().unwrap()
}

fn first(s: &Sends, text: &str) -> End {
    match s.take(ID, &post("tell", "BP-1"), text) {
        Taken::First(end) => end,
        _ => panic!("it's the first"),
    }
}

fn again(s: &Sends, text: &str) -> Ended {
    match s.take(ID, &post("tell", "BP-1"), text) {
        Taken::Again(ended) => ended,
        _ => panic!("it was taken"),
    }
}

fn sent() -> Answer {
    Answer {
        status: 200,
        body: json!({"ok": true, "said": "sent to BP-1", "error": ""}),
    }
}

#[test]
fn an_id_is_run_once_and_answered_as_it_was_over_a_restart_too() {
    let d = Dir::new("once");
    let s = Sends::load(&d.0);
    first(&s, "some words").say(&sent());
    assert_eq!(*again(&s, "some words").borrow(), Some(sent()));
    let s = Sends::load(&d.0);
    assert_eq!(*again(&s, "some words").borrow(), Some(sent()));
    let kept = std::fs::read_to_string(d.0.join(FILE)).unwrap();
    assert!(!kept.contains("some words"), "{kept}");
}

#[test]
fn one_thats_running_is_waited_for() {
    let d = Dir::new("running");
    let s = Sends::load(&d.0);
    let end = first(&s, "x");
    let ended = again(&s, "x");
    assert!(ended.borrow().is_none());
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    end.say(&sent());
    assert_eq!(rt.block_on(answered(ended)), sent());
}

#[test]
fn one_cut_short_isnt_known() {
    let d = Dir::new("cut");
    let s = Sends::load(&d.0);
    let end = first(&s, "x");
    let ended = again(&s, "x");
    drop(end); // its task failed
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    assert_eq!(rt.block_on(answered(ended)).body["unknown"], true);
    let s = Sends::load(&d.0);
    let after = again(&s, "x").borrow().clone().unwrap();
    assert_eq!(
        (&after.body["ok"], &after.body["unknown"]),
        (&json!(false), &json!(true))
    );
}

#[test]
fn an_id_is_one_agents_and_one_texts() {
    let d = Dir::new("other");
    let s = Sends::load(&d.0);
    first(&s, "x").say(&sent());
    let other = |p: Post, text| matches!(s.take(ID, &p, text), Taken::Other);
    assert!(other(post("tell", "BP-1"), "y"));
    assert!(other(post("tell", "BP-2"), "x"));
    assert!(other(post("reply", "BP-1"), "x"));
}

#[test]
fn one_that_cant_be_kept_isnt_run() {
    let d = Dir::new("cant");
    std::fs::create_dir(d.0.join(FILE)).unwrap();
    let s = Sends::load(&d.0);
    let Taken::Cant(why) = s.take(ID, &post("tell", "BP-1"), "x") else {
        panic!("it can't be kept");
    };
    assert!(why.ends_with("nothing was sent"), "{why}");
    assert_eq!(again(&s, "x").borrow().as_ref().unwrap().status, 500);
}

#[test]
fn one_after_a_line_cut_short_is_kept() {
    let d = Dir::new("torn");
    let torn = || {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(d.0.join(FILE))
            .unwrap();
        f.write_all(b"\n{\"id\":\"abcd").unwrap();
    };
    let s = Sends::load(&d.0);
    torn();
    let end = first(&s, "x");
    torn();
    end.say(&sent());
    let s = Sends::load(&d.0);
    assert_eq!(*again(&s, "x").borrow(), Some(sent()));
    // and after the file was written anew
    torn();
    let s = Sends::load(&d.0);
    assert_eq!(*again(&s, "x").borrow(), Some(sent()));
}

#[test]
fn the_old_and_what_cant_be_read_are_dropped() {
    let old = json!({"id": "old-old-old", "of": "x", "at": 1}).to_string();
    let end = ended_line("old-old-old", &sent());
    let new = json!({"id": ID, "of": "x", "at": KEPT.as_secs()}).to_string();
    let text = format!("{old}\n{end}\n{new}\nhalf a li\n{}\n", ended_line(ID, &sent()));
    let (kept, lines) = read(&text, KEPT.as_secs() + 2);
    assert_eq!(kept.len(), 1);
    assert_eq!(*kept[ID].ended.borrow(), Some(sent()));
    assert_eq!(lines, format!("{new}\n{}\n", ended_line(ID, &sent())));
}

#[test]
fn an_id_is_letters_digits_and_hyphens() {
    let of = |v: Value| Post::new("tell", "proj", "BP-1", &v);
    assert!(of(json!({"text": "x"})).is_ok_and(|p| p.id.is_none()));
    for wrong in [json!("short"), json!("a b c d e f g"), json!("x".repeat(65)), json!(7)] {
        assert!(of(json!({"send": wrong})).is_err());
    }
}

#[test]
fn the_log_has_what_came_of_it_and_no_words() {
    let d = Dir::new("log");
    let s = Sends::load(&d.0);
    let p = post("tell", "BP-1");
    let answers = [
        sent(),
        Answer {
            status: 200,
            body: json!({"ok": true, "said": "something is half-typed"}),
        },
        Answer::refused(StatusCode::CONFLICT, "busy"),
        Answer::unknown("x"),
    ];
    answers.iter().for_each(|a| s.note_answer(&p, a));
    s.note(&p, "again");
    let log = std::fs::read_to_string(d.0.join("web.log")).unwrap();
    let words: Vec<&str> = log.lines().map(|l| l.split_once(' ').unwrap().1).collect();
    let want = ["sent", "waits", "refused", "unknown", "again"].map(|w| format!("tell proj/BP-1 0b3c1e9a: {w}"));
    assert_eq!(words, want);
}
