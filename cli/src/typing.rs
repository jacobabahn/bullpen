//! The part of a command that types into a pane (`tell`, `say`, `reply`): from there on a
//! failure may have left the words typed, so it exits MAYBE. A failure before it exits 1,
//! and typed nothing. `bullpen web` tells a person which by it (web/src/sends.rs).

use bullpen_core::Res;

/// The exit code of a failure that may have typed.
const MAYBE: i32 = 4;

/// Do it, the words typed in it.
pub fn typing(work: impl FnOnce() -> Res<()>) -> Res<i32> {
    match work() {
        Ok(()) => Ok(0),
        Err(e) => {
            eprintln!("bullpen: {e}");
            Ok(MAYBE)
        }
    }
}
