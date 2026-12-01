//! Who may change the person's own settings, the default global config.json
//! (~/.config/bullpen): not a worker or reviewer, by its pane, and not a bullpen whose
//! state folder isn't the default one (a trial run that was given a state folder of its
//! own, but not a settings file). A global config.json that isn't the default one is
//! whoever's made it, and reading isn't refused.

use bullpen_core::config::{default_config_path, global_config_path};
use bullpen_core::paths::{default_state, home_path, resolve, state};
use bullpen_core::repo::lookup_block;
use bullpen_core::{fail, Res};

/// Fails, saying why, when this process may not write the global config.json.
pub fn check_global_write() -> Res<()> {
    let path = global_config_path();
    if resolve(&path) != resolve(&default_config_path()) {
        return Ok(());
    }
    let file = home_path(&path);
    if resolve(&state()) != resolve(&default_state()) {
        return fail(format!(
            "not changing {file}: BULLPEN_STATE is {}, so this bullpen is apart from the person's, but the settings \
             file is theirs. Set XDG_CONFIG_HOME to a folder of its own too (or, to change the person's settings, \
             run it without BULLPEN_STATE)",
            home_path(state())
        ));
    }
    if let Some(who) = agent_here()? {
        return fail(format!(
            "not changing {file}: this is {who}'s pane, and those settings are the person's, for every repository. \
             To try settings out, set XDG_CONFIG_HOME, BULLPEN_STATE and BULLPEN_REX to a scratch folder's"
        ));
    }
    Ok(())
}

/// The worker or reviewer in whose pane this runs, in words; None anywhere else.
fn agent_here() -> Res<Option<String>> {
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    Ok(lookup_block(Some(&block))?.and_then(|(_, role)| agent_of(&role)))
}

/// A pane's role, when it is an agent's: "BP-3" is its worker's, "BP-3 review" its reviewer's.
fn agent_of(role: &str) -> Option<String> {
    if matches!(role, "" | "coordinator" | "board") {
        return None;
    }
    Some(match role.strip_suffix(" review") {
        Some(id) => format!("{id}'s reviewer"),
        None => format!("{role}'s worker"),
    })
}
