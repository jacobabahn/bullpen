use super::*;

const PATH: &str = "/home/me/.local/state/bullpen/repos/bullpen/briefs/BP-26.review-2.findings.md";

fn row(l: &str) -> (Kind, String, Vec<String>) {
    match line(l) {
        Line::Row { kind, words, details } => (kind, words, details),
        Line::Quote { .. } => panic!("{l} is a quote"),
    }
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_digest_has_its_heading_and_a_row_a_line_with_its_repository() {
    let text = "news from 2 repositories since 6:54 PM:\nbullpen: BP-30 accepted\norchard: c1 sent the chief: hi\n  and more\n\n  (the whole reply: `bullpen chief replies R3`)\nno repo here";
    let s = shape(text);
    let head = s.head.unwrap();
    assert_eq!((head.n, head.since.as_str()), (2, "6:54 PM"));
    assert_eq!(head.raw, "news from 2 repositories since 6:54 PM:");
    let repos: Vec<Option<&str>> = s.entries.iter().map(|e| e.repo.as_deref()).collect();
    assert_eq!(repos, [Some("bullpen"), Some("orchard"), None]);
    assert_eq!(s.entries[1].line, "c1 sent the chief: hi");
    assert_eq!(
        s.entries[1].more,
        strings(&["and more", "(the whole reply: `bullpen chief replies R3`)"])
    );
    assert_eq!(s.entries[1].raw.len(), 4, "the blank line is kept as it came");
    assert_eq!(
        shape("news from 1 repository since 7:00 PM:\nbullpen: BP-34 started")
            .head
            .unwrap()
            .n,
        1
    );
}

#[test]
fn a_line_that_isnt_a_digest_is_one_entry_its_lines_after_it_under_it() {
    let s = shape("BP-26 is ready: Board polish\n  a line of its own\n-old");
    assert!(s.head.is_none());
    assert_eq!(s.entries.len(), 1);
    assert_eq!(s.entries[0].line, "BP-26 is ready: Board polish");
    assert_eq!(s.entries[0].more, strings(&["a line of its own", "-old"]));
    assert_eq!(
        s.entries[0].raw,
        strings(&["BP-26 is ready: Board polish", "  a line of its own", "-old"])
    );
    assert!(shape("news from 2 repositories since :").head.is_none());
}

#[test]
fn each_line_has_its_kind_its_words_and_details_from_its_end() {
    assert_eq!(
        row("BP-30 accepted (merged PR #144, rebase)"),
        (
            Kind::Done,
            "BP-30 accepted".into(),
            strings(&["merged PR #144, rebase"])
        )
    );
    assert_eq!(
        row("After BP-30: BP-34 left alone (no overlap)."),
        (
            Kind::Plain,
            "After BP-30: BP-34 left alone.".into(),
            strings(&["no overlap"])
        )
    );
    let ready = format!(
        "BP-26 is ready: The sidebar's rows, but review still asks for changes after 2 rounds: findings in {PATH}; risk: medium · 593 lines in 9 files"
    );
    assert_eq!(
        row(&ready),
        (
            Kind::Needs,
            "BP-26 is ready: The sidebar's rows, but review still asks for changes after 2 rounds".into(),
            vec![
                format!("findings in {PATH}"),
                "risk: medium · 593 lines in 9 files".into()
            ]
        )
    );
    assert_eq!(
        row("BP-26 is ready: Board polish (1 commit, local branch); risk: low"),
        (
            Kind::Ready,
            "BP-26 is ready: Board polish".into(),
            strings(&["1 commit, local branch", "risk: low"])
        )
    );
    assert_eq!(row("OR-12 started (OR-11 was accepted)").0, Kind::Started);
    assert_eq!(row("OR-12 is working again").0, Kind::Started);
    assert_eq!(row("OR-12 is at a permission prompt: Allow rm?").0, Kind::Needs);
    assert_eq!(row("For the coordinator: OR-3 waits").0, Kind::Needs);
    assert_eq!(row("OR-9 approved by review and auto-accepted").0, Kind::Done);
    assert_eq!(row("OR-9 approved by reviewers").0, Kind::Plain);
    assert_eq!(row("OR-9 readying").0, Kind::Plain);
    assert_eq!(
        row("c4 is idle (nothing waits)").1,
        "c4 is idle",
        "a coordinator's line leads too"
    );
}

#[test]
fn a_line_of_a_shape_nobody_knows_is_plain_and_whole() {
    assert_eq!(
        row("a line of a shape nobody knows (really)"),
        (Kind::Plain, "a line of a shape nobody knows (really)".into(), vec![])
    );
    assert_eq!(row("BP-3x started").1, "BP-3x started");
    assert_eq!(Kind::Started.mark(), "working");
    assert_eq!(Kind::Plain.mark(), "done");
}

#[test]
fn facts_are_taken_only_at_the_end_or_before_but() {
    assert_eq!(
        row("OR-1 is ready (a, b), but it waits").1,
        "OR-1 is ready, but it waits"
    );
    assert_eq!(row("OR-1 is ready (a) for now").2, Vec::<String>::new());
    assert_eq!(row("OR-1 is ready (a (b))").2, Vec::<String>::new());
}

#[test]
fn a_coordinators_message_to_the_chief_is_a_quote() {
    assert_eq!(
        line("c1 sent the chief: Line 1"),
        Line::Quote {
            who: "c1".into(),
            said: "Line 1".into()
        }
    );
    assert!(matches!(line("c12 answered the chief: Done."), Line::Quote { .. }));
    assert!(matches!(line("c1 told the chief: no"), Line::Row { .. }));
    assert!(is_quote_note(
        "(3 more lines; the whole reply: `bullpen chief replies R3`)"
    ));
    assert!(!is_quote_note("(the whole reply: `bullpen chief replies R`)"));
    assert!(!is_quote_note("the whole reply: `bullpen chief replies R3`"));
}

#[test]
fn words_are_cut_into_ids_code_and_paths() {
    let b = bits("BP-26 ran `make test` on ~/a/b.rs, not /tmp, see BP-3x and xBP-4.");
    assert_eq!(
        b,
        [
            Bit::Id("BP-26".into()),
            Bit::Text(" ran ".into()),
            Bit::Code("make test".into()),
            Bit::Text(" on ".into()),
            Bit::Path("~/a/b.rs".into()),
            Bit::Text(", not /tmp, see BP-3x and xBP-4.".into()),
        ]
    );
    assert_eq!(
        bits(&format!("findings in {PATH}")),
        [Bit::Text("findings in ".into()), Bit::Path(PATH.into())]
    );
    assert_eq!(
        bits("a:/b/c x/y/z"),
        [Bit::Text("a:/b/c x/y/z".into())],
        "a path starts a word"
    );
    assert_eq!(
        bits("`` and `a\nb`"),
        [
            Bit::Text("`".into()),
            Bit::Code(" and ".into()),
            Bit::Text("a\nb`".into())
        ]
    );
    assert_eq!(bits("/a/b/"), [Bit::Path("/a/b".into()), Bit::Text("/".into())]);
    assert_eq!(file_name(PATH), "BP-26.review-2.findings.md");
}

#[test]
fn a_diff_line_is_known_by_its_start() {
    assert!(is_diff("@@ -1 +1 @@") && is_diff("--- a/x") && is_diff("+++ b/x"));
    assert!(!is_diff("-old") && !is_diff("+new"));
}

#[test]
fn a_line_whose_last_space_is_more_than_a_byte_reads_without_a_panic() {
    for text in [
        "BP-1 is ready: Fix the\u{a0}thing",
        "BP-2 is ready: tidy\u{3000}up",
        "BP-3 is ready: a\u{a0}b: findings in\u{3000}x.md",
    ] {
        assert!(matches!(line(text), Line::Row { .. }), "{text}");
    }
}
