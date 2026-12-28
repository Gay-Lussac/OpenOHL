// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! An insulator assembly deleted in the Insulator assemblies table: its
//! strings keep everything it gave them (2026-12-26). Every value INVENTED.

use super::*;

use crate::tables::{TableKind, TablePage};
use ohl_core::units::{Angle, Area, Force, Length};
use ohl_line::{InsulatorString, Structure, StructurePoint};
use ohl_structures::{
    Along, Arrangement, AssemblyKind, ElectricalState, Freedom, InsulatorAssembly, RatingKind,
    ShapeKind, StringShape, StringVolumes,
};
use std::collections::BTreeSet;

/// A horn off the axis on each string and a yoke for all of them.
pub(super) fn volumes(strings: u32, arrangement: Arrangement) -> StringVolumes {
    StringVolumes {
        shapes: vec![
            StringShape {
                offset: [0.1, 0.2],
                at: Along::Metres(0.3),
                ..StringShape::new("horn", ShapeKind::Sphere, ElectricalState::Grounded)
            },
            StringShape {
                shared: strings > 1,
                width: 0.6,
                depth: 0.15,
                at: Along::Fraction(0.9),
                ..StringShape::new("yoke", ShapeKind::Box, ElectricalState::Electrified)
            },
        ],
        swing_across: Freedom::Free,
        swing_along: Freedom::Free,
        twist: Freedom::Free,
        strings,
        arrangement,
        spacing: if strings > 1 { 0.45 } else { 0.0 },
    }
}

/// An assembly giving all its kind can give. Every field is written: a new
/// one does not build here before it has a value.
pub(super) fn assembly(id: &str, kind: AssemblyKind, volumes: StringVolumes) -> InsulatorAssembly {
    let post = kind == AssemblyKind::Post;
    let swing = |deg: f64| (!post).then(|| Angle::from_degrees(deg));
    let rating = |n: f64| post.then(|| Force::from_newtons(n));
    // Each its own: a string without a label is given an entry of the library
    // with the same length, weight, wind area and stiffness.
    let weight = match kind {
        AssemblyKind::VString => 1234.0,
        AssemblyKind::Post => 1235.0,
        AssemblyKind::Strain => 1236.0,
        _ => 1237.0,
    };
    let a = InsulatorAssembly {
        format: None,
        version: None,
        id: id.into(),
        name: format!("{id} (invented)"),
        kind,
        source: Some("INVENTED for a test".into()),
        length: Length::from_meters(3.5),
        weight: Force::from_newtons(weight),
        axial_stiffness: Force::from_newtons(3.0e7),
        wind_area: Area::from_square_meters(0.62),
        half_width: (kind == AssemblyKind::VString).then(|| Length::from_meters(1.5)),
        max_load: Some(Force::from_newtons(123_000.0)),
        max_swing: swing(61.0),
        max_swing_across: swing(52.0),
        max_swing_along: swing(43.0),
        cantilever_load: rating(9_100.0),
        compression_load: rating(41_000.0),
        ice_diameter: post.then(|| Length::from_meters(0.22)),
        deflection: post.then(|| {
            let (by, under) = (0.025, 5000.0);
            ohl_structures::insulators::PostDeflection { by, under }.into()
        }),
        ratings: Some(RatingKind::DesignValue),
        volumes,
    };
    a.validate().unwrap();
    a
}

pub(super) const POST: &str = "a-post";
pub(super) const TWIN: &str = "a-suspension";
pub(super) const DEAD_END: &str = "a-dead-end";
pub(super) const VEE: &str = "a-vee";

pub(super) fn assemblies() -> [InsulatorAssembly; 4] {
    [
        assembly(POST, AssemblyKind::Post, volumes(1, Arrangement::Across)),
        assembly(
            TWIN,
            AssemblyKind::Suspension,
            volumes(3, Arrangement::Triangle),
        ),
        assembly(
            DEAD_END,
            AssemblyKind::Strain,
            volumes(2, Arrangement::Along),
        ),
        assembly(VEE, AssemblyKind::VString, volumes(1, Arrangement::Across)),
    ]
}

/// The string `label` of `s`.
pub(super) fn string<'a>(s: &'a mut Structure, label: &str) -> &'a mut InsulatorString {
    s.strings.iter_mut().find(|x| x.label == label).unwrap()
}

/// The invented line's strings on [`assemblies`]: T2 a fixed post and one
/// with a horn and a compression of its own; T3 a suspension and a dead end;
/// T4 a V and a hinged post held by a brace.
pub(super) fn on_assemblies(line: &mut ohl_line::Line) {
    let of = |line: &mut ohl_line::Line, id: &str| -> usize {
        line.structures.iter().position(|s| s.id == id).unwrap()
    };
    let k = of(line, "T2");
    let s = &mut line.structures[k];
    for label in ["S1", "S11"] {
        let x = string(s, label);
        x.insulator = Some(POST.into());
        x.weight = 0.0;
    }
    // A post by itself too: an exit angle and a hinge are only a post's.
    let x = string(s, "S11");
    x.post = true;
    x.compression = Some(17_000.0);
    x.ratings = Some(RatingKind::FailingLoad);
    x.exit_angle_deg = Some(-12.0);
    x.shapes = vec![StringShape {
        diameter: 0.33,
        ..StringShape::new("horn", ShapeKind::Sphere, ElectricalState::Grounded)
    }];
    let k = of(line, "T3");
    let s = &mut line.structures[k];
    let x = string(s, "S1");
    x.insulator = Some(TWIN.into());
    x.weight = 0.0;
    let x = string(s, "S2");
    x.insulator = Some(DEAD_END.into());
    x.strain = true;
    let k = of(line, "T4");
    let s = &mut line.structures[k];
    // The V: its second leg from a point of its own, both legs' lengths
    // from where they stand.
    let w = s.wire("W1").unwrap().position;
    let points = [("V1", -1.5), ("V2", 1.5)];
    for (label, x) in points {
        s.points.push(StructurePoint {
            label: label.into(),
            position: [w[0], w[1] + x, w[2] + 3.0],
            ..Default::default()
        });
    }
    s.strings.retain(|x| x.label != "S1");
    for (label, _) in points {
        s.strings.push(InsulatorString {
            label: format!("S-{label}"),
            top: label.into(),
            wire: "W1".into(),
            insulator: Some(VEE.into()),
            ..Default::default()
        });
    }
    // The braced post beside the string there, level, 3 m long.
    let w = s.wire("W11").unwrap().position;
    s.points.push(StructurePoint {
        label: "P".into(),
        position: [w[0], w[1] - 3.0, w[2]],
        ..Default::default()
    });
    s.strings.push(InsulatorString {
        label: "S-P".into(),
        top: "P".into(),
        wire: "W11".into(),
        insulator: Some(POST.into()),
        post: true,
        hinged: true,
        hinge_friction_nm: Some(120.0),
        ..Default::default()
    });
}

/// The example line changed by `edit`, `library` in a folder of its project.
pub(super) fn project(
    name: &str,
    library: &[InsulatorAssembly],
    edit: impl FnOnce(&mut ohl_line::Line),
) -> model::Model {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-{name}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("Insulators")).unwrap();
    for a in library {
        let file = dir.join("Insulators").join(format!("{}.ohli", a.id));
        std::fs::write(file, a.to_toml()).unwrap();
    }
    let mut line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
    edit(&mut line);
    let file = dir.join("p.ohl");
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    model::load(
        Sources {
            file,
            library: Some(root().join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            insulators: Some(dir.join("Insulators")),
            point_budget: 0,
            corridor: 60.0,
            user: Some("tester".into()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap()
}

/// A string's fields but its assembly's name and its volumes (compared where
/// they stand).
pub(super) fn fields(x: &InsulatorString) -> serde_json::Map<String, serde_json::Value> {
    let serde_json::Value::Object(mut m) = serde_json::to_value(x).unwrap() else {
        panic!("not an object");
    };
    m.remove("insulator");
    m.remove("shapes");
    m
}

/// Where the shapes of each string stand, the string swung and its
/// conductor at an angle: "structure string" and the solids.
pub(super) fn placed(
    line: &ohl_line::Line,
    library: &ohl_structures::InsulatorLibrary,
) -> Vec<(
    String,
    Vec<(ElectricalState, ohl_clearance::volumes::Convex)>,
)> {
    ohl_clearance::internal::string_fits(line, library)
        .iter()
        .map(|f| {
            let (top, bottom) = f.still;
            let at = ohl_clearance::volumes::StringAt {
                top,
                bottom: [bottom[0] + 0.7, bottom[1] + 0.4, bottom[2] + 0.1],
                still: f.still,
                strain: false,
                orientation_deg: f.orientation_deg,
                wire_direction: Some([0.8, 0.6]),
            };
            let solids = ohl_clearance::volumes::place(&f.volumes, &f.volumes.shapes, &at);
            (
                format!("{} {}", f.structure, f.label),
                solids.into_iter().map(|p| (p.state, p.convex)).collect(),
            )
        })
        .collect()
}

/// Every assembly deleted at once: each of their strings is, field by field,
/// what it was, and its shapes stand where they stood. All an assembly can
/// give is given by these four: a new field of a string that comes from the
/// assembly shows as one more name in the list.
#[test]
fn a_deleted_assembly_leaves_its_strings_all_it_gave() {
    let m = project("assembly-deleted-fields", &assemblies(), on_assemblies);
    let k = TableKind::Insulators;
    let library = &m.types.as_ref().unwrap().1;
    let mut page = TablePage::default();
    for a in assemblies() {
        assert!(library.get(&a.id).is_some(), "{}", a.id);
        page.deleted.insert(a.id);
    }
    let changes = k.changes(&m, 0, &k.rows(&m, 0), &page).unwrap();
    let mut stored = m.stored_line().unwrap().clone();
    for (_, c) in changes.commands {
        let ohl_session::Command::Put { id, value, .. } = c else {
            panic!("not a structure");
        };
        let s: Structure = serde_json::from_value(value).unwrap();
        *stored.structures.iter_mut().find(|x| x.id == id).unwrap() = s;
    }
    let none = ohl_structures::InsulatorLibrary::default();
    let after = stored.resolve(&Default::default(), &none).unwrap();
    let mut given = BTreeSet::new();
    let mut strings = 0;
    for s in &m.line.structures {
        let own = m.stored_line().unwrap().structure(&s.id).unwrap();
        for x in s.strings.iter().filter(|x| x.insulator.is_some()) {
            strings += 1;
            let y = after.structure(&s.id).unwrap().string(&x.label).unwrap();
            assert_eq!(y.insulator, None);
            assert_eq!(fields(y), fields(x), "{} {}", s.id, x.label);
            let own = fields(own.string(&x.label).unwrap());
            given.extend(
                fields(x)
                    .into_iter()
                    .filter(|(name, v)| own.get(name) != Some(v))
                    .map(|(name, _)| name)
                    // From where the V's legs stand, not from the assembly.
                    .filter(|n| !["length", "angle_deg", "direction_deg"].contains(&n.as_str())),
            );
        }
    }
    assert_eq!(strings, 7);
    let names: Vec<&str> = given.iter().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "cantilever_load",
            "compression",
            "deflection",
            "ice_diameter",
            "max_load",
            "max_swing_across_deg",
            "max_swing_along_deg",
            "max_swing_deg",
            "post",
            "ratings",
            "stiffness",
            "weight",
            "wind_area",
        ]
    );
    let (was, is) = (placed(&m.line, library), placed(&after, &none));
    assert_eq!(was.len(), 7);
    // Three horns and the yoke they share; its own horn over the assembly's.
    assert_eq!(was.iter().find(|p| p.0 == "T3 S1").unwrap().1.len(), 4);
    assert_eq!(was, is);
    // The V's legs keep half each of its weight and its wind area.
    let leg = after.structure("T4").unwrap().string("S-V1").unwrap();
    assert_eq!((leg.weight, leg.wind_area), (617.0, 0.31));
}

/// Shapes blocked from swinging cannot be a string's own: said, nothing
/// changed. Without a string on it the assembly can go.
#[test]
fn an_assembly_with_blocked_shapes_is_not_taken_from_its_strings() {
    let mut library = assemblies();
    library[1].volumes.twist = Freedom::Blocked;
    for used in [true, false] {
        let m = project(&format!("assembly-blocked-{used}"), &library, |l| {
            if used {
                on_assemblies(l);
            }
        });
        let k = TableKind::Insulators;
        let mut page = TablePage::default();
        page.deleted.insert(TWIN.into());
        let changes = k.changes(&m, 0, &k.rows(&m, 0), &page);
        if used {
            let e = changes.err().unwrap();
            assert!(e.contains(TWIN) && e.contains("blocked (twist)"), "{e}");
        } else {
            assert_eq!(changes.unwrap().commands.len(), 0);
        }
    }
}

/// Deleted in the window (confirmed): a fixed post is a post still, with
/// their ratings, under a new label.
#[test]
fn a_post_stays_a_post_when_its_assembly_is_deleted() {
    use super::objects::apply_table;
    let model = project("assembly-deleted-post", &assemblies(), |l| {
        let k = l.structures.iter().position(|s| s.id == "T2").unwrap();
        let x = string(&mut l.structures[k], "S1");
        x.insulator = Some(POST.into());
        x.weight = 0.0;
    });
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    let k = TableKind::Insulators;
    let string = |h: &mut Harness<'_, App>| -> InsulatorString {
        let r = h.state_mut().ready().unwrap();
        r.model
            .line
            .structure("T2")
            .unwrap()
            .string("S1")
            .unwrap()
            .clone()
    };
    let was = string(&mut h);
    assert!(was.post && was.cantilever_load == Some(9_100.0));
    let r = h.state_mut().ready().unwrap();
    r.tables.entry(k).or_default().deleted.insert(POST.into());
    apply_table(&mut h, k, true).unwrap();
    let is = string(&mut h);
    assert_ne!(is.insulator, was.insulator);
    assert_eq!(fields(&is), fields(&was));
    let r = h.state_mut().ready().unwrap();
    assert!(r.model.types.as_ref().unwrap().1.get(POST).is_none());
}

/// The Edit window of each structure on the library's strings (a V, posts,
/// a dead end): opened as stored, applied without a change the same.
#[test]
fn the_edit_window_opens_a_structure_as_stored() {
    let mut app = App::with_model(
        project("edit-window-as-stored", &assemblies(), on_assemblies),
        None,
    );
    let r = app.ready().unwrap();
    for id in ["T2", "T3", "T4"] {
        r.placed = None;
        r.edit_structure(id);
        let p = r.placed.as_ref().unwrap();
        let library = &r.model.types.as_ref().unwrap().1;
        let stored = r.model.stored_line().unwrap();
        assert_eq!(
            Some(&p.structure(stored, library).unwrap()),
            stored.structure(id),
            "{id}"
        );
    }
}
