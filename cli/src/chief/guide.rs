//! The chief's guide, `prompts/chief.md`, with this bullpen's own path in its commands
//! (`{{bullpen}}`) and its brake's number (`{{chief_burst}}`), and for an Antigravity chief
//! `prompts/chief-agy.md` after it (its news by wake, `{{wait}}`): Claude Code's system prompt (in its
//! command), Antigravity's in its first message, and what `bullpen chief guide`
//! prints. The chief's record keeps the hash of the guide it was given; when the guide
//! changes, what changed comes with its next news (`change`), as a coordinator's guide
//! news does, and the record then has the new one (`given`).

use super::{record, save};
use crate::args::Args;
use bullpen_core::json::s;
use bullpen_core::marks::NEWS;
use bullpen_core::paths::{prompts, self_bin};
use bullpen_core::task::AgentKind;
use bullpen_core::{fail, Res};

fn read(name: &str) -> Res<String> {
    let path = prompts().join(name);
    std::fs::read_to_string(&path).or_else(|e| fail(format!("can't read the chief's guide, {}: {e}", path.display())))
}

pub fn text_for(agy: bool) -> Res<String> {
    let mut text = read("chief.md")?;
    if agy {
        text = format!("{}\n\n{}", text.trim_end(), read("chief-agy.md")?);
    }
    Ok(text
        .replace("{{bullpen}}", &self_bin().display().to_string())
        .replace("{{chief_burst}}", &super::gate::burst().to_string())
        .replace("{{wait}}", &super::agy::wait_command()))
}

pub fn text() -> Res<String> {
    text_for(AgentKind::of(&record()) == AgentKind::Agy)
}

pub fn cmd_guide(argv: &[String]) -> Res<i32> {
    Args::parse("chief guide", argv, &[]);
    print!("{}", text()?);
    Ok(0)
}

pub struct Change {
    pub said: String,
    text: String,
}

pub fn change() -> Option<Change> {
    let rec = record();
    let had = s(&rec, "guide");
    let text = text().ok()?;
    if had.is_empty() || crate::guide::guide_hash(&text) == had {
        return None;
    }
    let old = crate::guide::old_guide(had).ok().flatten();
    let (line, more) = crate::guide::guide_news(old.as_deref(), &text)?;
    let own = |l: &str| {
        l.replace("coordinator guide", "guide")
            .replace("`bullpen guide`", "`bullpen chief guide`")
    };
    let mut said = vec![format!("{NEWS}{}", own(&line))];
    said.extend(more.iter().map(|l| own(l)));
    Some(Change {
        said: said.join("\n"),
        text,
    })
}

pub fn given(change: &Change) {
    let mut rec = record();
    if crate::guide::give_guide(&mut rec, &change.text)
        .and_then(|_| save(&rec))
        .is_err()
    {
        eprintln!("bullpen: the chief's guide wasn't noted as given");
    }
}
