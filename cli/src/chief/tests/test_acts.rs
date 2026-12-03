use super::*;

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn the_chief_may_read_and_say_but_not_act() {
    for name in [
        "repos", "ls", "show", "diff", "peek", "prompt", "stats", "later", "say", "chief", "doctor",
    ] {
        assert!(may(name, &argv(&[])), "{name}");
    }
    for name in [
        "accept", "close", "drop", "start", "resume", "tell", "brief", "add", "config", "up", "go",
    ] {
        assert!(!may(name, &argv(&[])), "{name}");
    }
}

#[test]
fn a_flag_that_acts_is_refused_by_any_prefix_argparse_takes() {
    assert!(!may("doctor", &argv(&["--all-repos", "--fix"])));
    assert!(!may("doctor", &argv(&["--fi"])));
    assert!(!may("issues", &argv(&["--now"])));
    assert!(may("doctor", &argv(&["--all-repos", "--json"])));
    assert!(may("show", &argv(&["BP-3", "--", "--fix"])));
    assert!(!may("rules", &argv(&["--edit"])));
    assert!(!may("diff", &argv(&["BP-3", "--pane"])));
    assert!(may("diff", &argv(&["BP-3", "--stat"])));
    for flag in ["--score=clear,small,low,yes", "--why", "--area", "--brief-file"] {
        assert!(!may("issue", &argv(&["12", flag])), "{flag}");
    }
    assert!(may("issue", &argv(&["12"])));
}

#[test]
fn news_is_the_chiefs_only_as_recent_lines() {
    assert!(!may("news", &argv(&[])));
    assert!(!may("news", &argv(&["--follow"])));
    assert!(may("news", &argv(&["--recent", "--all-repos"])));
    assert!(may("news", &argv(&["--rec=5"])));
}

#[test]
fn its_acts_are_what_waits_on_the_person_and_none_of_them_reads() {
    for name in ACTS {
        assert!(!may(name, &argv(&[])), "{name}");
    }
    for name in ["tell", "brief", "add", "config", "up", "later"] {
        assert!(!ACTS.contains(&name), "{name}");
    }
}
