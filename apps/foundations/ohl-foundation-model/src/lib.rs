// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! OHL-Foundations' data: the ground at a site ([`ground`], `.ohlgr`), the
//! types of foundations ([`foundation`], `.ohlfo`) and the loads a
//! structure puts on them ([`loads`]). In active development.
//!
//! **A calculator; the norms are plugins** (decided 2026-12-22). The
//! application calculates forces, resistances, settlements and tilts by
//! published methods and gives no verdict. Every factor and every limit is
//! a norm plugin's, and the plugin judges. So nothing here is a value of a
//! standard, not even as a default.
//!
//! **Every ground value says where it comes from** ([`origin::Given`]): a
//! test, a report, a typical value, an assumption. A value nobody gave is
//! missing ([`origin::Missing`]), never filled in silently.

pub mod bends;
pub mod bodies;
pub mod boreholes;
pub mod choice;
pub mod clash;
pub mod corner;
pub mod foundation;
pub mod ground;
pub mod inside;
#[cfg(test)]
mod inside_tests;
pub mod laps;
pub mod library;
pub mod loads;
pub mod origin;
pub mod parts;
#[cfg(test)]
mod parts_tests;
pub mod piles;
pub mod plan;
pub mod problem;
pub mod quantities;
pub mod relief;
pub mod steel;
#[cfg(test)]
mod steel_tests;
#[cfg(test)]
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
pub mod units;
