use std::collections::HashSet;

use super::*;

fn live(keys: &[&str]) -> HashSet<String> {
    keys.iter().map(|k| k.to_string()).collect()
}

const K: &str = "orchard/OR-12";
const N: &str = "orchard/OR-13";

#[test]
fn the_count_says_agent_or_agents() {
    assert_eq!(words(1), "1 agent");
    assert_eq!(words(3), "3 agents");
}

#[test]
fn a_press_opens_and_closes_and_puts_the_card_away() {
    let mut s = Subs::default();
    s.hover(K, true, 0.0, true);
    s.tick(0.5, &live(&[K]));
    assert_eq!(s.card.as_deref(), Some(K));
    s.press(K, 1.0);
    assert!(s.opened.contains(K) && s.card.is_none() && s.at_once);
    s.press(K, 2.0);
    assert!(!s.opened.contains(K));
}

#[test]
fn the_card_waits_400_ms_and_not_once_the_pointer_left() {
    let mut s = Subs::default();
    s.hover(K, true, 1.0, true);
    assert_eq!(s.due(), Some(1.0 + CARD_WAIT));
    assert!(!s.tick(1.3, &live(&[K])) && s.card.is_none());
    assert!(s.tick(1.4, &live(&[K])) && s.card.as_deref() == Some(K) && !s.at_once);
    let mut s = Subs::default();
    s.hover(K, true, 1.0, true);
    s.hover(K, false, 1.2, true);
    assert!(s.due().is_none() && !s.tick(2.0, &live(&[K])));
}

#[test]
fn a_neighbour_shows_at_once_while_one_shows_or_within_300_ms() {
    let mut s = Subs::default();
    s.hover(K, true, 0.0, true);
    s.tick(0.4, &live(&[K, N]));
    s.hover(N, true, 1.0, true);
    assert!(s.card.as_deref() == Some(N) && s.at_once);
    s.hover(N, false, 2.0, true);
    assert!(s.card.is_none());
    s.hover(K, true, 2.25, true);
    assert_eq!(s.card.as_deref(), Some(K));
    s.hover(K, false, 3.0, true);
    s.hover(N, true, 3.5, true);
    assert!(s.card.is_none() && s.due() == Some(3.5 + CARD_WAIT));
}

#[test]
fn no_card_while_its_lines_are_open_or_none_run() {
    let mut s = Subs::default();
    s.opened.insert(K.into());
    assert!(!s.can_show(K, &live(&[K])) && !s.can_show(N, &live(&[K])));
    s.hover(K, true, 0.0, false);
    assert!(s.due().is_none());
    let mut s = Subs::default();
    s.hover(K, true, 0.0, true);
    assert!(!s.tick(0.5, &live(&[])) && s.card.is_none());
}

#[test]
fn keyboard_focus_shows_it_at_once_and_a_click_focus_does_not() {
    let mut s = Subs::default();
    s.focus(K, true, false, 0.0, true);
    assert!(s.card.is_none());
    s.focus(K, true, true, 0.0, true);
    assert!(s.card.as_deref() == Some(K) && s.at_once);
    s.hover(K, true, 0.5, true);
    s.focus(K, false, false, 1.0, true);
    assert_eq!(s.card.as_deref(), Some(K));
    s.hover(K, false, 1.5, true);
    assert!(s.card.is_none());
}

#[test]
fn a_fleet_update_forgets_what_runs_no_more_and_puts_its_card_away() {
    let mut s = Subs::default();
    s.opened.extend([K.to_string(), N.to_string()]);
    s.focus(N, true, true, 0.0, true);
    s.opened.remove(N);
    s.focus(N, true, true, 0.0, true);
    s.forget(&live(&[K]), 1.0);
    assert!(s.opened.contains(K) && !s.opened.contains(N) && s.card.is_none() && !s.at_once);
}
