use super::*;

#[test]
fn what_exec_session_returns_is_read_by_its_fields() {
    let v = json!({"ok": false, "code": 2, "output": "fatal: not a git repository\r\n", "timed_out": false});
    assert_eq!(
        ran_guess102(&v),
        Ran {
            ok: false,
            code: 2,
            output: "fatal: not a git repository\r\n".into()
        }
    );
    assert_eq!(ran_guess102(&json!({})).code, -1);
}

#[test]
fn without_rex_it_runs_here_with_both_outputs() {
    let argv: Vec<String> = ["sh", "-c", "echo out; echo err >&2; exit 3"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let r = here(&argv, Path::new("/")).unwrap();
    assert_eq!((r.ok, r.code, r.output.as_str()), (false, 3, "out\nerr\n"));
}
