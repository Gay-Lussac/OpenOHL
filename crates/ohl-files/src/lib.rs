// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The files a user edits, as every program writes them: whole, so that a
//! crash never leaves half of one ([`write_whole`]), and never unasked over
//! what another program wrote in one since it was read ([`write_over`]), nor
//! over another file of the same name ([`Brought`]).
//! What can be made again (a report, a table, a drawing) needs neither.

mod brought;
mod guard;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
mod whole_file;

pub use brought::{Brought, NotBrought, WhenTaken, free_name};
pub use guard::{NotWritten, write_over};
pub use whole_file::write_whole;
