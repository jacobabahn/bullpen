use rune::Mods;
use serde_json::json;

use super::*;

fn empty() -> Field<'static> {
    Field {
        off: false,
        typed: "",
        instead: false,
        prompt: false,
    }
}

fn press(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        mods: Mods::default(),
    }
}

fn heard(text: &str) -> Suggest {
    let mut s = Suggest::default();
    s.heard(&json!(text));
    s
}

#[test]
fn it_shows_only_in_an_empty_box_that_asks_nothing_else() {
    let s = heard("Run the tests");
    assert_eq!(s.shown(&empty()), Some("Run the tests"));
    for field in [
        Field { typed: "x", ..empty() },
        Field { off: true, ..empty() },
        Field {
            instead: true,
            ..empty()
        },
        Field {
            prompt: true,
            ..empty()
        },
    ] {
        assert_eq!(s.shown(&field), None);
    }
    let mut gone = heard("Run the tests");
    gone.heard(&Value::Null);
    assert_eq!(gone.shown(&empty()), None);
}

#[test]
fn tab_or_right_takes_it_and_a_held_one_does_nothing_more() {
    for key in [Key::Tab, Key::Right] {
        let mut s = heard("Run the tests");
        assert_eq!(
            s.key(&press(key.clone()), false, &empty()),
            Some(Taken::Text("Run the tests".into()))
        );
        let typed = Field {
            typed: "Run the tests",
            ..empty()
        };
        assert_eq!(s.key(&press(key.clone()), true, &typed), Some(Taken::Held));
    }
}

#[test]
fn with_none_shown_tab_and_right_are_their_own() {
    let mut s = Suggest::default();
    assert_eq!(s.key(&press(Key::Tab), false, &empty()), None);
    assert_eq!(s.key(&press(Key::Tab), true, &empty()), None);
    let mut s = heard("Run the tests");
    let shifted = KeyEvent {
        key: Key::Tab,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    };
    assert_eq!(s.key(&shifted, false, &empty()), None);
    assert_eq!(s.key(&press(Key::Right), false, &Field { typed: "x", ..empty() }), None);
}

#[test]
fn esc_puts_it_away_until_another_comes() {
    let mut s = heard("Run the tests");
    assert_eq!(s.key(&press(Key::Escape), false, &empty()), Some(Taken::Away));
    assert_eq!(s.shown(&empty()), None);
    assert_eq!(
        s.key(&press(Key::Escape), false, &empty()),
        None,
        "then Esc is the box's own"
    );
    assert_eq!(s.key(&press(Key::Tab), false, &empty()), None);
    s.heard(&json!("Run the tests"));
    assert_eq!(s.shown(&empty()), None, "the same one stays away");
    s.heard(&json!("Commit it"));
    assert_eq!(s.shown(&empty()), Some("Commit it"));
}
