use super::*;

#[test]
fn a_command_line_runs_agy_by_its_name_or_its_path_or_as_a_script() {
    let agy = |c: &[u8]| argv_of(c);
    assert_eq!(
        agy(b"agy\0--model\0x\0"),
        Some(vec!["agy".into(), "--model".into(), "x".into()])
    );
    assert_eq!(
        agy(b"/home/me/.local/bin/agy\0"),
        Some(vec!["/home/me/.local/bin/agy".into()])
    );
    assert_eq!(
        agy(b"/bin/sh\0/tmp/fake/agy\0-i\0hi there\0"),
        Some(vec!["/tmp/fake/agy".into(), "-i".into(), "hi there".into()])
    );
    assert_eq!(agy(b"sh\0-c\0agy\0"), None);
    assert_eq!(agy(b"claude\0--resume\0agy\0"), None);
    assert_eq!(agy(b"agyx\0"), None);
    assert_eq!(agy(b"/x/bullpen-cli-test\0agy\0"), None);
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_is_read_with_its_folder_only_when_it_runs_agy() {
    let me = std::process::id();
    assert_eq!(of(Path::new("/proc"), me), None);
    let dir = std::env::temp_dir().join(format!("bullpen-cli-agy-proc-{me}"));
    let pid = dir.join("42");
    std::fs::create_dir_all(&pid).unwrap();
    std::fs::write(pid.join("cmdline"), b"agy\0--dangerously-skip-permissions\0").unwrap();
    let _ = std::fs::remove_file(pid.join("cwd"));
    std::os::unix::fs::symlink("/tmp/where", pid.join("cwd")).unwrap();
    let found = of(&dir, 42).unwrap();
    assert_eq!((found.pid, found.cwd), (42, PathBuf::from("/tmp/where")));
    assert_eq!(found.argv, ["agy", "--dangerously-skip-permissions"]);
    std::fs::remove_dir_all(&dir).unwrap();
}
