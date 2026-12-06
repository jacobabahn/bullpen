use super::*;

fn repo(name: &str) -> Repo {
    let mut r = Repo::new(std::env::temp_dir().join(name)).unwrap();
    r.cfg = Default::default();
    r
}

fn news(repo: Repo, lines: &[&str]) -> Unread {
    chiefs_news(repo, lines, &[])
}

fn chiefs_news(repo: Repo, lines: &[&str], chiefs: &[&str]) -> Unread {
    let records = lines.iter().map(|l| Record::parse(l).unwrap()).collect();
    Unread {
        repo,
        start: 0,
        end: 1,
        records,
        chiefs: chiefs.iter().map(|c| c.to_string()).collect(),
    }
}

fn at(stamp: &str) -> Stamp {
    parse(stamp).unwrap()
}

#[test]
fn a_batch_across_repositories_is_one_message_grouped_by_repository_first_come_first() {
    let read = [
        news(
            repo("tally"),
            &[
                "2026-11-15T14:03:00-06:00 [c1] BP-41 ready: bullpen · BP-41 is ready: Retry the import",
                "2026-11-15T14:04:00-06:00 [c1] BP-44 started: bullpen · BP-44 started",
            ],
        ),
        chiefs_news(
            repo("orchard"),
            &["2026-11-15T14:02:00-06:00 [chief] c1 coordinator-blocked: bullpen · c1 is blocked at a prompt: Allow?"],
            &["c1"],
        ),
        news(repo("quiet"), &[]),
    ];
    let said = digest(&read, at("2026-11-15T14:05:00-06:00")).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[0].starts_with("bullpen · news from 2 repositories since "),
        "{said}"
    );
    assert_eq!(
        &lines[1..],
        [
            "│ orchard: c1 is blocked at a prompt: Allow?",
            "│ tally: BP-41 is ready: Retry the import",
            "│ tally: BP-44 started",
        ]
    );
    assert_eq!(first_wake(&read), Some("2026-11-15T14:02:00-06:00"));
    assert_eq!(first_wake(&read[..1]), None);
}

#[test]
fn lines_that_only_ride_along_wake_nobody_and_nothing_makes_no_message() {
    let rides = [news(
        repo("tally"),
        &["2026-11-15T14:04:00-06:00 [c1] BP-44 started: bullpen · BP-44 started"],
    )];
    assert_eq!(first_wake(&rides), None);
    let said = digest(&rides, at("2026-11-15T14:05:00-06:00")).unwrap();
    assert!(said.starts_with("bullpen · news from 1 repository since "), "{said}");
    assert_eq!(
        digest(&[news(repo("tally"), &[])], at("2026-11-15T14:05:00-06:00")),
        None
    );
}
