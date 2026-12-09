use super::*;

fn args(v: Vec<String>) -> String {
    v.join(" ")
}

#[test]
fn each_action_is_the_persons_own_chief_command() {
    let c = |a: &str, body: Value| command(a, &body).map(args);
    assert_eq!(
        c("tell", json!({"text": "what's waiting?\nall of it"})),
        Ok("chief tell -- what's waiting? all of it".into())
    );
    assert_eq!(
        c("now", json!({"text": "stop", "others": 2})),
        Ok("chief tell --now --others 2 --queued -- stop".into())
    );
    assert_eq!(
        c("answer", json!({"key": "1", "prompt": "ab12"})),
        Ok("answer --chief --prompt ab12 1".into())
    );
    assert_eq!(
        c("answer", json!({"key": "1,3", "prompt": "ab12"})),
        Ok("answer --chief --prompt ab12 1,3".into())
    );
    assert_eq!(c("start", json!({})), Ok("chief up".into()));
    assert_eq!(c("hold", json!({})), Ok("chief hold".into()));
    assert_eq!(c("release", json!({})), Ok("chief hold --release".into()));
    assert!(c("tell", json!({"text": "  "})).is_err());
    assert!(c("answer", json!({"key": "1"})).is_err());
    assert!(c("answer", json!({"key": "1,1", "prompt": "ab12"})).is_err());
    assert!(c("answer", json!({"key": "1,;rm", "prompt": "ab12"})).is_err());
    assert!(c("accept", json!({}))
        .unwrap_err()
        .contains("isn't something the page does to the chief"));
}

#[test]
fn an_ask_is_answered_yes_or_no_by_its_id() {
    assert_eq!(answer("A3", "yes").map(args), Ok("chief yes A3".into()));
    assert_eq!(answer("A12", "no").map(args), Ok("chief no A12".into()));
    assert!(answer("A3; rm", "yes").is_err());
    assert!(answer("3", "yes").is_err());
    assert!(answer("A3", "maybe").is_err());
}

#[test]
fn the_chiefs_actions_run_in_its_folder_or_before_one_was_started_in_the_state_folder() {
    let dir = std::env::temp_dir().join(format!("bullpen-web-chief-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("chief")).unwrap();
    let with = json!({"chief": {"folder": dir.join("chief")}});
    assert_eq!(whose(&with, Path::new("/state")).root, dir.join("chief"));
    let w = whose(&json!({"chief": null}), Path::new("/state"));
    assert_eq!(
        (w.root, w.repo, w.id),
        (PathBuf::from("/state"), "".into(), "chief".to_string())
    );
    let _ = std::fs::remove_dir_all(dir);
}

fn log_with(n: usize) -> (PathBuf, Vec<u64>) {
    let dir = std::env::temp_dir().join(format!("bullpen-web-log-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut text = String::new();
    let mut at = Vec::new();
    for i in 0..n {
        at.push(text.len() as u64);
        text += &format!(
            "{{\"act\": \"say\", \"n\": {i}, \"said\": \"{}\"}}\n",
            "x".repeat(i % 700)
        );
    }
    std::fs::write(dir.join("log.jsonl"), text).unwrap();
    (dir, at)
}

#[test]
fn the_log_newest_first_a_page_at_a_time_each_entry_with_where_it_starts() {
    let (dir, at) = log_with(120);
    let page = log_page(&dir, None);
    let ns: Vec<u64> = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["n"].as_u64().unwrap())
        .collect();
    assert_eq!(ns, (70..120).rev().collect::<Vec<_>>());
    assert_eq!(page["more"], true);
    assert_eq!(page["entries"][0]["at"], at[119]);
    let earlier = log_page(&dir, Some(at[70]));
    let first = &earlier["entries"].as_array().unwrap();
    assert_eq!((first[0]["n"].clone(), first.len()), (json!(69), LOG_PAGE));
    let last = log_page(&dir, Some(at[20]));
    assert_eq!(last["entries"].as_array().unwrap().len(), 20);
    assert_eq!(last["more"], false);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_line_being_written_or_that_doesnt_parse_is_left_out_and_no_log_is_none() {
    let (dir, _) = log_with(3);
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join("log.jsonl"))
        .unwrap();
    std::io::Write::write_all(&mut f, b"not json\n{\"act\": \"acc").unwrap();
    let page = log_page(&dir, None);
    let ns: Vec<u64> = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["n"].as_u64().unwrap())
        .collect();
    assert_eq!(ns, [2, 1, 0]);
    assert_eq!(log_page(&dir.join("none"), None), json!({"entries": [], "more": false}));
    let _ = std::fs::remove_dir_all(dir);
}
