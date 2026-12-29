// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The type of a foundation under four legs, changed afterwards: each foot by
//! itself, tied two by two, or all four. The sizes that still apply stay, and
//! it is one step of Undo. Chosen on the page Measures or over the 3D view.

use eframe::egui;
use ohl_foundation_model::foundation::FoundationType;
use ohl_ui::tool_window;
use toml_edit::DocumentMut;

use crate::adding::unfit_table;
use crate::corner::{by_beams, metres};
use crate::forms::AS_THE_BEAM;

use crate::pages::Page;
use crate::panel::{FoundationPanel, Host};
use crate::picked::{Kept, at};
use crate::tree;

/// Its name on the page and over the 3D view.
pub const TYPE: &str = "Type of foundation";

const HELP: &str = "Which feet stand on one body. The sizes that still apply stay: a pad's width, \
     height and depth become the beam's, and back; the chimney, the bars in it and the concrete are \
     as they were. Taking the beams out takes their bars and their stiffness out too. One step of \
     Undo brings all of it back.";

/// Which feet stand on one body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tied {
    Each,
    Along,
    Across,
    All,
}

impl Tied {
    pub const EVERY: [Self; 4] = [Self::Each, Self::Along, Self::Across, Self::All];

    pub fn name(self) -> &'static str {
        match self {
            Self::Each => "One footing for each foot",
            Self::Along => "Feet tied two by two, along the line",
            Self::Across => "Feet tied two by two, across the line",
            Self::All => "All four feet tied",
        }
    }

    /// That of the foundation with `values`; none: another one (pads tied by
    /// thin beams, a slab, a pole's).
    pub fn of(values: &toml::Table) -> Option<Self> {
        values.get("footing")?;
        if !values.contains_key("frame") {
            return Some(Self::Each);
        }
        by_beams(values).then(
            || match at(values, "frame.ties").and_then(toml::Value::as_str) {
                Some("along") => Self::Along,
                Some("across") => Self::Across,
                _ => Self::All,
            },
        )
    }

    /// Makes `d` one of this type, its measures kept.
    pub fn make(self, d: &mut DocumentMut) -> Result<(), String> {
        let values = (d.to_string().parse::<toml::Table>()).map_err(|e| e.to_string())?;
        if Self::of(&values) == Some(self) {
            return Ok(());
        }
        if self == Self::Each {
            // (Its feet have the beams' width, height and depth already.)
            tree::remove(d, "frame");
            return Ok(());
        }
        if !by_beams(&values) {
            if !values.contains_key("frame") {
                tree::add_table(d, "frame", false)?;
            }
            // (As wide as the narrower side of a pad: the other one stays, a
            // wider corner.)
            let [across, along] = [AS_THE_BEAM[0], AS_THE_BEAM[1]];
            let side = |w: [&str; 2]| metres(&values, w[0]);
            let narrow = match (side(across), side(along)) {
                (Some(a), Some(b)) if b < a => along,
                (None, _) => along,
                _ => across,
            };
            for [foot, beam] in [narrow, AS_THE_BEAM[2], AS_THE_BEAM[3]] {
                match at(&values, foot) {
                    Some(_) => tree::copy(d, foot, beam)?,
                    None => tree::remove(d, beam),
                }
            }
            tree::set(d, "frame.on_ground", true.into())?;
        }
        match self {
            Self::Along => tree::set(d, "frame.ties", "along".into()),
            Self::Across => tree::set(d, "frame.ties", "across".into()),
            _ => {
                tree::remove(d, "frame.ties");
                Ok(())
            }
        }
    }
}

/// A type to choose.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeEntry {
    /// Its name.
    pub name: &'static str,
    /// The foundation picked is of it.
    pub now: bool,
    /// Why it cannot stand under these feet.
    pub why_not: Option<String>,
}

/// The entries of `types` in a menu: the one clicked.
pub fn types_menu(ui: &mut egui::Ui, types: &[TypeEntry]) -> Option<usize> {
    let mut to = None;
    for (k, t) in types.iter().enumerate() {
        let entry = egui::Button::selectable(t.now, t.name);
        let r = ui.add_enabled(t.why_not.is_none(), entry);
        let why = t.why_not.as_deref().unwrap_or_default();
        if r.on_disabled_hover_text(why).clicked() {
            to = Some(k);
            ui.close();
        }
    }
    to
}

impl FoundationPanel {
    /// The types the foundation picked can be made; none: it has no footings,
    /// or stands under one foot.
    pub fn types(&self, host: &Host) -> Vec<TypeEntry> {
        let Some(values) = (self.foundation.as_ref()).and_then(|p| p.values.as_ref()) else {
            return Vec::new();
        };
        if host.feet.len() < 2 || !values.contains_key("footing") {
            return Vec::new();
        }
        let now = Tied::of(values);
        let entry = |t: &Tied| TypeEntry {
            name: t.name(),
            now: now == Some(*t),
            why_not: unfit_table("footing", *t != Tied::Each, &host.feet),
        };
        Tied::EVERY.iter().map(entry).collect()
    }

    /// Makes the foundation picked the `k`-th of [`FoundationPanel::types`], in
    /// one step of Undo, and shows its measures.
    pub fn make_type(&mut self, k: usize) {
        let Some(t) = Tied::EVERY.get(k) else { return };
        self.close_tools();
        let Some(p) = &mut self.foundation else {
            return;
        };
        let done = (p.doc).edit(TYPE, None, |d| FoundationType::change(d, |d| t.make(d)));
        p.editing.forget();
        p.follow();
        self.said = done.err().map(|why| (format!("Not changed: {why}"), true));
        self.page = Page::Foundation;
    }

    /// The type, over the measures.
    pub(crate) fn type_row(&mut self, ui: &mut egui::Ui, host: &Host) {
        let types = self.types(host);
        if types.is_empty() {
            return;
        }
        let shown = (types.iter().find(|t| t.now)).map_or("Pads tied by beams", |t| t.name);
        let to = ui.horizontal(|ui| {
            tool_window::label(ui, TYPE, HELP);
            let r = egui::ComboBox::from_id_salt("foundation-type")
                .selected_text(shown)
                .width(260.0)
                .show_ui(ui, |ui| types_menu(ui, &types));
            (r.response)
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, TYPE));
            r.inner.flatten()
        });
        if let Some(k) = to.inner {
            self.make_type(k);
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picked::Picked;

    fn read(name: &str) -> String {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(dir.join("../../../examples/foundations").join(name)).unwrap()
    }

    fn turned(text: &str, to: Tied) -> String {
        let mut d: DocumentMut = text.parse().unwrap();
        FoundationType::change(&mut d, |d| to.make(d)).unwrap();
        d.to_string()
    }

    fn of(text: &str, way: &str) -> Option<f64> {
        metres(&text.parse().unwrap(), way)
    }

    /// From each type to each other: its type is the one asked for, and the
    /// sizes that still apply are as they were.
    #[test]
    fn a_type_becomes_another_with_its_sizes() {
        const SIZES: [&str; 7] = [
            "footing.width",
            "footing.length",
            "footing.pad_height",
            "footing.depth",
            "footing.chimney_width",
            "footing.above_ground",
            "concrete.density",
        ];
        for name in [
            "pad-footing",
            "paired-feet",
            "closed-frame",
            "pad-with-tie-beams",
        ] {
            let before = read(&format!("{name}.ohlfo"));
            for to in Tied::EVERY {
                let now = turned(&before, to);
                let values: toml::Table = now.parse().unwrap();
                assert_eq!(Tied::of(&values), Some(to), "{name}");
                let sizes = |t: &str| SIZES.map(|w| of(t, w));
                assert_eq!(sizes(&now), sizes(&before), "{name} to {to:?}");
                if to != Tied::Each {
                    for [foot, beam] in AS_THE_BEAM {
                        assert_eq!(of(&now, foot), of(&now, beam), "{name} to {to:?}: {beam}");
                    }
                }
                // What it says cannot be is nothing of its sizes.
                let p = Picked::<FoundationType>::new(now);
                assert!(p.looked.problems.is_empty(), "{:?}", p.looked.problems);
            }
        }
    }

    #[test]
    fn a_pad_longer_than_wide_becomes_a_wider_corner() {
        let pad = read("pad-footing.ohlfo").replacen("length = \"2.8 m\"", "length = \"3.4 m\"", 1);
        let tied = turned(&pad, Tied::All);
        assert_eq!(of(&tied, "frame.width"), Some(2.8));
        assert_eq!(of(&tied, "footing.length"), Some(3.4));
        assert!(crate::corner::is_wider(&tied.parse().unwrap()));
        // And back it is the pad of before.
        assert_eq!(turned(&tied, Tied::Each).trim(), pad.trim());
    }

    /// Between two types of beams the beams stay as they are, bars and all.
    #[test]
    fn beams_stay_between_the_types_that_have_them() {
        let before = read("closed-frame-with-bars.ohlfo");
        let pairs = turned(&before, Tied::Across);
        assert!(pairs.contains("ties = \"across\"") && pairs.contains("version = 5"));
        let there = |t: &str| t.parse::<toml::Table>().unwrap()["frame"].clone();
        let mut frame = there(&pairs);
        frame.as_table_mut().unwrap().remove("ties");
        assert_eq!(frame, there(&before));
        assert_eq!(there(&turned(&pairs, Tied::All)), there(&before));
    }
}
