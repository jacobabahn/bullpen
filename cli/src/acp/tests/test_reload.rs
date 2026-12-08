use super::*;
use std::os::unix::fs::PermissionsExt;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("bullpen-reload-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn program(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_program_renamed_into_place_is_rebuilt_once_and_not_while_a_build_runs() {
    let d = scratch("renamed");
    let exe = d.join("bullpen");
    program(&exe, "#!/bin/sh\n");
    let p = Program::at(exe.clone());
    assert!(!p.rebuilt(|| false), "the same file");
    let tmp = d.join(".bullpen.1");
    program(&tmp, "#!/bin/sh\necho new\n");
    std::fs::rename(&tmp, &exe).unwrap();
    assert!(!p.rebuilt(|| true), "not while a build runs");
    assert!(p.rebuilt(|| false));
    assert!(!p.rebuilt(|| false), "once a change");
}

#[test]
fn a_missing_empty_or_unexecutable_program_isnt_rebuilt() {
    let d = scratch("missing");
    let exe = d.join("bullpen");
    program(&exe, "#!/bin/sh\n");
    let p = Program::at(exe.clone());
    std::fs::remove_file(&exe).unwrap();
    assert!(!p.rebuilt(|| false));
    std::fs::write(&exe, "").unwrap();
    assert!(!p.rebuilt(|| false));
    std::fs::write(&exe, "#!/bin/sh\necho half\n").unwrap();
    assert!(!p.rebuilt(|| false), "not executable");
}

#[test]
fn a_carry_comes_back_whole_from_its_file_which_goes() {
    let d = scratch("carry");
    let file = d.join("carry");
    let carry = Carry {
        sessions: [("bullpen-1".to_string(), PathBuf::from("/p"))].into(),
        pending: "{\"id\":1}\n{\"id\":2,\"text\":\"half a lin\u{e9}".as_bytes()[..30].to_vec(),
    };
    carry.save(&file).unwrap();
    assert_eq!(Carry::take(&file), carry);
    assert!(!file.exists());
    assert_eq!(Carry::take(&file), Carry::default());
}
