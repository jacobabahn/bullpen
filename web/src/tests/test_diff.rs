use super::*;

const DIFF: &str = "diff --git a/src/a.rs b/src/a.rs
index 1111..2222 100644
--- a/src/a.rs
+++ b/src/a.rs
@@ -1,3 +1,4 @@ fn main() {
 one
-two
+deux
+trois
\\ No newline at end of file

Uncommitted (not in any commit yet):

diff --git a/b.txt b/b.txt
--- a/b.txt
+++ b/b.txt
@@ -1 +1 @@
-<script>
+x
diff --git a/logo.png b/logo.png
Binary files a/logo.png and b/logo.png differ
untracked: notes.md
";

#[test]
fn a_change_is_its_files_and_their_hunks() {
    let v = parse(DIFF);
    let files = v["files"].as_array().unwrap();
    let paths: Vec<&str> = files.iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["src/a.rs", "b.txt", "logo.png", "notes.md"]);
    let a = &files[0];
    assert_eq!(
        (a["added"].as_u64(), a["removed"].as_u64(), a["uncommitted"].as_bool()),
        (Some(2), Some(1), Some(false))
    );
    assert_eq!(a["hunks"][0]["at"], "@@ -1,3 +1,4 @@ fn main() {");
    assert_eq!(
        a["hunks"][0]["lines"],
        json!([" one", "-two", "+deux", "+trois", "\\ No newline at end of file"])
    );
    assert_eq!(files[1]["uncommitted"], true);
    assert_eq!(
        files[1]["hunks"][0]["lines"],
        json!(["-<script>", "+x"]),
        "text, for the page to set as text"
    );
    assert_eq!(files[2]["binary"], true);
    assert_eq!(
        (
            files[3]["untracked"].as_bool(),
            files[3]["hunks"].as_array().unwrap().len()
        ),
        (Some(true), 0)
    );
    assert_eq!((v["note"].as_str(), v["cut"].as_bool()), (Some(""), Some(false)));
}

#[test]
fn no_change_is_a_note() {
    let v = parse("BP-3 has no changes against origin/main.\n");
    assert_eq!(v["files"], json!([]));
    assert_eq!(v["note"], "BP-3 has no changes against origin/main.");
}

#[test]
fn a_long_change_is_cut() {
    let mut text = String::from("diff --git a/x b/x\n@@ -1 +1 @@\n");
    for _ in 0..MOST + 5 {
        text.push_str("+line\n");
    }
    let v = parse(&text);
    assert_eq!(v["files"][0]["hunks"][0]["lines"].as_array().unwrap().len(), MOST);
    assert_eq!(v["files"][0]["added"], MOST + 5, "counted whole");
    assert_eq!(v["cut"], true);
}
