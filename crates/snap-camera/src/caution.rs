//! Safety net for changing settings on a camera.
//!
//! The driver is C code: a camera that answers in an unforeseen way can take
//! the whole program down with it, and systemd would start it right into the
//! same crash again. So a note is left before touching the settings and removed
//! afterwards. If it is still there at the next start, the booth keeps its hands
//! off the settings and the camera at least takes photos.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static NOTE: OnceLock<PathBuf> = OnceLock::new();

/// A new version may well have fixed it: its number is in the note.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where to leave the note. Without it there is no safety net (tests).
pub(crate) fn keep_note_in(dir: &Path) {
    let _ = NOTE.set(dir.join("camera-settings.busy"));
}

/// The last attempt never came to an end.
pub(crate) fn went_wrong() -> bool {
    NOTE.get().is_some_and(|p| is_ours(p))
}

fn is_ours(note: &Path) -> bool {
    std::fs::read_to_string(note).is_ok_and(|v| v == VERSION)
}

/// Remove the note: all went well, or the operator wants another attempt.
pub(crate) fn clear() {
    if let Some(p) = NOTE.get() {
        let _ = std::fs::remove_file(p);
    }
}

/// Run `work` with the note in place.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn watched<T>(work: impl FnOnce() -> T) -> T {
    if let Some(p) = NOTE.get() {
        let _ = std::fs::write(p, VERSION);
    }
    let done = work();
    clear();
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_note_of_this_version_counts() {
        let note = std::env::temp_dir().join(format!("snap-note-{}", std::process::id()));
        assert!(!is_ours(&note));
        std::fs::write(&note, "0.0.1").unwrap();
        assert!(!is_ours(&note));
        std::fs::write(&note, VERSION).unwrap();
        assert!(is_ours(&note));
        std::fs::remove_file(&note).unwrap();
    }
}
