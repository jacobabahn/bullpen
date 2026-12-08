//! zsh's completion script: autoloaded from a `_bullpen` file on fpath, or sourced after
//! compinit (then it registers itself with compdef).

use super::{Cmd, Fill, Opt, Pos, Takes};
use crate::args::Nargs;

const HEAD: &str = r#"#compdef bullpen

_bullpen_repos() {
  local -a repos
  repos=(${(f)"$(bullpen _complete repos 2>/dev/null)"})
  _wanted repos expl 'repository' compadd -a repos
}

_bullpen_ids() {
  local -a ids repo
  local i
  for (( i = 1; i < $#words; i++ )); do
    case $words[i] in
      (--repo) repo=(--repo "${words[i+1]/#\~/$HOME}") ;;
      (--repo=*) repo=(--repo "${${words[i]#--repo=}/#\~/$HOME}") ;;
    esac
  done
  ids=(${(f)"$(bullpen _complete ids $repo 2>/dev/null)"})
  ids=(${ids/$'\t'/:})
  _describe -t tasks 'task' ids
}

_bullpen() {
  local -a commands
  commands=(
"#;

const TAIL: &str = r#"
if [[ $zsh_eval_context[-1] == loadautofunc ]]; then
  _bullpen "$@"
else
  compdef _bullpen bullpen
fi
"#;

pub fn script(cmds: &[Cmd]) -> String {
    let mut out = HEAD.to_string();
    for c in cmds {
        out += &format!("    {}\n", quote(&format!("{}:{}", c.name, c.help)));
    }
    out +=
        "  )\n  if (( CURRENT == 2 )); then\n    _describe -t commands 'bullpen command' commands\n    return\n  fi\n";
    out += "  local cmd=$words[2]\n  shift words\n  (( CURRENT-- ))\n  case $cmd in\n";
    for c in cmds {
        out += &format!("    ({})\n      _arguments", c.name);
        let specs = c.opts.iter().map(option).chain(c.pos.iter().map(positional));
        for spec in specs {
            out += &format!(" \\\n        {}", quote(&spec));
        }
        out += " ;;\n";
    }
    out += "  esac\n}\n";
    out + TAIL
}

pub(super) fn option(o: &Opt) -> String {
    let help = o.help.replace('[', "\\[").replace(']', "\\]");
    match &o.takes {
        Takes::Nothing => format!("{}[{help}]", o.name),
        Takes::Repo => format!("{}=[{help}]:repository:_bullpen_repos", o.name),
        Takes::Choices(c) => format!("{}=[{help}]:value:({})", o.name, c.join(" ")),
        Takes::Files => format!("{}=[{help}]:file:_files", o.name),
        Takes::Text(m) => format!("{}=[{help}]:{}: ", o.name, m.to_lowercase()),
    }
}

fn positional(p: &Pos) -> String {
    let at = match p.nargs {
        Nargs::One => ":",
        Nargs::Maybe => "::",
        Nargs::Any | Nargs::Some => "*:",
    };
    let action = match &p.fill {
        Fill::Ids => "_bullpen_ids".to_string(),
        Fill::Choices(c) => format!("({})", c.join(" ")),
        Fill::Nothing => " ".to_string(),
    };
    format!("{at}{}:{action}", p.name.replace(':', "\\:"))
}

pub(super) fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}
