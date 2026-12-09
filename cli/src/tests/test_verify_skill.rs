use super::*;
use std::path::PathBuf;

fn checkout(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bullpen-cli-verify-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn skill(dir: &Path, path: &str, text: &str) {
    let file = dir.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

#[test]
fn a_checkout_without_a_verify_skill_gets_no_text() {
    let dir = checkout("none");
    assert_eq!(brief_line(&dir, "- "), "");
    skill(&dir, ".claude/skills/tidy/SKILL.md", "---\nname: verify-tidy\n---\n");
    skill(&dir, ".claude/skills/verify-empty/README.md", "no SKILL.md here");
    skill(&dir, ".agents/skills/verifyx/SKILL.md", "not a verify- folder");
    assert_eq!(find(&dir), vec![]);
    assert_eq!(brief_line(&dir, "- "), "");
}

#[test]
fn a_verify_skill_is_named_by_its_front_matter_on_one_line() {
    let dir = checkout("one");
    skill(
        &dir,
        ".claude/skills/verify-app/SKILL.md",
        "---\ndescription: drive it\nname: \"check-the-app\"\n---\n\n# name: not this\n",
    );
    let said = brief_line(&dir, "- ");
    assert!(said.starts_with("\n- "));
    assert_eq!(said.matches('\n').count(), 1);
    assert!(
        said.contains("`check-the-app` (`.claude/skills/verify-app/SKILL.md`)"),
        "{said}"
    );
}

#[test]
fn without_a_name_in_front_matter_the_folder_names_it() {
    let dir = checkout("folder");
    skill(
        &dir,
        ".agents/skills/verify-site/SKILL.md",
        "# Verify the site\n\nname: not front matter\n",
    );
    assert_eq!(
        find(&dir),
        vec![(
            "verify-site".to_string(),
            ".agents/skills/verify-site/SKILL.md".to_string()
        )]
    );
}

#[test]
fn every_verify_skill_goes_in_the_one_line() {
    let dir = checkout("two");
    skill(&dir, ".agents/skills/verify-b/SKILL.md", "---\nname: b\n---\n");
    skill(&dir, ".claude/skills/verify-a/SKILL.md", "---\nname: a\n---\n");
    let names: Vec<String> = find(&dir).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["a", "b"]);
    let said = brief_line(&dir, "   ");
    assert_eq!(said.matches('\n').count(), 1);
    assert!(said.contains("`.claude/skills/verify-a/SKILL.md`") && said.contains("`.agents/skills/verify-b/SKILL.md`"));
}
