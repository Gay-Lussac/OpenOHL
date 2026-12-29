// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The exit status of the commands that check something, the same in each
//! (2026-12-24): 0 everything checked and kept, 1 something not kept, 2 an
//! error, 3 nothing found that is not kept, but not everything was checked.
//! A script that takes 0 for "the line is in order" is then never told so
//! of what was not looked at.

use std::process::ExitCode;

/// What a check says as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Everything checked, everything kept.
    Kept,
    /// Something is not kept.
    Broken,
    /// Nothing found that is not kept; not everything was checked.
    NotAllChecked,
}

impl Verdict {
    /// Of a check that found `broken` things not kept and left `left_out`
    /// things unchecked: what is not kept goes first.
    pub fn of(broken: usize, left_out: usize) -> Self {
        match (broken, left_out) {
            (0, 0) => Self::Kept,
            (0, _) => Self::NotAllChecked,
            _ => Self::Broken,
        }
    }

    /// [`Verdict::of`] with every note the command printed: one that says
    /// something is not checked leaves it open too
    /// ([`ohl_clearance::not_checked::left_out`], the rule of the windows
    /// and the reports; 2026-12-29).
    pub fn with_notes(broken: usize, left_out: usize, notes: &[String]) -> Self {
        Self::of(
            broken,
            left_out + ohl_clearance::not_checked::left_out(notes),
        )
    }

    /// Its exit status.
    pub fn status(self) -> u8 {
        match self {
            Self::Kept => 0,
            Self::Broken => 1,
            Self::NotAllChecked => 3,
        }
    }
}

/// The exit code of a check run (2: an error, said).
pub fn exit(result: Result<Verdict, String>) -> ExitCode {
    match result {
        Ok(v) => ExitCode::from(v.status()),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

/// What the last line of a check adds of the notes that say something was
/// not checked (none: nothing).
pub fn left_out_words(left_out: usize) -> String {
    match left_out {
        0 => String::new(),
        1 => "; NOT ALL CHECKED: see the note".into(),
        n => format!("; NOT ALL CHECKED: see the {n} notes"),
    }
}

/// The line of a check whose notes alone say that something was not checked
/// (its own list of it is empty).
pub fn see_the_notes(open: usize) -> String {
    let words = left_out_words(open);
    words.trim_start_matches("; ").to_owned()
}

#[cfg(test)]
mod tests {
    use super::Verdict;

    #[test]
    fn a_note_not_checked_leaves_a_check_open_and_one_not_safe_does_not() {
        let of = |note: &str| Verdict::with_notes(0, 0, &[note.to_owned()]);
        assert_eq!(of("S1: NOT CHECKED: no points"), Verdict::NotAllChecked);
        assert_eq!(of("NOT ALL CHECKED: S1"), Verdict::NotAllChecked);
        assert_eq!(of("NOT ON THE SAFE SIDE: no creep"), Verdict::Kept);
    }

    #[test]
    fn what_is_not_kept_goes_before_what_was_not_checked() {
        let status = |a, b| Verdict::of(a, b).status();
        assert_eq!(
            [status(0, 0), status(2, 0), status(2, 5), status(0, 5)],
            [0, 1, 1, 3]
        );
    }
}
