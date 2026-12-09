//! A repository's verify skill: `.claude/skills/verify-*/SKILL.md` or
//! `.agents/skills/verify-*/SKILL.md`. A worker's footer and a full review name it in one
//! line, next to their rule on trying a change live (docs/rules.md); a repository without
//! one gets no text at all.

use std::path::Path;

const PLACES: &[&str] = &[".claude/skills", ".agents/skills"];

pub fn find(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for place in PLACES {
        let mut folders: Vec<String> = std::fs::read_dir(dir.join(place))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.starts_with("verify-"))
            .collect();
        folders.sort();
        for folder in folders {
            let path = format!("{place}/{folder}/SKILL.md");
            let Ok(text) = std::fs::read_to_string(dir.join(&path)) else {
                continue;
            };
            out.push((front_name(&text).unwrap_or(folder), path));
        }
    }
    out
}

fn front_name(text: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    lines
        .take_while(|l| l.trim_end() != "---")
        .find_map(|l| l.strip_prefix("name:"))
        .map(|v| v.trim().trim_matches(['"', '\'']).to_string())
        .filter(|v| !v.is_empty())
}

pub fn brief_line(dir: &Path, lead: &str) -> String {
    let found = find(dir);
    if found.is_empty() {
        return String::new();
    }
    let said: Vec<String> = found
        .iter()
        .map(|(name, path)| format!("`{name}` (`{path}`)"))
        .collect();
    let noun = if found.len() == 1 { "skill" } else { "skills" };
    format!(
        "\n{lead}To try a change live, use this repository's verify {noun}: {}.",
        said.join(", ")
    )
}

#[cfg(test)]
#[path = "tests/test_verify_skill.rs"]
mod tests;
