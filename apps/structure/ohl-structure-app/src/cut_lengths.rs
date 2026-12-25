// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Members cut at an attachment point by an earlier version (Design ›
//! Member cross-sections, 2026-12-25). That version wrote the whole member's
//! length on the pieces as their `lk`, which reads as one typed by hand and
//! wins over the bracing. Which it was cannot be known: the members that
//! look so are listed, and written as a cut now does only when asked.

use std::collections::BTreeSet;

use eframe::egui;
use ohl_structure_edit::links;
use ohl_structures::StructureType;

/// The button that opens the list.
pub(crate) const OPEN: &str = "Lengths kept from a cut…";
/// The button that writes it.
pub(crate) const TAKE: &str = "Take them from the bracing";

/// The row of the sheet, shown only while there is such a member, and the
/// question once opened. `left`: the members not ticked, by their first
/// piece (none: not open).
pub(crate) fn row(
    ui: &mut egui::Ui,
    f: &mut ohl_structure_edit::StructureFile,
    t: &StructureType,
    left: &mut Option<BTreeSet<String>>,
    message: &mut Option<(String, bool)>,
) {
    let found = ohl_structure_link::members_cut_earlier(t);
    if found.is_empty() {
        *left = None;
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(format!(
            "{} member(s) cut at an attachment point by an earlier version keep one length on \
             every axis",
            found.len()
        ));
        if ui
            .button(OPEN)
            .on_hover_text(
                "Lists them and asks; nothing changes before. NOT ON THE SAFE SIDE while kept, \
                 where a joint at the member's end is not held in every direction: the longer \
                 length its bracing gives does not count",
            )
            .clicked()
        {
            *left = match left {
                None => Some(BTreeSet::new()),
                Some(_) => None,
            };
        }
    });
    let Some(kept) = left else { return };
    let mut close = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.label(
            "These pieces lie in line and share one lk, together that long: most likely written \
             by the cut. Leave out those whose lk somebody typed. For the ticked ones the lk goes \
             and the file says what they were cut from: a design code that takes lengths from \
             the bracing then takes each axis between the points that hold it (usage can rise or \
             fall); the simple check keeps the whole length. One undo step; the file is raised to \
             version 42.",
        );
        egui::ScrollArea::vertical()
            .id_salt("cut-lengths")
            .max_height(160.0)
            .show(ui, |ui| {
                for pieces in &found {
                    let mut on = !kept.contains(&pieces[0]);
                    let lk = t
                        .members
                        .iter()
                        .find(|m| m.id == pieces[0])
                        .map(|m| crate::tables::field_text(m.lk.as_deref()))
                        .unwrap_or_default();
                    let label = format!("{} (lk {lk})", pieces.join(" + "));
                    if ui.checkbox(&mut on, label).changed() {
                        if on {
                            kept.remove(&pieces[0]);
                        } else {
                            kept.insert(pieces[0].clone());
                        }
                    }
                }
            });
        ui.horizontal(|ui| {
            let take: Vec<&Vec<String>> = found.iter().filter(|p| !kept.contains(&p[0])).collect();
            if ui
                .add_enabled(!take.is_empty(), egui::Button::new(TAKE))
                .clicked()
            {
                let n = f.edit("lengths of cut members from the bracing", |doc, _| {
                    let changed = take.iter().filter(|p| links::lengths_from_cut(doc, p) > 0);
                    changed.count()
                });
                *message = Some((
                    format!("{n} member(s): their lengths follow the bracing from now on"),
                    false,
                ));
                close = true;
            }
            close |= ui.button("Cancel").clicked();
        });
    });
    if close {
        *left = None;
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;

    use super::*;
    use crate::layout::Panel;
    use crate::tests::{copy_of, harness};

    fn text(h: &egui_kittest::Harness<'_, crate::app::StructureApp>) -> String {
        h.state().file.as_ref().unwrap().text()
    }

    /// A member cut as an earlier version did: listed, asked, nothing
    /// changed until said yes; then in one undo step.
    #[test]
    fn a_member_cut_earlier_is_offered_and_asked() {
        let path = copy_of("type-02.ohls", "cut-lengths");
        let mut h = harness(&path);
        // Cut now, then written as an earlier version left it.
        let f = h.state_mut().file.as_mut().unwrap();
        let (id, l) = {
            let t = f.structure();
            let at = |id: &str| {
                let n = t.nodes.iter().find(|n| n.id == id).unwrap();
                n.point.map(|v| v.si())
            };
            let m = t.members.iter().find(|m| m.lk.is_none()).unwrap();
            let (a, b) = (at(&m.nodes[0]), at(&m.nodes[1]));
            let l = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
            (m.id.clone(), l)
        };
        f.edit("cut", |doc, t| links::insert_joint(doc, t, &id, 0.5))
            .unwrap();
        crate::layout::open_panel(&mut h.state_mut().dock, Panel::MemberSections);
        h.run();
        assert!(h.query_by_label(OPEN).is_none());
        let pieces = [id.clone(), format!("{id}-2")];
        let f = h.state_mut().file.as_mut().unwrap();
        f.edit("as before", |doc, _| {
            for p in &pieces {
                let m = ohl_structure_edit::edits::entry(doc, "member", "id", p).unwrap();
                m.remove("cut_from");
                m.insert("lk", toml_edit::value(format!("{l:?} m")));
            }
        });
        h.run();
        let old = text(&h);
        h.get_by_label(OPEN).click();
        h.run();
        assert_eq!(text(&h), old);
        h.get_by_label("Cancel").click();
        h.run();
        assert_eq!(text(&h), old);
        h.get_by_label(OPEN).click();
        h.run();
        h.get_by_label(TAKE).click();
        h.run();
        let now = text(&h);
        assert_eq!(now.matches(&format!("cut_from = \"{id}\"")).count(), 2);
        assert!(now.contains("version = 42") && !now.contains(&format!("{l:?} m")));
        assert!(h.query_by_label(OPEN).is_none());
        h.state_mut().undo();
        h.run();
        assert_eq!(text(&h), old);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
