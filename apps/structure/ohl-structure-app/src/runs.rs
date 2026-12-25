// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The answer of a calculation worked out beside a window. A thread that
//! ended without one (a panic) answers too, with an error: before
//! (2026-12-24), some windows then started the same calculation again at
//! every frame, and others looked as if Run had not been pressed.

use std::sync::mpsc::{Receiver, TryRecvError};

/// What a calculation that ended without an answer says.
pub(crate) const STOPPED: &str =
    "the calculation stopped without an answer (a fault in the program)";

/// The answer on `rx`, when the calculation has ended; none while it works.
pub(crate) fn answer<T>(rx: &Receiver<Result<T, String>>) -> Option<Result<T, String>> {
    match rx.try_recv() {
        Ok(r) => Some(r),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(STOPPED.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_that_ends_without_an_answer_is_an_error() {
        let (tx, rx) = std::sync::mpsc::channel::<Result<u8, String>>();
        assert_eq!(answer(&rx), None);
        tx.send(Ok(1)).unwrap();
        assert_eq!(answer(&rx), Some(Ok(1)));
        let ended = std::thread::spawn(move || {
            let _held = tx;
            std::panic::resume_unwind(Box::new("a fault"));
        });
        assert!(ended.join().is_err());
        assert_eq!(answer(&rx), Some(Err(STOPPED.to_owned())));
    }
}
