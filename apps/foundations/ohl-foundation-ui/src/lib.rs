// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! OHL-Foundations as a panel: a structure's foundation picked, seen in 3D,
//! calculated and checked. In active development.
//!
//! The panel and its state are here; the program that has the structure open
//! draws them ([`FoundationPanel::ui`]) and hands over the structure
//! ([`Host`], [`Structure`]). Nothing here knows which program that is, so
//! the same panel can stand in a window of its own.
//!
//! - **Numbers** come from `ohl_foundation_link` alone, the functions the
//!   command line calls: both give the same.
//! - **No verdict of its own:** the panel shows what a norm plugin says, in
//!   the plugin's words, and "calculated, not checked" without one.
//! - **What is not judged and what is NOT ON THE SAFE SIDE** stands beside
//!   the outcome, never behind a scroll bar.
//! - **A result that is out of date is no result:** it is greyed, and no
//!   outcome is shown before it is run again.

mod files;
mod panel;
mod results;
mod scene;
mod times;
mod work;

pub use files::Settings;
pub use panel::{Asked, FoundationPanel, GUIDE, Host, TITLE};
pub use times::{Size, Times};
pub use work::{Loads, Structure};
