use super::*;

const SECTS: [(usize, f32, f32); 3] = [(0, 0.0, 100.0), (1, 100.0, 140.0), (2, 140.0, 300.0)];

#[test]
fn it_lands_past_the_middle_of_each_section_above_the_pointer() {
    let at = |y| landing(&SECTS, 2, y);
    assert_eq!(
        at(10.0),
        Land {
            prev: None,
            next: Some(0),
            y: 0.0,
            own: false
        }
    );
    assert_eq!(
        at(60.0),
        Land {
            prev: Some(0),
            next: Some(1),
            y: 100.0,
            own: false
        }
    );
    assert_eq!(
        at(125.0),
        Land {
            prev: Some(1),
            next: None,
            y: 140.0,
            own: true
        }
    );
}

#[test]
fn where_it_was_is_its_own_place() {
    assert!(landing(&SECTS, 0, 30.0).own);
    assert!(!landing(&SECTS, 0, 130.0).own);
    assert_eq!(
        landing(&[(4, 20.0, 50.0)], 4, 300.0),
        Land {
            prev: None,
            next: None,
            y: 20.0,
            own: true
        }
    );
}

#[test]
fn near_an_edge_it_scrolls_faster_the_nearer_it_is() {
    assert_eq!(edge_step(-48.0, 16.0), -10.0);
    assert_eq!(edge_step(24.0, 16.0), 5.0);
    assert_eq!(edge_step(1.0, 1.0), 1.0);
}

fn carrying(key: &str, held: Value) -> Hand {
    Hand::Carrying(Box::new(Carry {
        key: key.to_string(),
        held,
        i: 0,
        x: 0.0,
        y: 0.0,
        from: 0.0,
        off: 0.0,
        high: 0.0,
        left: 0.0,
        width: 0.0,
        spare: 0.0,
        was: 0.0,
        free: false,
        then: None,
        scroll: 0.0,
        content: 0.0,
        list: [0.0; 4],
        side: [0.0; 2],
        live: vec![0],
        sects: vec![],
        inside: true,
        land: None,
    }))
}

fn snapshot(names: &[(&str, &str)]) -> Value {
    let repos: Vec<Value> = names
        .iter()
        .map(|(name, word)| {
            serde_json::json!({"name": name, "dir": format!("/state/{name}"), "tasks": [],
                "coordinators": [{"id": "c1", "word": word, "group": "active", "block": format!("b-{name}")}]})
        })
        .collect();
    serde_json::json!({ "repos": repos })
}

fn heard(s: &mut App, fleet: Value) {
    let event = crate::net::Incoming::Event {
        generation: s.stream,
        name: "fleet".into(),
        data: fleet,
    };
    s.hear(event, 0.0);
}

#[test]
fn a_snapshot_heard_during_a_drag_is_drawn_once_its_let_go() {
    let mut s = App::new(String::new());
    let before = snapshot(&[("a", "idle"), ("b", "idle")]);
    s.fleet = before.clone();
    s.hand = carrying("/state/a/c1", before.clone());
    heard(&mut s, snapshot(&[("a", "idle"), ("b", "idle"), ("d", "idle")]));
    assert!(s.hand.carries("/state/a/c1"));
    assert_eq!(s.hand.held(), Some(&before));
    assert_eq!(sections(&s.fleet).len(), 3);
}

#[test]
fn a_section_that_goes_or_goes_quiet_ends_its_drag() {
    for gone in [snapshot(&[("b", "idle")]), snapshot(&[("a", "gone"), ("b", "idle")])] {
        let mut s = App::new(String::new());
        s.fleet = snapshot(&[("a", "idle"), ("b", "idle")]);
        s.hand = carrying("/state/a/c1", s.fleet.clone());
        heard(&mut s, gone);
        assert!(matches!(s.hand, Hand::Spent) && s.hand.held().is_none());
    }
}
