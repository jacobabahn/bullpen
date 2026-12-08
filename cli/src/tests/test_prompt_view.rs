use super::*;
use serde_json::json;

fn task() -> Target {
    Target {
        whose: "BP-1's worker".into(),
        named: vec!["BP-1".into()],
    }
}

#[test]
fn a_prompt_reads_as_its_question_its_options_and_how_to_answer() {
    let printed = json!({"who": "worker", "question": "Do you want to proceed?",
        "options": [["1", "Yes"], ["2", "No"]], "id": "b9a2aaa4da41", "screen": [], "draft": false});
    assert_eq!(
        lines(&printed, &task(), None),
        [
            "      who: BP-1's worker",
            " question: Do you want to proceed?",
            "           1. Yes",
            "           2. No",
            "     next: bullpen answer BP-1 KEY --prompt b9a2aaa4da41, with KEY 1 or 2; bullpen peek BP-1 shows what \
             it asks about",
        ]
    );
}

#[test]
fn the_next_line_wraps_under_itself_and_names_the_reviewers_screen() {
    let printed = json!({"who": "reviewer", "question": "Overwrite it? [y/N]",
        "options": [["y", "Yes"], ["n", "No"]], "id": "d9da7b4b598c", "draft": false});
    let out = lines(&printed, &task(), Some(60)).join("\n");
    assert!(out.contains("           y. Yes\n           n. No\n     next: bullpen answer BP-1 KEY"));
    assert!(out.lines().all(|l| l.chars().count() <= 60), "{out}");
    assert!(
        out.replace("\n           ", " ")
            .contains("bullpen peek BP-1 --review shows"),
        "{out}"
    );
}

#[test]
fn no_question_says_so_and_what_is_typed() {
    let coordinator = Target {
        whose: "c1 in shop".into(),
        named: ["--coordinator", "c1", "--repo", "/my shop"].map(String::from).to_vec(),
    };
    let printed = json!({"who": "coordinator", "question": null, "options": [], "id": null, "draft": true});
    assert_eq!(
        lines(&printed, &coordinator, None),
        [
            "      who: c1 in shop",
            " question: none on its screen now, and something is typed in its input box",
            "     next: bullpen peek --coordinator c1 --repo '/my shop' shows its screen",
        ]
    );
}

#[test]
fn the_keys_are_said_as_a_choice() {
    assert_eq!(either(&["1", "2", "3"]), "1, 2 or 3");
    assert_eq!(either(&["y", "n"]), "y or n");
    assert_eq!(either(&["1"]), "1");
}
