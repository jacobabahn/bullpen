use super::*;

#[test]
fn a_programs_subject_starts_a_sentence() {
    assert_eq!(BOARD.subject(), "The board");
    assert_eq!(CLI.subject(), "bullpen's command line");
    assert_eq!(names(&[&CLI, &BOARD]), "bullpen's command line and the board");
}
