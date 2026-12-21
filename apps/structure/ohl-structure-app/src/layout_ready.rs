// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What would keep Lay out joints from laying out much**, seen before
//! *Run* (2026-12-21): the legs and chords standing turned off the tower's
//! faces. A tower from the generators, drawn by hand or imported has no
//! turns or wrong ones; its legs then stand 45° off and next to no member
//! lies flat on them (measured on two invented towers: 0 of 63 and 0 of 44
//! joints whole; 24 and 5 with the angles oriented first).
//!
//! The look is Orient angles' own, from the tower's outline alone (no
//! joint is worked out), on a thread of its own and once per version of
//! the file. Nothing is written by it.

use std::sync::mpsc::Receiver;

use ohl_structure_link::{LayoutRecord, OrientAsk, OrientKind, OrientMethod, SectionLibrary};
use ohl_structures::LibraryItem as _;

/// Turned by more than this off how Orient angles would stand it, a leg or
/// chord is counted, degrees: more than a bent plate takes at a joint with
/// both faces' members (a limit of this look, not a standard's).
pub const TURNED_OFF_DEG: f64 = 10.0;

/// The legs and chords standing turned off how they should: their flanges
/// in the tower's faces, heel out. (Those Orient angles or a run turned
/// before are left out: they were weighed joint by joint.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TurnedOff {
    /// The legs and chords looked at.
    pub of: usize,
    /// Of them turned off, their turn not given in the file.
    pub free: usize,
    /// Of them turned off, their turn given in the file (by hand, by an
    /// import).
    pub given: usize,
}

impl TurnedOff {
    /// How many are turned off.
    pub fn count(&self) -> usize {
        self.free + self.given
    }

    /// What is wrong, in a sentence.
    pub fn words(&self) -> String {
        format!(
            "{} of the {} legs and chords stand turned off the tower's faces. The bracing does \
             not lie flat on their outer faces, so most of their joints would be left.",
            self.count(),
            self.of
        )
    }
}

/// The legs and chords of the file `text` standing turned off the tower's
/// faces; none when each stands in them (or the file does not read).
pub fn turned_off(text: &str, library: &SectionLibrary) -> Option<TurnedOff> {
    let run = ohl_structure_link::orient_angles(
        text,
        library,
        &OrientAsk {
            method: OrientMethod::Outline,
            ..Default::default()
        },
    )
    .ok()?;
    let rec = ohl_structures::StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map(|t| LayoutRecord::of(&t))
        .unwrap_or_default();
    let chords = |list: &[ohl_structure_link::OrientedMember]| -> usize {
        list.iter().filter(|o| o.kind == OrientKind::Chord).count()
    };
    let off = |list: &[ohl_structure_link::OrientedMember]| -> usize {
        list.iter()
            .filter(|o| o.kind == OrientKind::Chord && o.turn.abs() > TURNED_OFF_DEG)
            .filter(|o| {
                !rec.oriented.contains_key(&o.member)
                    && !rec.rolled.contains_key(&o.member)
                    && !rec.plane_turns.contains_key(&o.member)
            })
            .count()
    };
    let found = TurnedOff {
        of: chords(&run.turned) + chords(&run.kept) + chords(&run.same),
        free: off(&run.turned),
        given: off(&run.kept),
    };
    (found.count() > 0).then_some(found)
}

/// The look at one version of the file, worked out beside the window.
pub struct Look {
    key: (u64, u64),
    rx: Option<Receiver<Option<TurnedOff>>>,
    found: Option<TurnedOff>,
}

impl Look {
    /// A look at `text` (the file's revision and the libraries' stamp:
    /// `key`) started.
    pub fn start(key: (u64, u64), text: String, library: SectionLibrary) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(turned_off(&text, &library));
        });
        Self {
            key,
            rx: Some(rx),
            found: None,
        }
    }

    /// Whether it is of `key`.
    pub fn is_of(&self, key: (u64, u64)) -> bool {
        self.key == key
    }

    /// It is still looking (its answer not taken yet).
    #[cfg(test)]
    pub(crate) fn looking(&self) -> bool {
        self.rx.is_some()
    }

    /// What it found; true beside it while it works.
    pub fn found(&mut self) -> (Option<&TurnedOff>, bool) {
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(f) => {
                    self.found = f;
                    self.rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => self.rx = None,
            }
        }
        (self.found.as_ref(), self.rx.is_some())
    }
}
