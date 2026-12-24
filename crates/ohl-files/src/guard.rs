// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A file open in two programs, or in two windows of one: what one of them
//! saved is not lost to the other's save without a word.

use std::fmt;
use std::path::Path;

use crate::write_whole;

/// Why a text was not written over its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotWritten {
    /// The file says something else than what was last read or written of
    /// it: this. To be asked.
    Changed(String),
    /// It is not there any more, or cannot be read. To be asked.
    Gone,
    /// Anything else, in words.
    Failed(String),
}

impl fmt::Display for NotWritten {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NotWritten::Changed(_) => "another program wrote in the file since it was read here",
            NotWritten::Gone => "the file is not there any more, or cannot be read",
            NotWritten::Failed(e) => e,
        })
    }
}

/// Writes `text` to the file at `path` ([`write_whole`]) if that still says
/// `base`, what was last read or written of it. The file is read for it: its
/// time alone misses a write within the clock's step, and sees one that
/// changed nothing.
///
/// Another program writing between that look and the write is not seen: the
/// time of one write, not of an editing session.
pub fn write_over(path: &Path, base: &str, text: &str) -> Result<(), NotWritten> {
    match std::fs::read_to_string(path) {
        Ok(t) if t == base => {}
        Ok(t) => return Err(NotWritten::Changed(t)),
        Err(_) => return Err(NotWritten::Gone),
    }
    write_whole(path, text.as_bytes())
        .map_err(|e| NotWritten::Failed(format!("{}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_over_what_was_read() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-guard-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.join("a.ohls");
        let says = || std::fs::read_to_string(&at).unwrap();
        assert_eq!(write_over(&at, "", "new"), Err(NotWritten::Gone));
        assert!(!at.exists());
        std::fs::write(&at, "read").unwrap();
        write_over(&at, "read", "mine").unwrap();
        assert_eq!(says(), "mine");
        std::fs::write(&at, "theirs").unwrap();
        let no = write_over(&at, "mine", "mine again").unwrap_err();
        assert_eq!(no, NotWritten::Changed("theirs".into()));
        assert_eq!(says(), "theirs");
        // (No text: nothing to compare with.)
        std::fs::write(&at, [0xff, 0xfe]).unwrap();
        assert_eq!(write_over(&at, "theirs", "mine"), Err(NotWritten::Gone));
    }
}
