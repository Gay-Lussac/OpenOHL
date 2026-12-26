// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **ASCE 10-97** (*Design of Latticed Steel Transmission Structures*,
//! American Society of Civil Engineers, 1998) for OpenOHL's structures —
//! members, joints and the bolt tools' minimum distances — as a plugin
//! (`structure-code-pole-plugin` world): the code OpenOHL's core had as its
//! default member check (`ohl_structures_fe::asce10`, its branches of
//! `check`, `plates` and `bolt_rules`), moved out of the core unchanged
//! (decided 2026-11-17: "yes go ahead with your recommendations"; moved
//! 2026-11-18, the second round after SIA 263:2013). Built, in active
//! development, not approved yet.
//!
//! **Bundled with OpenOHL** and found before the user's plugins; every
//! structure without `[analysis] capacity`, or naming `"asce10-97"`, is
//! checked by it (the default; the old name an alias of its method
//! `asce10-97`, nothing rewritten).
//!
//! - `member-check-full` (`check-members-full`): the members, every load
//!   case in one call, with everything the core's check read
//!   ([`check`], [`asce10`]); `member-check`'s `check-members` (the
//!   smaller record) is refused: without the section's and the forces'
//!   details the check would not be ASCE 10-97's.
//! - `joint-check` (and `joint-check-full`, `joint-check-moments`): a
//!   member's bolts in a gusset plate or cover; a weld between two plates
//!   is not checked (ASCE 10-97 gives no weld resistance) ([`joints`]).
//! - `joint-check-groups` (2026-11-19): a joint's bolt groups under the
//!   members' forces together, each bolt by 4.3.2, 4.4, 4.5 ([`groups`]).
//! - `bolt-distances` (and `bolt-distances-full`): ASCE 10-97 4.5 with the
//!   bolt's force; without an analysis the most one bolt can pass into
//!   the part: the smaller of its own design shear capacity (4.3.2,
//!   [`asce10::bolt_shear`]; third round, 2026-11-18) and its bearing cap
//!   1.5 f_u d t (4.4, [`asce10::bearing_cap`]; 2026-11-24).
//! - `pole-check` (2026-12-22, O4 stage 3): steel pole shafts by
//!   **ASCE/SEI 48-19**, method `asce48-19` ([`poles`], [`asce48`]), which
//!   the core had until then; the governing section of each load case.
//! - `layout-practice`: none (OpenOHL's default practice).
//! - **Parameters**: none — neither standard's strengths have a factor
//!   to set ([`params`]); a parameter file `Plugins/asce10.toml` that is not
//!   empty is refused, so that a value meant for it is never silently left
//!   out.
//!
//! What it does as the other lattice code plugin does (reading the
//! interface's records, buckling lengths from bracing, a member's ends and
//! usage, plates, bends, bolt groups) is in `plugins/codes/lattice-common`
//! (`ohl-lattice-common`, 2026-12-01, 2026-12-25), re-exported under this
//! plugin's module paths; this plugin hands in its code's resistances,
//! factors and clauses.
//!
//! Build with `cargo build --release --target wasm32-wasip2`; its own
//! tests with `cargo test` (natively).

pub mod asce10;
pub mod asce48;
pub mod bends;
pub use ohl_lattice_common::bracing;
pub mod check;
pub mod groups;
pub mod joints;
pub mod lengths;
pub mod limits;
pub mod memo;
pub mod model;
pub mod params;
pub use ohl_lattice_common::pole;
pub mod poles;
#[cfg(test)]
mod tests;
#[cfg(target_arch = "wasm32")]
mod wasm;

#[cfg(test)]
#[path = "../../lattice-common/plugin/undefined_tests.rs"]
mod undefined_tests;
