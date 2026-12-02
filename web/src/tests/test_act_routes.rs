use super::*;

#[test]
fn a_tours_notes_come_as_html_and_a_steps_patch_as_hunks() {
    let shown = tour(
        json!({"id": "BP-1", "state": "current", "path": "/state/tours/BP-1.json",
                            "steps": [{"n": 1, "title": "The parser", "note": "Reads **one** line <b>", "check": "Is `x` kept?",
                                       "hunks": []},
                                      {"n": 2, "title": "Old", "note": "", "hunks": []}]}),
    );
    assert!(shown.get("path").is_none());
    assert_eq!(
        shown["steps"][0]["html"],
        "<p>Reads <strong>one</strong> line &lt;b&gt;</p>"
    );
    assert!(shown["steps"][0].get("note").is_none());
    assert_eq!(shown["steps"][0]["check_html"], "<p>Is <code>x</code> kept?</p>");
    assert_eq!(shown["steps"][0]["check"], "Is `x` kept?"); // for an Ask
    assert!(shown["steps"][1].get("check_html").is_none()); // a tour that's older than checks

    let step = tour(json!({"n": 1, "of": 2, "title": "The parser", "note": "Look.",
                           "diff": "diff --git a/x b/x\n@@ -1 +1 @@\n-a\n+b\n"}));
    assert_eq!(step["change"]["files"][0]["hunks"][0]["lines"], json!(["-a", "+b"]));
    assert!(step.get("diff").is_none());
}
