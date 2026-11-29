use super::*;

fn at(fleet: u64, done: Option<u64>, chat: Option<(u64, &str)>) -> At {
    At {
        fleet,
        done,
        chat: chat.map(|(cursor, t)| Position {
            cursor,
            transcript: t.into(),
        }),
    }
}

#[test]
fn an_events_id_says_where_its_stream_was() {
    for a in [at(7, Some(2), None), at(1, Some(0), Some((20_480_000, "9f3a")))] {
        assert_eq!(At::parse(&a.id()), a);
    }
}

#[test]
fn another_servers_id_says_only_how_far_the_chat_was_read() {
    let mine = at(7, Some(2), Some((120, "9f3a")));
    let others = mine.id().replace(server(), "1-1");
    assert_eq!(At::parse(&others), at(0, None, Some((120, "9f3a"))));
}

#[test]
fn what_isnt_an_id_says_nothing() {
    for id in ["", "7", "x.y.z", "....", "a.1", "nothing at all"] {
        assert_eq!(At::parse(id), At::default(), "{id:?}");
    }
}
