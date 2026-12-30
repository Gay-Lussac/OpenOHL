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
//!   the plugin's words, and "calculated, no design code" without one.
//! - **What is not judged and what is NOT ON THE SAFE SIDE** stands beside
//!   the outcome, never behind a scroll bar.
//! - **A result that is out of date is no result:** it is greyed, and no
//!   outcome is shown before it is run again.
//! - **A file edited keeps all that was not changed**, byte for byte: comments,
//!   keys the program does not know, line ends. It is written by Save alone, and
//!   never over what someone else wrote there meanwhile without a question.
//! - **Nothing assumed looks like the user's own:** a new foundation or ground
//!   is empty, and what is missing says so.

mod adding;
mod barring;
mod boring;
mod brief;
mod carry;
mod choose;
mod copying;
mod corner;
mod doc;
mod edit;
mod files;
mod forms;
mod found;
mod ground_drawing;
mod handles;
mod inside_forms;
mod kinds;
mod lie;
mod measures;
pub mod notes;
mod of_line;
mod pages;
mod panel;
mod parts_drawing;
mod parts_forms;
mod parts_page;
mod picked;
mod piling;
mod results;
mod scene;
mod section;
mod section_steel;
mod seen;
mod slope_section;
mod take_in;
#[cfg(test)]
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
mod times;
mod tree;
mod undersides;
mod work;

pub use ohl_foundation_calc::report::LoadCases;

pub use adding::{ADD_A_FOUNDATION, ADD_GUIDE};
pub use barring::{BARS_GUIDE, SET_BARS};
pub use boring::{HOLES_GUIDE, SET_BOREHOLES};
pub use brief::{Brief, Governs, Meant, about_words, in_brief, in_brief_and_full, states_on};
pub use choose::ChoiceAt;
pub use copying::{COPY_GUIDE, START_FROM_A_COPY};
pub use files::Settings;
pub use handles::{DEPTHS_GUIDE, HANDLES_GUIDE};
pub use kinds::{TYPE, TypeEntry, types_menu};
pub use of_line::OfLine;
pub use ohl_foundation_link::open;
pub use ohl_foundation_link::profiles::profiles;
pub use ohl_foundation_model::inside::Profiles;
pub use pages::{EDIT_GUIDE, GROUND_GUIDE, MEASURED_GUIDE, SAVE_GUIDE};
pub use panel::{Asked, FoundationPanel, GIVING_GUIDE, GUIDE, Host, SLOPE_GUIDE, TITLE};
pub use parts_page::{PARTS_GUIDE, PartsPage, Shipped, Wanted};
pub use piling::{ADD_MICROPILES, PILES_GUIDE};
pub use section::{AS_WIDE, SECTION_GUIDE, STEEL_INSIDE};
pub use seen::{SEEN_GUIDE, Seen, SeenAt};
pub use times::{Size, Times};
pub use work::{At, Loads, Longest, Question, Structure};
