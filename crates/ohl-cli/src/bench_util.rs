// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the benchmarks share: a time in milliseconds, an error as text and
//! a batch of moves.

use std::time::Instant;

use ohl_session::{Command, Session};

/// The time since `t`, ms.
pub(crate) fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// An error as its text.
pub(crate) fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Every structure of `ids` moved by `dx` (one command).
pub(crate) fn move_all(s: &mut Session, user: &str, ids: &[String], dx: f64) -> Result<(), String> {
    let commands: Vec<Command> = ids
        .iter()
        .filter_map(|id| {
            let p = s.line().structure(id)?.position;
            Some(Command::MoveStructure {
                id: id.clone(),
                position: [p[0] + dx, p[1], p[2]],
            })
        })
        .collect();
    s.apply(user, Command::Batch { commands }).map_err(err)?;
    Ok(())
}
