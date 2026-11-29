use super::*;

fn at(fleet: u64, done: u64, chat: Option<(u64, &str)>) -> At {
    At {
        fleet,
        done,
        chat: chat.map(|(cursor, t)| Position {
            cursor,
            transcript: t.into(),
            source: None,
        }),
    }
}

#[test]
fn an_events_id_says_where_its_stream_was() {
    for a in [at(7, 2, None), at(1, 0, Some((20_480_000, "9f3a")))] {
        assert_eq!(At::parse(&a.id()), a);
    }
}

#[test]
fn an_events_id_says_how_its_chat_was_found() {
    for source in [Some(Source::Title), Some(Source::Recorded), None] {
        let mut a = at(7, 2, Some((120, "9f3a")));
        a.chat.as_mut().unwrap().source = source;
        assert_eq!(At::parse(&a.id()), a);
    }
    let a = at(7, 2, Some((120, "9f3a")));
    assert_eq!(At::parse(&a.id().replace("9f3a.", "9f3a.boss")), a); // not a word of ours
}

#[test]
fn another_servers_id_says_only_how_far_the_chat_was_read() {
    let mine = at(7, 2, Some((120, "9f3a")));
    let others = mine.id().replace(server(), "1-1");
    assert_eq!(At::parse(&others), at(0, 0, Some((120, "9f3a"))));
}

#[test]
fn what_isnt_an_id_says_nothing() {
    for id in ["", "7", "x.y.z", "....", "a.1", "nothing at all"] {
        assert_eq!(At::parse(id), At::default(), "{id:?}");
    }
}
