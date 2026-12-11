// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tick menus' button text, as both applications show it (their
//! `options_menu`s stay in each: they differ in how a submenu's button
//! shows the whole title).

/// The longest text a tick menu's button shows, characters.
pub const MENU_TITLE: usize = 40;

/// A tick menu button's text: at most [`MENU_TITLE`] characters, cut with
/// "…".
#[inline]
pub fn shortened(title: &str) -> String {
    if title.chars().count() <= MENU_TITLE {
        title.to_owned()
    } else {
        let mut s: String = title.chars().take(MENU_TITLE - 1).collect();
        s.push('…');
        s
    }
}
