//! bash's completion script: sourced (or put in bash-completion's completions folder as
//! `bullpen`), it registers `_bullpen` with complete.

use super::{Cmd, Takes};

const HEAD: &str = r#"_bullpen_ids() {
  local repo=() i
  for (( i = 2; i < COMP_CWORD; i++ )); do
    case ${COMP_WORDS[i]} in
      --repo)
        if [[ ${COMP_WORDS[i+1]} == = ]]; then
          repo=(--repo "${COMP_WORDS[i+2]/#\~/$HOME}")
        else
          repo=(--repo "${COMP_WORDS[i+1]/#\~/$HOME}")
        fi ;;
    esac
  done
  bullpen _complete ids "${repo[@]}" 2>/dev/null | cut -f1
}

_bullpen() {
  local cur=${COMP_WORDS[COMP_CWORD]} prev=${COMP_WORDS[COMP_CWORD-1]}
  if [[ $cur == = ]]; then
    cur=""
  elif [[ $prev == = ]]; then
    prev=${COMP_WORDS[COMP_CWORD-2]}
  fi
  if (( COMP_CWORD == 1 )); then
"#;

const TAIL: &str = r#"  esac
  if [[ $prev == --repo ]]; then
    COMPREPLY=($(compgen -W "$(bullpen _complete repos 2>/dev/null)" -- "$cur"))
  elif [[ " $files " == *" $prev "* ]]; then
    COMPREPLY=($(compgen -f -- "$cur"))
  elif [[ " $texts " == *" $prev "* ]]; then
    COMPREPLY=()
  elif [[ $cur == -* ]]; then
    COMPREPLY=($(compgen -W "$opts" -- "$cur"))
  else
    (( ids )) && words="$words $(_bullpen_ids)"
    COMPREPLY=($(compgen -W "$words" -- "$cur"))
  fi
}

complete -F _bullpen bullpen
"#;

pub fn script(cmds: &[Cmd]) -> String {
    let names: Vec<&str> = cmds.iter().map(|c| c.name).collect();
    let mut out = HEAD.to_string();
    out += &format!(
        "    COMPREPLY=($(compgen -W \"{}\" -- \"$cur\"))\n    return\n  fi\n",
        names.join(" ")
    );
    out += "  local opts=\"\" files=\"\" texts=\"\" words=\"\" ids=0\n  case \"${COMP_WORDS[1]} $prev\" in\n";
    for c in cmds {
        for o in &c.opts {
            if let Takes::Choices(choices) = &o.takes {
                out += &format!(
                    "    \"{} {}\") COMPREPLY=($(compgen -W \"{}\" -- \"$cur\")); return ;;\n",
                    c.name,
                    o.name,
                    choices.join(" ")
                );
            }
        }
    }
    out += "  esac\n  case ${COMP_WORDS[1]} in\n";
    for c in cmds {
        let opts: Vec<&str> = c.opts.iter().map(|o| o.name.as_str()).collect();
        let files = options(c, |t| matches!(t, Takes::Files));
        let texts = options(c, |t| matches!(t, Takes::Text(_)));
        out += &format!(
            "    {}) opts=\"{}\"; files=\"{}\"; texts=\"{}\"; words=\"{}\"; ids={} ;;\n",
            c.name,
            opts.join(" "),
            files.join(" "),
            texts.join(" "),
            c.words().join(" "),
            u8::from(c.takes_ids())
        );
    }
    out + TAIL
}

fn options(c: &Cmd, kind: impl Fn(&Takes) -> bool) -> Vec<&str> {
    c.opts
        .iter()
        .filter(|o| kind(&o.takes))
        .map(|o| o.name.as_str())
        .collect()
}
