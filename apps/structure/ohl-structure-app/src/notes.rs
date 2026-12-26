// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The notes of a result in their box ([`ohl_ui::notes`]): what is not on
//! the safe side or not checked in red and first, a red one that does not
//! fit counted above the box (2026-12-26).

use eframe::egui;
use ohl_structure_link::state::{NOT_ALL_CHECKED_NOTE, NOT_SAFE_NOTE};
use ohl_ui::notes::{Tone, toned};

/// How a note is written: red with the words that keep a result from
/// passing ([`ohl_structure_link::state`]), else plain.
pub(crate) fn tone(note: &str) -> Tone {
    match note.contains(NOT_SAFE_NOTE) || note.contains(NOT_ALL_CHECKED_NOTE) {
        true => Tone::Red,
        false => Tone::Plain,
    }
}

/// `notes` in the box `id`, `height` px high at first; nothing without any.
pub(crate) fn show<S: AsRef<str>>(
    ui: &mut egui::Ui,
    id: &'static str,
    height: f32,
    notes: impl IntoIterator<Item = S>,
) {
    let list = toned(notes, tone);
    if !list.is_empty() {
        ohl_ui::notes::notes(ui, id, height, &list);
    }
}
