use super::*;

#[test]
fn a_line_goes_behind_the_margin_and_comes_back() {
    for line in [" kept", "+added", "", " ", "│ +quoted", "bullpen · BP-1 is ready"] {
        assert_eq!(behind_margin(&with_margin(line)), Some(line));
    }
    assert_eq!(with_margin(""), "│"); // nothing at its end for a monitor to trim
    for line in ["", "bullpen · BP-1 is ready", "+│ x", "│x", " │ x"] {
        assert_eq!(behind_margin(line), None);
    }
}
