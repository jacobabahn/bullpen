use super::*;

const WINDOW: f32 = 1180.0;

fn kept(text: Option<&str>, name: &str) -> (Width, PathBuf) {
    let dir = std::env::temp_dir().join(format!("bullpen-desktop-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("settings.json");
    if let Some(text) = text {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, text).unwrap();
    }
    (Width::kept_in(Some(file.clone())), file)
}

fn on_disk(file: &PathBuf) -> Option<f64> {
    settings::read(file).get("width").and_then(Value::as_f64)
}

#[test]
fn it_goes_from_the_least_to_what_leaves_the_main_part_its_least() {
    assert_eq!(most(WINDOW), 760.0);
    assert_eq!(fits(100.0, WINDOW), LEAST);
    assert_eq!(fits(900.0, WINDOW), 760.0);
    assert_eq!(fits(400.4, WINDOW), 400.0);
    assert_eq!(most(500.0), LEAST);
}

#[test]
fn a_missing_file_or_a_width_that_isnt_one_is_the_usual() {
    for (text, name) in [
        (None, "none"),
        (Some("{"), "broken"),
        (Some(r#"{"width": 100}"#), "narrow"),
        (Some(r#"{"width": "wide"}"#), "word"),
    ] {
        assert_eq!(kept(text, name).0.wanted, USUAL, "{text:?}");
    }
    assert_eq!(kept(Some(r#"{"width": 500}"#), "kept").0.wanted, 500.0);
}

#[test]
fn a_drag_keeps_where_it_ends() {
    let (mut w, file) = kept(None, "drag");
    w.press(WINDOW);
    assert!(w.drag_to(80.0, WINDOW));
    assert!(!w.drag_to(80.0, WINDOW));
    assert_eq!(w.shown(WINDOW), 436.0);
    w.release(false);
    assert_eq!(on_disk(&file), Some(436.0));
    assert_eq!(Width::kept_in(Some(file)).wanted, 436.0);
}

#[test]
fn a_drag_stops_at_its_limits() {
    let mut w = Width::default();
    w.press(WINDOW);
    w.drag_to(-500.0, WINDOW);
    assert_eq!(w.shown(WINDOW), LEAST);
    w.drag_to(900.0, WINDOW);
    assert_eq!(w.shown(WINDOW), 760.0);
}

#[test]
fn esc_puts_it_back_and_keeps_nothing() {
    let (mut w, file) = kept(None, "esc");
    w.press(WINDOW);
    w.drag_to(120.0, WINDOW);
    w.release(true);
    assert_eq!(w.wanted, USUAL);
    assert_eq!(on_disk(&file), None);
}

#[test]
fn a_small_window_shows_what_fits_and_a_bigger_one_has_it_back() {
    let mut w = Width::default();
    w.wanted = 700.0;
    assert_eq!(w.shown(800.0), 380.0);
    assert_eq!(w.shown(WINDOW), 700.0);
}

#[test]
fn a_drag_that_ends_where_it_began_keeps_the_wider_width() {
    let mut w = Width::default();
    w.wanted = 700.0;
    w.press(800.0);
    w.drag_to(30.0, 800.0);
    w.drag_to(0.0, 800.0);
    w.release(false);
    assert_eq!(w.wanted, 700.0);
}

#[test]
fn a_key_at_the_limit_a_small_window_allows_keeps_the_wider_width() {
    let mut w = Width::default();
    w.wanted = 700.0;
    w.go(800.0, 800.0);
    assert_eq!(w.wanted, 700.0);
    w.go(LEAST, 800.0);
    assert_eq!(w.wanted, LEAST);
}

#[test]
fn a_double_click_sets_the_usual_width_even_as_its_press_ends() {
    let (mut w, file) = kept(Some(r#"{"width": 600}"#), "double");
    w.press(WINDOW);
    w.reset();
    w.release(false);
    assert_eq!(w.wanted, USUAL);
    assert_eq!(on_disk(&file), Some(f64::from(USUAL)));
}
