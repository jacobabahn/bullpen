use serde_json::json;

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bullpen-desktop-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_missing_file_or_one_that_isnt_an_object_is_empty() {
    let dir = scratch("unread");
    assert!(read(&dir.join("settings.json")).is_empty());
    std::fs::create_dir_all(&dir).unwrap();
    for text in ["", "not json", "[1, 2]", "356"] {
        std::fs::write(dir.join("settings.json"), text).unwrap();
        assert!(read(&dir.join("settings.json")).is_empty(), "{text:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keeping_a_value_makes_the_folder_and_leaves_the_others() {
    let dir = scratch("keep");
    let file = dir.join("bullpen-desktop").join("settings.json");
    keep(&file, "theme", json!("dark")).unwrap();
    keep(&file, "width", json!(400)).unwrap();
    keep(&file, "width", json!(420)).unwrap();
    let all = read(&file);
    assert_eq!(all.get("width"), Some(&json!(420)));
    assert_eq!(all.get("theme"), Some(&json!("dark")));
    assert_eq!(std::fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}
