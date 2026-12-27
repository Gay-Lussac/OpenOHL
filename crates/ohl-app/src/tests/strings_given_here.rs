// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! "(given here)" as a string's library label in the strings window: the
//! string keeps everything its entry gave it (2026-12-27). Every value
//! INVENTED.

use super::strings_deleted_assembly::{
    POST, TWIN, VEE, assemblies, fields, on_assemblies, placed, project,
};
use super::*;

use crate::editors::{Form, StringForm};
use ohl_line::{InsulatorString, Structure};
use ohl_structures::Freedom;

/// The strings window of string `label` of `structure` and its row there.
pub(super) fn opened(m: &model::Model, structure: &str, label: &str) -> (StringForm, usize) {
    let f = StringForm::of_string(m, structure, label).unwrap();
    let k = f.strings.iter().position(|x| x.label == label).unwrap();
    (f, k)
}

/// The stored line with `f` applied.
pub(super) fn applied(m: &model::Model, f: StringForm) -> ohl_line::Line {
    let (_, command) = Form::String(f).command(m, false).unwrap();
    let ohl_session::Command::Put { id, value, .. } = command else {
        panic!("not a structure");
    };
    let mut line = m.stored_line().unwrap().clone();
    let s: Structure = serde_json::from_value(value).unwrap();
    *line.structures.iter_mut().find(|x| x.id == id).unwrap() = s;
    line
}

/// [`fields`] without the weight and the geometry (read back from where the
/// points stand).
pub(super) fn kept(x: &InsulatorString) -> serde_json::Map<String, serde_json::Value> {
    let mut m = fields(x);
    for name in ["weight", "length", "angle_deg", "direction_deg"] {
        m.remove(name);
    }
    m
}

/// A solid's kind and its numbers, as it is printed.
pub(super) fn numbers(c: &ohl_clearance::volumes::Convex) -> (String, Vec<f64>) {
    let text = format!("{c:?}");
    let kind = text.split(['(', ' ', '{']).next().unwrap().to_owned();
    let numbers = text
        .split(|c: char| !(c.is_ascii_digit() || "+-.e".contains(c)))
        .filter_map(|w| w.parse().ok())
        .collect();
    (kind, numbers)
}

/// Each string of the seven given here, its weight then changed: field by
/// field what it was, its shapes where they were.
#[test]
fn a_string_given_here_keeps_all_its_entry_gave() {
    let m = project("given-here-fields", &assemblies(), on_assemblies);
    let (types, library) = m.types.as_ref().unwrap();
    let was = placed(&m.line, library);
    let mut strings = 0;
    for s in &m.line.structures {
        for x in s.strings.iter().filter(|x| x.insulator.is_some()) {
            strings += 1;
            let what = format!("{} {}", s.id, x.label);
            let (mut f, k) = opened(&m, &s.id, &x.label);
            f.give_here(&m, k).unwrap();
            // Seen in the window as its own.
            let row = &f.strings[k];
            assert_eq!(row.insulator, None, "{what}");
            assert_eq!(row.limits, x.limits(), "{what}");
            assert_eq!((row.weight, row.ratings), (x.weight, x.ratings), "{what}");
            assert_eq!(
                (
                    row.post.post,
                    row.post.cantilever_load,
                    row.post.ice_diameter
                ),
                (x.post, x.cantilever_load, x.ice_diameter),
                "{what}"
            );
            f.strings[k].weight += 50.0;
            let line = applied(&m, f).resolve(types, library).unwrap();
            let y = line.structure(&s.id).unwrap().string(&x.label).unwrap();
            assert_eq!(y.insulator, None, "{what}");
            assert_eq!(y.weight, x.weight + 50.0, "{what}");
            assert_eq!(kept(y), kept(x), "{what}");
            // Its shapes to a hundredth of a millimetre (the window turns
            // the points to the structure's axes and back).
            let is = placed(&line, library);
            let of = |all: &[(String, Vec<(_, ohl_clearance::volumes::Convex)>)]| {
                all.iter().find(|p| p.0 == what).unwrap().1.clone()
            };
            let (a, b) = (of(&was), of(&is));
            assert_eq!(a.len(), b.len(), "{what}");
            for ((state, a), (now, b)) in a.iter().zip(&b) {
                assert_eq!(state, now, "{what}");
                let ((kind, a), (now, b)) = (numbers(a), numbers(b));
                assert_eq!((kind, a.len()), (now, b.len()), "{what}");
                let near = a.iter().zip(&b).all(|(p, q)| (p - q).abs() < 1e-5);
                assert!(near, "{what}: {a:?} {b:?}");
            }
        }
    }
    assert_eq!(strings, 7);
}

/// A limit unticked after "(given here)" is not given; with nothing the
/// entries are found by changed, the string has its entry again, its own
/// values as they were (else its shapes would count twice); another entry
/// chosen gives its own values, none of the first's left.
#[test]
fn a_string_given_here_can_be_changed_and_taken_back() {
    let m = project("given-here-changed", &assemblies(), on_assemblies);
    let (mut f, k) = opened(&m, "T3", "S1");
    f.give_here(&m, k).unwrap();
    f.strings[k].weight += 50.0;
    f.strings[k].limits.max_load = None;
    let line = applied(&m, f);
    let x = line.structure("T3").unwrap().string("S1").unwrap();
    assert_eq!((x.max_load, x.max_swing_deg), (None, Some(61.0)));
    assert_eq!(x.shapes.len(), 4);

    // Nothing changed: as applied without "(given here)".
    let (plain, _) = opened(&m, "T3", "S1");
    let (mut f, k) = opened(&m, "T3", "S1");
    f.give_here(&m, k).unwrap();
    assert_eq!(applied(&m, f), applied(&m, plain));

    // A V's leg is given no V entry: its values its own even so.
    let (mut f, k) = opened(&m, "T4", "S-V1");
    assert_eq!(f.strings[k].insulator.as_deref(), Some(VEE));
    f.give_here(&m, k).unwrap();
    let line = applied(&m, f);
    let x = line.structure("T4").unwrap().string("S-V1").unwrap();
    assert_eq!((x.insulator.as_deref(), x.weight), (None, 617.0));
    assert_eq!(x.shapes.len(), 2);

    // Another entry: the one's limits and shapes gone.
    let (mut f, k) = opened(&m, "T3", "S1");
    let row = f.strings[k].clone();
    f.give_here(&m, k).unwrap();
    let library = &m.types.as_ref().unwrap().1;
    let mut entries = library.clone();
    let mut a = library.get(TWIN).unwrap().clone();
    a.id = "another".into();
    entries
        .insert(std::path::Path::new("another.ohli"), a)
        .unwrap();
    f.take_from_library(k, &entries, "another");
    let x = &f.strings[k];
    assert_eq!(x.insulator.as_deref(), Some("another"));
    assert_eq!(
        (x.limits, x.ratings, &x.post),
        (row.limits, row.ratings, &row.post)
    );
    assert!(x.given.is_none());
}

/// Another library entry chosen in the strings window: what was only the old
/// entry's goes, what is the string's own stays, by the very rule of the
/// Strings table ([`crate::tables::kept_values::replace`]).
#[test]
fn another_entry_in_the_window_drops_the_old_ones_values() {
    let m = project("window-other-entry", &assemblies(), |line| {
        on_assemblies(line);
        let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        // The entry's ratings kept as its own, as older programs did.
        let x = super::strings_deleted_assembly::string(s, "S1");
        x.post = true;
        x.max_load = Some(123_000.0);
        x.compression = Some(41_000.0);
        x.cantilever_load = Some(9_100.0);
        x.ice_diameter = Some(0.22);
        x.exit_angle_deg = Some(-5.0);
        x.ratings = Some(ohl_structures::RatingKind::DesignValue);
    });
    let library = &m.types.as_ref().unwrap().1;
    for label in ["S1", "S11"] {
        let (mut f, k) = opened(&m, "T2", label);
        f.take_from_library(k, library, TWIN);
        let line = applied(&m, f);
        let x = line.structure("T2").unwrap().string(label).unwrap();
        let mut table = m
            .stored_line()
            .unwrap()
            .structure("T2")
            .unwrap()
            .string(label)
            .unwrap()
            .clone();
        crate::tables::kept_values::replace(
            &mut table,
            library.get(POST),
            library.get(TWIN).unwrap(),
        );
        let but_shown = |x: &InsulatorString| {
            let mut m = kept(x);
            // The window writes the entry's numbers it shows.
            for name in ["wind_area", "stiffness"] {
                m.remove(name);
            }
            (m, x.insulator.clone(), x.shapes.clone())
        };
        assert_eq!(but_shown(x), but_shown(&table), "{label}");
        assert!(!x.post && x.cantilever_load.is_none() && x.exit_angle_deg.is_none());
        assert!(x.ice_diameter.is_none() && x.max_load.is_none());
        // S11's compression is its own, not the entry's.
        let own = (label == "S11").then_some(17_000.0);
        assert_eq!(x.compression, own, "{label}");
        assert_eq!(x.ratings.is_some(), own.is_some(), "{label}");
    }
}

/// In the window: "(given here)" chosen, the entry's values shown; one with
/// blocked shapes keeps its label, the reason shown.
#[test]
fn given_here_is_chosen_in_the_window() {
    let mut library = assemblies();
    library[1].volumes.twist = Freedom::Blocked;
    let model = project("given-here-window", &library, on_assemblies);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1100.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    for (structure, id) in [("T2", POST), ("T3", TWIN)] {
        let r = h.state_mut().ready().unwrap();
        let (f, _) = opened(&r.model, structure, "S1");
        r.editor = Some(Form::String(f));
        h.run();
        h.get_all_by_role(egui::accesskit::Role::ComboBox)
            .find(|n| n.accesskit_node().value().as_deref() == Some(id))
            .unwrap()
            .click();
        h.run();
        h.get_all_by_label("(given here)")
            .rfind(|n| n.accesskit_node().role() != egui::accesskit::Role::ComboBox)
            .unwrap()
            .click();
        h.run();
        let r = h.state_mut().ready().unwrap();
        let Some(Form::String(f)) = &r.editor else {
            panic!("the window is closed");
        };
        let x = f.strings.iter().find(|x| x.label == "S1").unwrap();
        if id == POST {
            assert_eq!((x.insulator.as_deref(), &f.note), (None, &None));
            assert_eq!(x.post.cantilever_load, Some(9_100.0));
        } else {
            assert_eq!(x.insulator.as_deref(), Some(TWIN));
            assert!(
                f.note.as_ref().unwrap().contains("blocked (twist)"),
                "{:?}",
                f.note
            );
            h.get_by_label_contains("a string cannot keep that as its own");
        }
    }
}
