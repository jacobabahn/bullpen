use serde_json::json;

use super::*;
use crate::theme::pal;

fn known() -> HashSet<String> {
    ["orchard/OR-7".to_string()].into_iter().collect()
}

fn rich_of(words: &str, known: &HashSet<String>) -> Rich {
    let ctx = Ctx {
        repo: "orchard".into(),
        known,
        size: 14.0,
    };
    let mut r = Rich::new();
    r.bits(words, &ctx, &pal(false));
    r
}

#[test]
fn a_tasks_id_is_a_link_only_when_the_sidebar_lists_it_in_that_repository() {
    let k = known();
    let r = rich_of("OR-7 is ready, after OR-6", &k);
    assert_eq!(r.whole, "OR-7 is ready, after OR-6");
    assert_eq!(r.links.len(), 1);
    assert_eq!(
        (r.links[0].start, r.links[0].end, r.links[0].id.as_str()),
        (0, 4, "orchard/OR-7")
    );
    assert_eq!(r.spans.len(), 2, "both IDs are set apart");
    assert!(r.spans.iter().all(|s| s.weight == Some(600.0)));
}

#[test]
fn a_path_shows_its_file_name_and_copies_whole_and_code_is_code() {
    let k = known();
    let r = rich_of("findings in /a/b/c.md, run `make`", &k);
    assert_eq!(r.whole, "findings in c.md, run make");
    assert_eq!(
        r.copies,
        [(12..16, "/a/b/c.md".to_string()), (22..26, "`make`".to_string())]
    );
    assert!(r.spans.iter().all(|s| s.mono));
}

#[test]
fn a_tag_or_bullpen_leads_the_words() {
    let p = pal(false);
    let mut r = Rich::new();
    Tag::Repo("orchard".into()).put(&mut r, &p);
    assert_eq!(r.whole, "orchard\u{2002}");
    assert_eq!(r.spans[0].bg, Some(p.hover));
    let mut r = Rich::new();
    Tag::From.put(&mut r, &p);
    assert_eq!((r.whole.as_str(), r.spans[0].size), ("bullpen\u{2002}", Some(11.5)));
}

#[test]
fn a_quote_is_long_once_past_four_lines_and_more_keeps_it_open() {
    let mut q = Quotes::default();
    assert!(!q.measured("n/3", WORDS_LH * 4.0), "four lines fit");
    assert!(q.measured("n/3", WORDS_LH * 6.0));
    assert!(q.long.contains("n/3"));
    assert!(!q.measured("n/3", WORDS_LH * 6.0), "nothing new");
    q.turn("n/3");
    assert!(q.open.contains("n/3"));
    assert!(!q.measured("n/3", WORDS_LH * 2.0), "open, it isn't measured");
    assert!(q.long.contains("n/3"), "known to be cut over a redraw");
    q.turn("n/3");
    assert!(q.measured("n/3", WORDS_LH * 2.0), "a wider chat may fit it");
    assert!(!q.long.contains("n/3"));
}

const DIGEST: &str = "news from 2 repositories since 6:54 PM:\norchard: OR-7 started (ran `make`)\n  more\nbullpen: c1 sent the chief: hi";

fn copy_of_digest() -> Copy {
    let mut st = App::new("http://127.0.0.1:1".into());
    st.fleet = json!({"repos": []});
    build(&st, &json!({"id": "n1", "kind": "news", "text": DIGEST}), &pal(false)).1
}

#[test]
fn a_copy_over_several_rows_gives_their_lines_as_they_came() {
    let copy = copy_of_digest();
    let whole: Vec<(Option<&str>, Range<usize>)> = copy.keys.iter().map(|(k, _)| (Some(k.as_str()), 0..1)).collect();
    assert_eq!(copied(&copy, &whole).as_deref(), Some(DIGEST));
    let two = [(Some("news/details/0"), 0..3), (Some("news/who/1"), 0..2)];
    assert_eq!(
        copied(&copy, &two).as_deref(),
        Some("orchard: OR-7 started (ran `make`)\n  more\nbullpen: c1 sent the chief: hi")
    );
}

#[test]
fn a_copy_in_one_text_gives_code_and_paths_whole_and_the_rest_as_drawn() {
    let copy = copy_of_digest();
    assert_eq!(
        copied(&copy, &[(Some("news/details/0"), 5..7)]).as_deref(),
        Some("`make`")
    );
    assert_eq!(copied(&copy, &[(Some("news/details/0"), 0..3)]), None);
    assert_eq!(
        copied(&copy, &[(Some("news/details/0"), 0..8)]).as_deref(),
        Some("ran `make`")
    );
    assert_eq!(copied(&copy, &[(Some("elsewhere"), 0..3), (Some("nor"), 0..1)]), None);
}

#[test]
fn a_copy_in_one_row_drops_bullpen_gives_a_repository_as_it_came_and_paths_whole() {
    let mut st = App::new("http://127.0.0.1:1".into());
    st.fleet = json!({"repos": []});
    let text = "OR-7 is ready: notes at /a/b/c.md";
    let copy = build(&st, &json!({"id": "n2", "kind": "news", "text": text}), &pal(false)).1;
    let words = copy.copies.texts["news/words/0"].clone();
    let all = 0..words.len();
    let got = copied(&copy, &[(Some("news/words/0"), all)]).unwrap();
    assert!(
        got.ends_with("/a/b/c.md") && !got.contains("bullpen") && !got.contains(GAP),
        "{got:?} from {words:?}"
    );
    assert_eq!(copied(&copy, &[(Some("news/words/0"), 0..3)]), None);
    let digest = copy_of_digest();
    let row = digest.copies.texts["news/words/0"].clone();
    let got = copied(&digest, &[(Some("news/words/0"), 0..row.len())]).unwrap();
    assert!(got.starts_with("orchard: OR-7"), "{got:?} from {row:?}");
}
