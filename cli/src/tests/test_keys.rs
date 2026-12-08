use super::*;

#[test]
fn the_config_line_is_found_however_it_is_spaced() {
    let text = "-- mine\ndofile(\"/a/lua/keys.lua\").setup{ bin = \"x\" }\ndofile ( '~/b/keys.lua' ) . setup{}\n";
    assert_eq!(keys_in_config(text), ["/a/lua/keys.lua", "~/b/keys.lua"]);
}

#[test]
fn other_files_and_other_calls_are_not_the_keys_line() {
    assert!(keys_in_config("dofile(\"/a/lua/watch.lua\").setup{}").is_empty());
    assert!(keys_in_config("dofile(\"/a/keys.lua\")").is_empty());
    assert!(keys_in_config("dofile(\"/a/keys.lua\").start{}").is_empty());
    assert!(keys_in_config("dofile(\"/a/\"keys.lua\").setup{}").is_empty()); // a quote inside
                                                                             // a match that fails doesn't hide the next one
    assert_eq!(keys_in_config("dofile(dofile(\"/k/keys.lua\").setup)"), ["/k/keys.lua"]);
}

#[test]
fn a_tilde_is_the_home_folder() {
    let home = user_home();
    assert_eq!(expanduser("~/x/keys.lua"), PathBuf::from(format!("{home}/x/keys.lua")));
    assert_eq!(expanduser("/x/keys.lua"), PathBuf::from("/x/keys.lua"));
    assert_eq!(expanduser("~other/x"), PathBuf::from("~other/x"));
}

#[test]
fn only_the_persons_own_rex_whose_config_loads_these_keys_is_reloaded() {
    let keys = Path::new("/b/lua/keys.lua");
    let ours = "dofile(\"/b/lua/keys.lua\").setup{ bin = \"/b/bin/bullpen\" }\n";
    assert!(reaches_the_persons_rex(None, false, ours, keys));
    assert!(!reaches_the_persons_rex(Some(OsStr::new("")), false, ours, keys));
    assert!(!reaches_the_persons_rex(
        Some(OsStr::new("/scratch/rex")),
        false,
        ours,
        keys
    ));
    assert!(!reaches_the_persons_rex(None, true, ours, keys));
    assert!(!reaches_the_persons_rex(
        None,
        false,
        "dofile(\"/a/lua/keys.lua\").setup{}",
        keys
    ));
    assert!(!reaches_the_persons_rex(None, false, "", keys));
}

#[test]
fn a_reload_needs_no_news_and_the_others_tell_the_person_to_run_it() {
    let (news, board) = keys_changed_news_and_board_line(&Reload::Done);
    assert_eq!(news, None);
    assert_eq!(
        board,
        "Keys changed: Rex's config was reloaded, so the cmd+; keys run the new ones"
    );
    let (news, board) = keys_changed_news_and_board_line(&Reload::LeftToYou);
    assert_eq!(
        news.as_deref(),
        Some("Keys changed: tell the person to run `rex config reload` (the cmd+; keys run the old ones until then)")
    );
    assert_eq!(board, KEYS_CHANGED);
    let (news, board) = keys_changed_news_and_board_line(&Reload::Failed("rex: no server".into()));
    assert_eq!(
        news.as_deref(),
        Some(
            "Keys changed, and `rex config reload` failed: rex: no server. Tell the person to run it (the cmd+; keys \
             run the old ones until then)"
        )
    );
    assert_eq!(
        board,
        "Keys changed: `rex config reload` failed (rex: no server): run it once Rex is fixed"
    );
}
