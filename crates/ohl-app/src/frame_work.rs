// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The heavy work of a frame spread over the next ones (2026-12-19: a
//! route ticked on a country network made the profile, the 3D view's
//! indexes and its other layers again in one frame, 600 ms): while
//! spreading is on ([`begin`], a large line), a view about to make again
//! something that takes long asks [`may_start`] first; once the frame has
//! taken [`BUDGET`], the answer is no, and the view keeps showing what it
//! has, asks for another frame and makes it then. The first asking in a
//! frame is always let start, so that all is made however long the rest
//! of a frame takes. Display only: what is made is the same, one or a few
//! frames later.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// What a frame may take before the heavy work left waits for the next.
pub const BUDGET: Duration = Duration::from_millis(30);

/// A line of more sections than this spreads its heavy work.
pub const SPREAD_ABOVE: usize = 2_000;

thread_local! {
    /// When this frame started, while spreading is on.
    static STARTED: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Whether some heavy work was let start in this frame.
    static TAKEN: Cell<bool> = const { Cell::new(false) };
    /// The tests: every line's heavy work spread, one piece a frame.
    static ONE_A_FRAME: Cell<bool> = const { Cell::new(false) };
}

/// The tests: every line's heavy work spread over the frames, one piece
/// in each (`on`), or as the line's size says.
#[cfg(test)]
pub fn one_a_frame(on: bool) {
    ONE_A_FRAME.set(on);
}

/// A frame starts: its heavy work spread over the next ones when
/// `spread`, else all made in it.
pub fn begin(spread: bool) {
    STARTED.set((spread || ONE_A_FRAME.get()).then(Instant::now));
    TAKEN.set(false);
}

/// Whether this frame spreads its heavy work (a large line, or the
/// tests' `one_a_frame`).
pub fn spreading() -> bool {
    STARTED.get().is_some()
}

/// Whether heavy work may be started in this frame: spreading off, the
/// first asking in the frame, or the frame has not taken [`BUDGET`] yet.
/// No: the caller keeps what it shows and asks for another frame.
pub fn may_start() -> bool {
    let Some(at) = STARTED.get() else {
        return true;
    };
    if !TAKEN.replace(true) {
        return true;
    }
    !ONE_A_FRAME.get() && at.elapsed() < BUDGET
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off, always; on, until the frame has taken its budget, and again
    /// in the next frame; the first asking of a frame always.
    #[test]
    fn heavy_work_waits_once_the_frame_took_its_budget() {
        begin(false);
        std::thread::sleep(BUDGET + Duration::from_millis(5));
        assert!(may_start());
        assert!(may_start());
        begin(true);
        assert!(may_start());
        assert!(may_start());
        std::thread::sleep(BUDGET + Duration::from_millis(5));
        assert!(!may_start());
        begin(true);
        assert!(may_start());
        // A frame whose other work took its budget: the first one starts,
        // the next waits.
        begin(true);
        std::thread::sleep(BUDGET + Duration::from_millis(5));
        assert!(may_start());
        assert!(!may_start());
        begin(false);
    }
}
