use super::*;

#[test]
fn the_parent_is_first_and_each_has_its_start() {
    let above = above();
    let parent = i64::from(std::os::unix::process::parent_id());
    assert_eq!(above[0], (parent, started(parent).unwrap()));
    assert!(above.iter().all(|(pid, _)| *pid > 1));
}

#[test]
fn a_child_started_later_has_another_start_and_one_thats_gone_has_none() {
    let me = started(i64::from(std::process::id())).unwrap();
    assert_eq!(started(i64::from(std::process::id())).unwrap(), me);
    std::thread::sleep(std::time::Duration::from_millis(30)); // a tick is 10 ms
    let mut child = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    let pid = i64::from(child.id());
    assert_ne!(started(pid).unwrap(), me);
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(started(pid), None);
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_with_brackets_and_spaces_is_passed_over() {
    let stat = "42 (a) b (c)) S 7 42 42 0 -1 4194304 1 2 3 4 5 6 7 8 20 0 1 0 98765 1 2";
    assert_eq!(parent_and_start(stat), Some((7, 98765)));
    assert_eq!(parent_and_start("42 (cut) S 7"), None);
    assert_eq!(parent_and_start("nonsense"), None);
}
