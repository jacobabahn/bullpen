//! fish's completion script: put in fish's completions folder as `bullpen.fish`, or sourced.

use super::{Cmd, Takes};

const HEAD: &str = r#"function __bullpen_needs_command
    test (count (commandline -opc)) -eq 1
end

function __bullpen_using
    set -l words (commandline -opc)
    test (count $words) -ge 2; and test "$words[2]" = "$argv[1]"
end

function __bullpen_ids
    set -l words (commandline -opc)
    set -l repo
    for i in (seq (count $words))
        if test "$words[$i]" = --repo; and set -q words[(math $i + 1)]
            set repo --repo (string replace -r -- '^~' $HOME $words[(math $i + 1)])
        else if string match -q -- '--repo=*' $words[$i]
            set repo --repo (string replace -r -- '^--repo=~' $HOME $words[$i] | string replace -- '--repo=' '')
        end
    end
    bullpen _complete ids $repo 2>/dev/null
end

complete -c bullpen -f
"#;

pub fn script(cmds: &[Cmd]) -> String {
    let mut out = HEAD.to_string();
    for c in cmds {
        out += &format!(
            "complete -c bullpen -n __bullpen_needs_command -a {} -d {}\n",
            c.name,
            quote(&c.help)
        );
    }
    for c in cmds {
        let when = format!("-n '__bullpen_using {}'", c.name);
        for o in &c.opts {
            let takes = match &o.takes {
                Takes::Nothing => String::new(),
                Takes::Repo => " -x -a '(bullpen _complete repos 2>/dev/null)'".into(),
                Takes::Choices(choices) => format!(" -x -a {}", quote(&choices.join(" "))),
                Takes::Files => " -r -F".into(),
                Takes::Text(_) => " -x".into(),
            };
            let long = o.name.trim_start_matches('-');
            out += &format!("complete -c bullpen {when} -l {long}{takes} -d {}\n", quote(&o.help));
        }
        let words = c.words();
        if !words.is_empty() {
            out += &format!("complete -c bullpen {when} -a {}\n", quote(&words.join(" ")));
        }
        if c.takes_ids() {
            out += &format!("complete -c bullpen {when} -a '(__bullpen_ids)'\n");
        }
    }
    out
}

pub(super) fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}
