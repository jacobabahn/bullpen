use super::*;

#[test]
fn doctors_fail_and_warn_checks_are_lines_each_named_with_its_repository() {
    let found = json!({
        "shared": [{"name": "rex", "state": "ok", "text": "0.4"}, {"name": "watcher", "state": "fail", "text": "not running: run `bullpen up`"}],
        "repos": [{"repo": "/r/tally", "name": "tally", "checks": [
            {"name": "remote", "state": "warn", "text": "no origin"}, {"name": "hooks", "state": "skip", "text": ""}]}],
        "problems": [],
    });
    assert_eq!(
        lines(&found),
        [
            json!({"level": "fail", "kind": "doctor", "repo": null, "id": null, "text": "watcher: not running: run `bullpen up`"}),
            json!({"level": "warn", "kind": "doctor", "repo": "tally", "id": null, "text": "remote: no origin"}),
        ]
    );
}

#[test]
fn a_doctor_that_cant_run_says_so_and_isnt_run_again_before_its_time() {
    let d = Doctor::new(Inputs {
        state: std::env::temp_dir(),
        bullpen: "/nonexistent/bullpen".into(),
    });
    d.when_due();
    let deadline = Instant::now() + Duration::from_secs(5);
    while d.last().running && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let run = d.last();
    assert!(run.error.unwrap().contains("couldn't run bullpen doctor"));
    let started = run.started;
    d.when_due();
    assert_eq!(d.last().started, started);
}
