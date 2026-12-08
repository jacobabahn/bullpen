use super::*;

fn lines(ls: &[&str]) -> Vec<String> {
    ls.iter().map(|l| unboxed(&plain(l))).collect()
}

const BASH: &[&str] = &[
    "● Creating empty hello.txt",
    "────────────────────────────────────────",
    " \x1b[1mBash command\x1b[0m",
    "",
    "   touch /tmp/hello.txt",
    "   Create empty hello.txt",
    "⚠ Writes outside the project",
    "╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌",
    " Do you want to proceed?",
    " ❯ 1. Yes",
    "   2. No",
];

#[test]
fn a_prompt_starts_at_its_top_edge_and_asks_about_the_lines_down_to_its_question() {
    let a = asked(&lines(BASH), "Do you want to proceed?").unwrap();
    assert_eq!((a.start, a.at), (1, 8));
    assert_eq!(
        a.lines,
        [
            "Bash command",
            "touch /tmp/hello.txt",
            "Create empty hello.txt",
            "⚠ Writes outside the project"
        ]
    );
    assert_eq!(asked(&lines(BASH), "Something else?"), None);
}

#[test]
fn with_no_top_edge_it_has_the_lines_it_can_have() {
    let screen: Vec<String> = (1..=12)
        .map(|n| format!("line {n}"))
        .chain(["Go on?".to_string()])
        .collect();
    let a = asked(&screen, "Go on?").unwrap();
    assert_eq!((a.start, a.at, a.lines.len()), (4, 12, 8));
}

#[test]
fn its_band_is_the_command_what_its_for_and_its_warnings() {
    let band = asked(&lines(BASH), "Do you want to proceed?").unwrap().band();
    assert_eq!(
        band,
        Band {
            what: "Bash command".into(),
            bash: true,
            command: vec!["touch /tmp/hello.txt".into()],
            desc: Some("Create empty hello.txt".into()),
            warns: vec!["Writes outside the project".into()],
        }
    );
    // another kind's lines are as they are, with no description
    let edit = Asked {
        start: 0,
        at: 3,
        lines: vec!["Edit file".into(), "src/a.rs".into(), "+ one line".into()],
    };
    let band = edit.band();
    assert_eq!((band.bash, band.command.len(), band.desc), (false, 2, None));
    // nothing asked: an empty band
    assert_eq!(
        Asked {
            start: 0,
            at: 0,
            lines: vec![]
        }
        .band(),
        Band::default()
    );
}

#[test]
fn a_box_and_escape_codes_are_left_out() {
    assert_eq!(
        plain("\x1b[2mdim\x1b[0m \x1b]8;;http://x\x07link\x1b]8;;\x07"),
        "dim link"
    );
    assert_eq!(unboxed("│ Bash command   │"), " Bash command");
}
