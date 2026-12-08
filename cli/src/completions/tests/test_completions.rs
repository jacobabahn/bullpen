use super::*;
use crate::args::probe;

#[test]
fn every_listed_command_says_its_arguments_without_running() {
    for c in COMMANDS.iter().filter(|c| c.group.is_some()) {
        assert!(probe(c.run).is_some(), "{} ran without parsing its arguments", c.name);
    }
}

#[test]
fn a_command_comes_with_its_options_and_what_they_take() {
    let cmds = cmds();
    let go = cmds.iter().find(|c| c.name == "go").unwrap();
    let repo = go.opts.iter().find(|o| o.name == "--repo").unwrap();
    assert!(matches!(repo.takes, Takes::Repo));
    assert!(go.takes_ids());
    let ls = cmds.iter().find(|c| c.name == "ls").unwrap();
    assert!(!ls.takes_ids());
    assert!(ls.opts.iter().any(|o| o.name == "--all-repos"));
    let completions = cmds.iter().find(|c| c.name == "completions").unwrap();
    assert_eq!(completions.words(), ["zsh", "bash", "fish"]);
    assert!(!cmds.iter().any(|c| c.name.starts_with('_')));
}

#[test]
fn a_long_help_is_cut_at_a_word() {
    assert_eq!(short("a  short\n  one"), "a short one");
    let long = "word ".repeat(30);
    let cut = short(&long);
    assert!(cut.ends_with("word…"), "{cut}");
    assert!(cut.chars().count() <= HELP_WIDTH + 1);
}

#[test]
fn zsh_quotes_what_it_says() {
    let o = Opt {
        name: "--x".into(),
        help: "it's [this]".into(),
        takes: Takes::Choices(vec!["a".into(), "b".into()]),
    };
    assert_eq!(zsh::option(&o), "--x=[it's \\[this\\]]:value:(a b)");
    assert_eq!(zsh::quote("it's"), "'it'\\''s'");
}

#[test]
fn fish_quotes_what_it_says() {
    assert_eq!(fish::quote("it's a \\"), "'it\\'s a \\\\'");
}
