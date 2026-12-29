// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Pole and Extensions panels driven as a user would (egui_kittest):
//! a named pole brought into the file and its outline edited; an
//! extension added, its piece built, a leg made longer — each one undo
//! step.

use egui_kittest::kittest::Queryable;
use ohl_structures::{Detail, PoleRef};

use crate::layout::Panel;
use crate::tests::{copy_of, harness, menu};

fn near(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| (x.0 - y.0).abs() < 1e-9 && (x.1 - y.1).abs() < 1e-9)
}

fn rings(h: &egui_kittest::Harness<'static, crate::app::StructureApp>) -> Vec<(f64, f64)> {
    h.state()
        .file
        .as_ref()
        .unwrap()
        .structure()
        .pole
        .as_ref()
        .and_then(PoleRef::inline)
        .map(|p| p.rings())
        .unwrap_or_default()
}

/// Clicks the line that has `words`.
fn click_containing(h: &egui_kittest::Harness<'static, crate::app::StructureApp>, words: &str) {
    h.get_by_label_contains(words).click();
}

#[test]
fn a_pole_outline_is_edited() {
    let path = copy_of("type-05.ohls", "pole-ui");
    copy_of("steel-pole-30m.ohlp", "pole-ui");
    let mut h = harness(&path);
    // The named .ohlp: level 3.
    h.get_by_label("Level 3 — full design");
    menu(&mut h, "Body", "Pole");
    assert_eq!(h.state_mut().focused(), Some(Panel::Pole));
    h.get_by_label("Bring it into this file").click();
    h.run();
    assert!(near(&rings(&h), &[(0.0, 0.7), (27.0, 0.3)]));
    h.get_by_label("Level 3 — full design");
    // A height half-way up: one undo step.
    h.get_by_label("+ Height").click();
    h.run();
    assert_eq!(rings(&h).len(), 3);
    assert!((rings(&h)[1].1 - 0.5).abs() < 1e-9);
    h.get_by_label("Undo").click();
    h.run();
    assert_eq!(rings(&h).len(), 2);
    h.get_by_label("Redo").click();
    h.run();
    // The middle height deleted again.
    h.get_all_by_label("🗑").nth(1).unwrap().click();
    h.run();
    assert!(near(&rings(&h), &[(0.0, 0.7), (27.0, 0.3)]));
    // Drawn as a wireframe: a ring at each height, lines along it.
    assert_eq!(
        ohl_structure_edit::geometry::pole_wireframe(h.state().file.as_ref().unwrap().structure())
            .len(),
        2 + 8
    );
    // Design › Pole design: read, with what its capacities leave out.
    menu(&mut h, "Design", "Pole design");
    assert_eq!(h.state_mut().focused(), Some(Panel::PoleDesign));
    click_containing(
        &h,
        "⏵ Not on the safe side: moment capacities given check bending only",
    );
    h.run();
    h.get_by_label_contains("moment capacities given (a maker's table) check bending only");
    let t = h.state().file.as_ref().unwrap().structure().clone();
    assert_eq!(t.detail(), Detail::Design);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// A pole without its elasticity is never "full design, ready to
/// calculate": the head line and the To do list say what lacks, the
/// result's colour in the list of cases is not a pass; with the value the
/// strength class offers the usage is larger. A steel pole takes a shaft
/// of the library whatever its shape.
#[test]
fn a_pole_without_its_elasticity_is_not_ready() {
    let path = copy_of("type-05.ohls", "pole-elasticity");
    let dir = path.parent().unwrap().to_path_buf();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("pole = "), "{text}");
    let pole = "\n[pole]\nmaterial = \"wood\"\nwall = \"solid\"\nfibre_stress = \"40 MPa\"\n\n\
                [[pole.outline]]\nz = \"0 m\"\ndiameter = \"400 mm\"\n\n[[pole.outline]]\n\
                z = \"27 m\"\ndiameter = \"220 mm\"\n";
    let kept: Vec<&str> = text.lines().filter(|l| !l.starts_with("pole = ")).collect();
    std::fs::write(&path, format!("{}\n{pole}", kept.join("\n"))).unwrap();
    let mut h = harness(&path);
    h.get_by_label("Level 3 — full design, without the pole's elasticity");
    assert!(h.query_by_label_contains("ready").is_none());
    assert!(h.query_by_label_contains("passes").is_none());
    // The Design steps name it, and their next step leads to it.
    h.state_mut().focus(Panel::Level);
    h.run();
    h.get_by_label_contains("no elasticity");
    h.get_by_label("Next: Pole design").click();
    h.run();
    assert_eq!(h.state_mut().focused(), Some(Panel::PoleDesign));
    // Said in Pole design too, with the wood's bending-only check.
    h.get_by_label("⏵ Not on the safe side (2)").click();
    h.run();
    click_containing(
        &h,
        "⏵ A fibre stress or a moment capacity checks bending only",
    );
    h.run();
    h.get_by_label_contains(": a fibre stress or a moment capacity checks bending only");
    h.get_by_label_contains("The arms are drawn only");
    // The class offers its modulus.
    let set = |h: &mut egui_kittest::Harness<'static, crate::app::StructureApp>,
               k: &'static str,
               v: &'static str| {
        let f = h.state_mut().file.as_mut().unwrap();
        f.edit(k, |doc, _| ohl_structure_edit::pole::set_field(doc, k, v))
            .unwrap();
        h.run();
    };
    set(&mut h, "strength_class", "C24");
    h.get_by_label("take…").click();
    h.run();
    h.get_by_label_contains("7.3 GPa — C24").click();
    h.run();
    let f = h.state().file.as_ref().unwrap();
    assert!(
        f.text().contains("elasticity = \"7.3 GPa\""),
        "{}",
        f.text()
    );
    h.get_by_label("Level 3 — full design");
    assert!(
        h.query_by_label("Level 3 — full design, without the pole's elasticity")
            .is_none()
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn an_extension_gets_its_piece_and_a_leg() {
    let path = copy_of("type-02.ohls", "ext-ui");
    let mut h = harness(&path);
    menu(&mut h, "Body", "Extensions");
    assert_eq!(h.state_mut().focused(), Some(Panel::Extensions));
    h.get_by_label("+ Extension").click();
    h.run();
    assert_eq!(h.state().ext.picked.as_deref(), Some("+3"));
    // A plain extension at level 3: advice, the model leaves it out.
    h.state_mut().focus(Panel::Level);
    h.run();
    h.get_by_label("Worth a look (41)");
    h.state_mut().focus(Panel::Extensions);
    h.run();
    h.get_by_label("Build the piece").click();
    h.run();
    let t = h.state().file.as_ref().unwrap().structure().clone();
    let e = t.extension("+3").unwrap();
    assert_eq!(e.nodes.len(), 4);
    assert_eq!(e.members.len(), 4 + 8);
    assert_eq!(t.detail(), Detail::Design);
    // Shown in 3D: the view stands on it.
    assert_eq!(h.state().ext.shown.as_deref(), Some("+3"));
    // One undo step.
    h.get_by_label("Undo").click();
    h.run();
    let t = h.state().file.as_ref().unwrap().structure().clone();
    assert!(t.extension("+3").unwrap().nodes.is_empty());
    h.get_by_label("Redo").click();
    h.run();
    // Leg A one metre longer.
    h.get_by_label("+ Leg").click();
    h.run();
    let t = h.state().file.as_ref().unwrap().structure().clone();
    let x = t.extended(Some("+3")).unwrap();
    assert_eq!(x.lowered.len(), 1);
    h.get_by_label("leg A");
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// A pole without a density (2026-12-21): Pole design says its own weight is
/// left out, NOT ON THE SAFE SIDE, until one is given.
#[test]
fn a_pole_without_a_density_says_so() {
    let path = copy_of("type-05.ohls", "pole-density");
    copy_of("steel-pole-30m.ohlp", "pole-density");
    let mut h = harness(&path);
    menu(&mut h, "Body", "Pole");
    h.get_by_label("Bring it into this file").click();
    h.run();
    menu(&mut h, "Design", "Pole design");
    let density = |h: &egui_kittest::Harness<'static, crate::app::StructureApp>| {
        let f = h.state().file.as_ref().unwrap();
        let p = f.structure().pole.as_ref().and_then(PoleRef::inline);
        p.and_then(|p| p.density).map(|d| d.si())
    };
    let said = crate::pole_panel::NO_DENSITY;
    if density(&h).is_some() {
        assert!(h.query_by_label(said).is_none(), "given: nothing said");
        let f = h.state_mut().file.as_mut().unwrap();
        f.edit("pole density", |doc, _| {
            ohl_structure_edit::pole::set_field(doc, "density", "")
        })
        .unwrap();
        h.run();
    }
    assert_eq!(density(&h), None);
    // (Its short line; a click opens the whole text.)
    assert!(h.query_by_label(said).is_none());
    click_containing(
        &h,
        "⏵ Not on the safe side: no density: the pole's own weight",
    );
    h.run();
    h.get_by_label(said);
    assert!(
        h.state_mut()
            .file
            .as_ref()
            .map(|f| ohl_structure_edit::missing(f.structure(), 3))
            .unwrap()
            .iter()
            .any(|m| m.reason.contains("no density"))
    );
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}
