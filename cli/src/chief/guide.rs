//! The chief's guide, `prompts/chief.md`, with this bullpen's own path in its commands
//! (`{{bullpen}}`) and its brake's number (`{{chief_burst}}`): its system prompt, from a copy in its folder (`file`), and what
//! `bullpen chief guide` prints.

use super::folder;
use crate::args::Args;
use bullpen_core::paths::{prompts, self_bin};
use bullpen_core::{fail, Res};
use std::path::PathBuf;

pub fn text() -> Res<String> {
    let path = prompts().join("chief.md");
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(text
            .replace("{{bullpen}}", &self_bin().display().to_string())
            .replace("{{chief_burst}}", &super::gate::burst().to_string())),
        Err(e) => fail(format!("can't read the chief's guide, {}: {e}", path.display())),
    }
}

pub fn file() -> Res<PathBuf> {
    let path = folder().join("guide.md");
    std::fs::create_dir_all(folder())?;
    std::fs::write(&path, text()?)?;
    Ok(path)
}

pub fn cmd_guide(argv: &[String]) -> Res<i32> {
    Args::parse("chief guide", argv, &[]);
    print!("{}", text()?);
    Ok(0)
}
