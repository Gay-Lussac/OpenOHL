// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The pole's edits (outline rows, shape, design fields, a `.ohlp`
//! brought in) and the extensions' (joints, members, the piece, legs):
//! each one undo step, comments kept, and what each level lacks.

use std::path::Path;

use ohl_structures::{Detail, PoleRef, PoleShape};

use super::*;
use crate::extension_edits::{self as ext, PieceBracing};
use crate::pole::{self as pole_edit};

const POLE: &str = "# A pole carrying one wire (comment kept).\n\
     format = \"ohl-structure\"\nversion = 2\nid = \"P\"\nname = \"p\"\nkind = \"pole\"\n\
     height = \"27 m\"\n\
     [[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"26 m\"]\n";

fn rings(f: &StructureFile) -> Vec<(f64, f64)> {
    f.structure()
        .pole
        .as_ref()
        .and_then(PoleRef::inline)
        .map(|p| p.rings())
        .unwrap_or_default()
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

/// Level 3 is reached: all that is said of the pole is that it has no
/// density (its own weight left out of its check, 2026-12-21).
fn only_the_density(f: &StructureFile) -> bool {
    let said = missing(f.structure(), 3);
    said.len() == 1
        && said[0].need == Need::Advice
        && said[0].place == Place::Pole
        && said[0].reason.contains("no density — NOT ON THE SAFE SIDE")
}

/// Level 1 → 2 by an outline, 2 → 3 by the design fields; each edit one
/// undo step; a bad row refused.
#[test]
fn a_pole_is_outlined_and_designed() {
    let mut f = StructureFile::parse(POLE, None).unwrap();
    assert_eq!(f.structure().detail(), Detail::Stick);
    let lacks = missing(f.structure(), 2);
    assert!(
        lacks[0].reason.starts_with("no pole outline"),
        "{lacks:?} (no pole yet)"
    );
    f.edit("pole outline", pole_edit::add_outline_row).unwrap();
    assert!(near(rings(&f)[0], (0.0, 0.4)) && near(rings(&f)[1], (27.0, 0.2)));
    assert_eq!(f.structure().detail(), Detail::Outline);
    let text = f.text();
    assert!(text.starts_with("# A pole carrying one wire"), "{text}");
    assert!(text.contains("version = 3"), "{text}");
    // Level 3 lacks the material, the strength and the wall.
    let lacks = missing(f.structure(), 3);
    let pole_items: Vec<&str> = lacks
        .iter()
        .filter(|m| m.place == Place::Pole && m.need == Need::Level)
        .map(|m| m.reason.as_str())
        .collect();
    assert_eq!(pole_items.len(), 3, "{lacks:?}");
    // A row in the middle, then its diameter.
    let row = f.edit("pole row", pole_edit::add_outline_row).unwrap();
    assert_eq!(row, 1);
    assert!(near(rings(&f)[1], (13.5, 0.3)));
    f.edit("pole row", |doc, t| {
        pole_edit::set_outline_row(doc, t, 1, 12.0, 0.32)
    })
    .unwrap();
    assert!(near(rings(&f)[1], (12.0, 0.32)));
    let before = f.text();
    let e = f
        .edit("pole row", |doc, t| {
            pole_edit::set_outline_row(doc, t, 1, 30.0, 0.32)
        })
        .unwrap_err();
    assert!(e.contains("rise"), "{e}");
    assert_eq!(f.text(), before);
    // The design: steel, its wall, its capacity.
    for (k, v) in [
        ("material", "steel"),
        ("moment_capacity", "900 kN m"),
        ("wall", "8 mm"),
    ] {
        f.edit(&format!("pole {k}"), |doc, _| {
            pole_edit::set_field(doc, k, v)
        })
        .unwrap();
    }
    assert_eq!(f.structure().detail(), Detail::Design);
    // Level 3, but its lean left out: said, needed.
    let lacks = missing(f.structure(), 3);
    let level: Vec<_> = lacks.iter().filter(|m| m.need == Need::Level).collect();
    assert_eq!(level.len(), 1, "{lacks:?}");
    assert_eq!(level[0].place, Place::Pole);
    assert!(
        level[0]
            .reason
            .starts_with("pole: no elasticity — NOT ON THE SAFE SIDE")
    );
    f.edit("pole elasticity", |doc, _| {
        pole_edit::set_field(doc, "elasticity", "210")
    })
    .unwrap();
    assert!(f.text().contains("elasticity = \"210 GPa\""));
    assert!(only_the_density(&f));
    f.undo();
    // One undo: the wall goes, level 2 again.
    assert_eq!(f.undo().as_deref(), Some("pole wall"));
    assert_eq!(f.structure().detail(), Detail::Outline);
    // Solid instead of the wall: one undoable edit, written back as
    // `wall = "solid"`, level 3 still.
    f.edit("pole solid", |doc, _| pole_edit::set_solid(doc, true))
        .unwrap();
    assert!(f.text().contains("wall = \"solid\""), "{}", f.text());
    assert!(pole_edit::is_solid(f.doc()));
    assert_eq!(f.structure().detail(), Detail::Design);
    assert_eq!(
        missing(f.structure(), 3)
            .iter()
            .filter(|m| m.need == Need::Level)
            .count(),
        1
    );
    // Not solid: the wall is not given again (level 2).
    f.edit("pole not solid", |doc, _| pole_edit::set_solid(doc, false))
        .unwrap();
    assert!(!f.text().contains("wall"), "{}", f.text());
    assert_eq!(f.structure().detail(), Detail::Outline);
    assert_eq!(f.undo().as_deref(), Some("pole not solid"));
    assert_eq!(f.structure().detail(), Detail::Design);
    assert_eq!(f.undo().as_deref(), Some("pole solid"));
    assert!(!pole_edit::is_solid(f.doc()));
    // Unticking solid leaves a typed thickness alone.
    let before = f.text();
    f.edit("pole not solid", |doc, _| pole_edit::set_solid(doc, false))
        .unwrap();
    assert_eq!(f.text(), before);
    // A typo'd word is refused, naming the key; the text stays.
    let e = f
        .edit("pole wall", |doc, _| {
            pole_edit::set_field(doc, "wall", "sold")
        })
        .unwrap_err();
    assert!(e.contains("wall: \"sold\""), "{e}");
    assert_eq!(f.text(), before);
    assert!(pole_edit::set_field(&mut f.doc().clone(), "colour", "red").is_err());
    // Polygonal: 12 sides; the wireframe has a ring per height and a
    // line per corner.
    f.edit("pole shape", |doc, _| {
        pole_edit::set_shape(doc, PoleShape::Polygon, 12)
    });
    let p = f
        .structure()
        .pole
        .as_ref()
        .and_then(PoleRef::inline)
        .unwrap();
    assert_eq!(p.polygon_sides(), Some(12));
    assert_eq!(geometry::pole_wireframe(f.structure()).len(), 3 + 12);
    f.edit("pole row", |doc, _| pole_edit::remove_outline_row(doc, 1));
    assert_eq!(rings(&f).len(), 2);
    f.edit("no pole", |doc, _| pole_edit::remove_pole(doc));
    assert!(f.structure().pole.is_none());
}

/// The code checks' fields: the steel's yield stress, the wood's class,
/// their units added to a bare number; what a general check leaves out is
/// said; a library shaft of another shape gives the pole its shape.
#[test]
fn the_code_checks_of_a_pole_are_given_in_the_window() {
    let mut f = StructureFile::parse(POLE, None).unwrap();
    f.edit("pole outline", pole_edit::add_outline_row).unwrap();
    let set = |f: &mut StructureFile, k: &str, v: &str| {
        f.edit(k, |doc, _| pole_edit::set_field(doc, k, v))
    };
    let pole = |f: &StructureFile| {
        f.structure()
            .pole
            .as_ref()
            .and_then(PoleRef::inline)
            .unwrap()
            .clone()
    };
    for (k, v) in [
        ("material", "steel"),
        ("wall", "6"),
        ("yield", "240"),
        ("bend_radius", "20"),
        ("code", "sia263-2013"),
    ] {
        set(&mut f, k, v).unwrap();
    }
    let p = pole(&f);
    assert_eq!(p.yield_strength.map(|y| y.si()), Some(240e6));
    assert!(f.text().contains("wall = \"6 mm\""), "{}", f.text());
    assert_eq!(p.code.as_deref(), Some("sia263-2013"));
    assert_eq!(f.structure().detail(), Detail::Design);
    assert_eq!(pole_edit::strength_note(&p), None);
    // A fibre stress on a steel shaft: the general check, said.
    set(&mut f, "fibre_stress", "240").unwrap();
    let note = pole_edit::strength_note(&pole(&f)).unwrap();
    assert!(note.contains("no local buckling"), "{note}");
    assert!(note.contains("To make it safe"), "{note}");
    set(&mut f, "fibre_stress", "").unwrap();
    // Wood by its class.
    for k in ["yield", "bend_radius", "code"] {
        set(&mut f, k, "").unwrap();
    }
    for (k, v) in [
        ("material", "wood"),
        ("wall", "solid"),
        ("strength_class", "C24"),
        ("moisture_class", "2"),
    ] {
        set(&mut f, k, v).unwrap();
    }
    let p = pole(&f);
    assert_eq!(
        (p.strength_class.as_deref(), p.moisture_class),
        (Some("C24"), Some(2))
    );
    assert_eq!(f.structure().detail(), Detail::Design);
    assert!(set(&mut f, "moisture_class", "dry").is_err());
    assert!(pole_edit::field_for("yield", Some("steel"), false));
    assert!(!pole_edit::field_for("yield", Some("wood"), false));
    assert!(!pole_edit::field_for("fibre_stress", Some("steel"), false));
    // A 12-sided shaft for the round pole: its shape and ground width.
    f.edit("pole section", |doc, t| {
        pole_edit::set_section(doc, t, "POLE-12-430", Some(12), 0.43)
    })
    .unwrap();
    let p = pole(&f);
    assert_eq!(p.polygon_sides(), Some(12));
    assert!((p.rings()[0].1 - 0.43).abs() < 1e-9);
    assert!(pole_edit::has_stiffness(&p));
    // One of the same shape leaves the outline.
    f.edit("pole section", |doc, t| {
        pole_edit::set_section(doc, t, "OTHER-12", Some(12), 0.5)
    })
    .unwrap();
    assert!((pole(&f).rings()[0].1 - 0.43).abs() < 1e-9);
}

/// A named `.ohlp` brought into the file: two heights from the feet, the
/// same fields; level 3 before and after.
#[test]
fn a_pole_file_is_brought_in() {
    let text = POLE.replace("height", "pole = \"steel-pole-30m\"\nheight");
    let mut f = StructureFile::parse(&text, None).unwrap();
    assert_eq!(f.structure().detail(), Detail::Design);
    let e = f.edit("pole row", pole_edit::add_outline_row).unwrap_err();
    assert!(e.contains("bring it into this file"), "{e}");
    let ohlp = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../examples/synthetic-line/Structures/steel-pole-30m.ohlp"),
    )
    .unwrap();
    f.edit("bring the pole in", |doc, t| {
        pole_edit::bring_in(doc, t, &ohlp)
    })
    .unwrap();
    assert!(near(rings(&f)[0], (0.0, 0.7)) && near(rings(&f)[1], (27.0, 0.3)));
    let p = f
        .structure()
        .pole
        .as_ref()
        .and_then(PoleRef::inline)
        .unwrap();
    assert_eq!(p.embedment.map(|e| e.si()), Some(3.0));
    assert_eq!(p.capacity.len(), 3);
    assert_eq!(p.drag, Some(0.8));
    assert_eq!(f.structure().detail(), Detail::Design);
    assert_eq!(f.undo().as_deref(), Some("bring the pole in"));
    assert!(matches!(f.structure().pole, Some(PoleRef::File(_))));
    // A .ohlp without a wall brings none: level 3 lacks it (the user
    // decides: a thickness, solid or a section).
    let no_wall = ohlp.replace("wall = \"8 mm\"\n", "");
    assert_ne!(no_wall, ohlp);
    f.edit("bring the pole in", |doc, t| {
        pole_edit::bring_in(doc, t, &no_wall)
    })
    .unwrap();
    let p = f
        .structure()
        .pole
        .as_ref()
        .and_then(PoleRef::inline)
        .unwrap();
    assert_eq!(p.wall, None);
    assert_eq!(f.structure().detail(), Detail::Outline);
    // A solid .ohlp comes in solid.
    f.undo();
    let solid = ohlp.replace("wall = \"8 mm\"", "wall = \"solid\"");
    f.edit("bring the pole in", |doc, t| {
        pole_edit::bring_in(doc, t, &solid)
    })
    .unwrap();
    assert!(pole_edit::is_solid(f.doc()));
    assert_eq!(f.structure().detail(), Detail::Design);
    // What it is checked with by a code comes too (2026-12-21).
    f.undo();
    let coded = ohlp.replace(
        "wall = \"8 mm\"",
        "wall = \"8 mm\"\nyield = \"355 MPa\"\nbend_radius = \"30 mm\"\n\
         code = \"sia263-2013\"\nstrength_class = \"C24\"\nmoisture_class = 2",
    );
    f.edit("bring the pole in", |doc, t| {
        pole_edit::bring_in(doc, t, &coded)
    })
    .unwrap();
    let p = f
        .structure()
        .pole
        .as_ref()
        .and_then(PoleRef::inline)
        .unwrap();
    assert_eq!(p.yield_strength.map(|y| y.si()), Some(355e6));
    assert_eq!(p.bend_radius.map(|r| r.si()), Some(0.03));
    assert_eq!(p.code.as_deref(), Some("sia263-2013"));
    assert_eq!(p.strength_class.as_deref(), Some("C24"));
    assert_eq!(p.moisture_class, Some(2));
}

/// A four-legged body on supported feet (z = 0).
const TOWER: &str = "format = \"ohl-structure\"\nversion = 3\nid = \"T\"\nname = \"t\"\n\
     kind = \"lattice\"\n\
     [[node]]\nid = \"F1\"\npoint = [\"2 m\", \"2 m\", \"0 m\"]\nsupport = \"pinned\"\n\
     [[node]]\nid = \"F2\"\npoint = [\"-2 m\", \"2 m\", \"0 m\"]\nsupport = \"pinned\"\n\
     [[node]]\nid = \"F3\"\npoint = [\"-2 m\", \"-2 m\", \"0 m\"]\nsupport = \"pinned\"\n\
     [[node]]\nid = \"F4\"\npoint = [\"2 m\", \"-2 m\", \"0 m\"]\nsupport = \"pinned\"\n\
     [[node]]\nid = \"T1\"\npoint = [\"1 m\", \"1 m\", \"10 m\"]\n\
     [[node]]\nid = \"T2\"\npoint = [\"-1 m\", \"1 m\", \"10 m\"]\n\
     [[node]]\nid = \"T3\"\npoint = [\"-1 m\", \"-1 m\", \"10 m\"]\n\
     [[node]]\nid = \"T4\"\npoint = [\"1 m\", \"-1 m\", \"10 m\"]\n\
     [[member]]\nid = \"L1\"\nnodes = [\"F1\", \"T1\"]\nsection = \"S\"\n\
     [[member]]\nid = \"L2\"\nnodes = [\"F2\", \"T2\"]\nsection = \"S\"\n\
     [[member]]\nid = \"L3\"\nnodes = [\"F3\", \"T3\"]\nsection = \"S\"\n\
     [[member]]\nid = \"L4\"\nnodes = [\"F4\", \"T4\"]\nsection = \"S\"\n\
     [[extension]]\nname = \"+0\"\ndz = \"0 m\"\n";

/// The piece built in one go under the feet, by hand, legs; each one
/// undo step; what level 3 lists.
#[test]
fn an_extension_gets_a_body_and_legs() {
    let mut f = StructureFile::parse(TOWER, None).unwrap();
    assert_eq!(f.structure().detail(), Detail::Design);
    // An extension without members: advice at level 3.
    let advice: Vec<String> = missing(f.structure(), 3)
        .into_iter()
        .filter(|m| m.place == Place::Extensions)
        .map(|m| m.reason)
        .collect();
    assert_eq!(
        advice,
        ["extension +0 has no members: the FE model leaves it out"]
    );
    f.edit("add extension", |doc, _| {
        edits::set_extension(doc, "+2", 2.0)
    });
    let e = f
        .edit("piece", |doc, t| {
            ext::build_piece(doc, t, "+0", PieceBracing::X, false)
        })
        .unwrap_err();
    assert!(e.contains("dz above 0"), "{e}");
    let piece = f
        .edit("piece", |doc, t| {
            ext::build_piece(doc, t, "+2", PieceBracing::X, true)
        })
        .unwrap();
    assert_eq!((piece.joints, piece.members), (4, 4 + 8 + 4));
    let t = f.structure().clone();
    let e2 = t.extension("+2").unwrap();
    assert_eq!(e2.nodes.len(), 4);
    // Under F1, along its leg (to T1: 1 m out per 10 m down), 2 m lower.
    let j = e2
        .nodes
        .iter()
        .find(|n| {
            let p = n.point.map(|v| v.si());
            (p[0] - 2.2).abs() < 1e-9 && (p[1] - 2.2).abs() < 1e-9 && (p[2] + 2.0).abs() < 1e-9
        })
        .expect("a joint under F1");
    assert_eq!(j.support.as_ref().and_then(|v| v.as_str()), Some("pinned"));
    assert!(e2.members.iter().all(|m| m.section.as_deref() == Some("S")));
    assert_eq!(t.detail(), Detail::Design);
    let x = t.extended(Some("+2")).unwrap();
    assert_eq!(x.unsupported.len(), 4);
    // By hand: a joint (refused above the feet), a member, removed again.
    let e = f
        .edit("joint", |doc, t| {
            ext::add_joint(doc, t, "+2", [0.0, 0.0, 1.0])
        })
        .unwrap_err();
    assert!(e.contains("below the feet"), "{e}");
    let id = f
        .edit("joint", |doc, t| {
            ext::add_joint(doc, t, "+2", [0.0, 3.0, -1.0])
        })
        .unwrap();
    assert_eq!(id, "X2-J5");
    let m = f
        .edit("member", |doc, t| ext::add_member(doc, t, "+2", &id, "F1"))
        .unwrap();
    assert_eq!(m, "X2-M17");
    assert!(
        f.edit("member", |doc, t| ext::add_member(doc, t, "+2", "F1", "F2"))
            .is_err()
    );
    // No support on the new joint: it is not a support, still level 3.
    assert_eq!(f.structure().detail(), Detail::Design);
    let gone = f.edit("delete joint", |doc, t| {
        ext::remove_joint(doc, t, "+2", &id)
    });
    assert_eq!(gone, ["X2-M17"]);
    // A member without a section: level 3 lacks it.
    f.edit("section", |doc, _| {
        ext::set_field(doc, "+2", "member", "X2-M1", "section", None)
    })
    .unwrap();
    assert_eq!(f.structure().detail(), Detail::Outline);
    assert!(
        missing(f.structure(), 3)
            .iter()
            .any(|m| m.reason == "extension +2: member X2-M1 has no cross-section")
    );
    f.undo();
    // Leg A one metre longer, then no longer.
    f.edit("leg", |doc, _| ext::set_leg(doc, "+2", "A", Some(1.0)))
        .unwrap();
    let t = f.structure().clone();
    assert_eq!(t.extension("+2").unwrap().legs.len(), 1);
    let x = t.extended(Some("+2")).unwrap();
    assert_eq!(x.lowered.len(), 1);
    let g = geometry_with(&t, &Default::default(), Some("+2"));
    assert_eq!(g.joints.len(), 12);
    assert_eq!(g.extension.len(), 4 + 16);
    f.edit("leg", |doc, _| ext::set_leg(doc, "+2", "A", None))
        .unwrap();
    assert!(!f.text().contains("[[extension.leg]]"));
    assert_eq!(f.undo().as_deref(), Some("leg"));
    assert!(f.text().contains("[[extension.leg]]"));
}
