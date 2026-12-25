// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The member sizer (O49 stage 1) on an invented plane truss, statically
//! determinate (its forces do not depend on the sections without its own
//! weight): A (0, 0, 0) and B (0, 0, 2 m) pinned, C (2 m, 0, 0), D (2 m,
//! 0, 2 m), E (4 m, 0, 0) held across the plane; 30 kN down at E. By hand:
//! AC 60 kN and CE 30 kN in compression (group `bottom`), BD 30 kN in
//! tension (`top`), CD 30 kN in compression, BC and DE 42.43 kN in tension
//! (`web`). The core's simple check (tension A f_y, compression the
//! smaller of A f_y and π² E I_v / L²), every member bolted with two 16 mm
//! bolts (the default minimums: edge 1.5 d = 24 mm — a 40 mm leg has 20 mm
//! to the toe at mid-leg and a 45 mm one 22.5 mm: neither takes them).

use ohl_sections::SectionLibrary;
use ohl_structure_loads::{At, LoadRow, LoadTable, Source};
use ohl_structures::{LibraryItem, StructureType};

use crate::CaseToRun;
use crate::sizing::{self, Settings, SizingInput};

/// Invented equal angles, one steel (f_y 355 MPa, 7850 kg/m³).
pub(crate) const LIBRARY: &str = r#"format = "ohl-sections"
version = 1
name = "Sizing test angles (invented)"
default_material = "s355"

[[material]]
id = "s355"
name = "Steel (invented)"
elasticity = "210 GPa"
shear_modulus = "81 GPa"
density = "7850 kg/m3"
yield = "355 MPa"
ultimate = "510 MPa"

[[section]]
id = "L40x4"
shape = "equal_angle"
h = "40 mm"
t = "4 mm"
r = "5 mm"

[[section]]
id = "L45x4"
shape = "equal_angle"
h = "45 mm"
t = "4 mm"
r = "6 mm"

[[section]]
id = "L50x5"
shape = "equal_angle"
h = "50 mm"
t = "5 mm"
r = "6 mm"

[[section]]
id = "L60x6"
shape = "equal_angle"
h = "60 mm"
t = "6 mm"
r = "7 mm"

[[section]]
id = "L70x7"
shape = "equal_angle"
h = "70 mm"
t = "7 mm"
r = "8 mm"

[[section]]
id = "L80x8"
shape = "equal_angle"
h = "80 mm"
t = "8 mm"
r = "9 mm"

[[section]]
id = "L90x9"
shape = "equal_angle"
h = "90 mm"
t = "9 mm"
r = "10 mm"

[[section]]
id = "L100x10"
shape = "equal_angle"
h = "100 mm"
t = "10 mm"
r = "11 mm"

[[section]]
id = "T60"
shape = "circular_hollow"
d = "60 mm"
t = "4 mm"
"#;

/// The truss, every member an L80×8 with its design data's thickness and
/// w/t (as a tower program writes them).
pub(crate) const TRUSS: &str = r#"format = "ohl-structure"
version = 21
id = "T"
name = "sizing truss"
kind = "lattice"

[analysis]
nonlinear = false
self_weight = false
capacity = "simple"

[[node]]
id = "A"
point = ["0 m", "0 m", "0 m"]
support = "pinned"

[[node]]
id = "B"
point = ["0 m", "0 m", "2 m"]
support = "pinned"

[[node]]
id = "C"
point = ["2 m", "0 m", "0 m"]
support = ["y"]

[[node]]
id = "D"
point = ["2 m", "0 m", "2 m"]
support = ["y"]

[[node]]
id = "E"
point = ["4 m", "0 m", "0 m"]
support = ["y"]

[[member]]
id = "AC"
nodes = ["A", "C"]
section = "L80x8"
group = "bottom"
design = { thickness = "8 mm", width_thickness = 8.9, bolts = { diameter = "16 mm", count = 2 } }

[[member]]
id = "CE"
nodes = ["C", "E"]
section = "L80x8"
group = "bottom"
design = { bolts = { diameter = "16 mm", count = 2 } }

[[member]]
id = "BD"
nodes = ["B", "D"]
section = "L80x8"
group = "top"
design = { bolts = { diameter = "16 mm", count = 2 } }

[[member]]
id = "CD"
nodes = ["C", "D"]
section = "L80x8"
group = "web"
design = { bolts = { diameter = "16 mm", count = 2 } }

[[member]]
id = "BC"
nodes = ["B", "C"]
section = "L80x8"
group = "web"
design = { bolts = { diameter = "16 mm", count = 2 } }

[[member]]
id = "DE"
nodes = ["D", "E"]
section = "L80x8"
group = "web"
design = { bolts = { diameter = "16 mm", count = 2 } }
"#;

pub(crate) fn library() -> SectionLibrary {
    SectionLibrary::parse(LIBRARY).unwrap()
}

/// 30 kN down at E.
pub(crate) fn table(force: f64) -> LoadTable {
    LoadTable {
        rows: vec![LoadRow {
            case: "down".into(),
            load: None,
            at: At::Joint,
            label: "E".into(),
            force: [0.0, 0.0, force],
            source: Source::Typed,
            evaluated: None,
            missing: None,
            note: String::new(),
            area: None,
            moment: [0.0; 3],
        }],
    }
}

pub(crate) fn cases() -> Vec<CaseToRun> {
    vec![CaseToRun {
        name: "down".into(),
        strength: 1.0,
        self_weight: 1.0,
    }]
}

fn size(text: &str, settings: &Settings) -> sizing::Sizing {
    size_with(text, settings, None)
}

/// With the bolts `bolts` beside it.
fn size_with(
    text: &str,
    settings: &Settings,
    bolts: Option<&ohl_structures::bolts::BoltLibrary>,
) -> sizing::Sizing {
    let t = StructureType::parse(std::path::Path::new("t.ohls"), text).unwrap();
    let lib = library();
    let table = table(30e3);
    let cases = cases();
    sizing::size(
        &SizingInput {
            structure: &t,
            text,
            dir: None,
            bolts,
            sections: &lib,
            table: &table,
            recipes: &[],
            cases: &cases,
            extension: None,
            settings,
        },
        &ohl_core::budget::Budget::new(),
    )
    .unwrap()
}

/// The usage of each member of `text` (one full run), by id.
fn usage_of(text: &str) -> std::collections::HashMap<String, f64> {
    let t = StructureType::parse(std::path::Path::new("t.ohls"), text).unwrap();
    let lib = library();
    let table = table(30e3);
    let cases = cases();
    let run = crate::analyse_structure(
        &crate::RunInput {
            structure: &t,
            text,
            dir: None,
            sections: &lib,
            table: &table,
            recipes: &[],
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs: None,
        },
        &ohl_structures_fe::default_budget(),
    )
    .unwrap();
    let Some(Ok(r)) = &run.cases[0].fe else {
        panic!("not solved")
    };
    r.members
        .iter()
        .map(|m| (m.id.clone(), m.usage.unwrap()))
        .collect()
}

/// The three groups by their `group` (one section each).
#[test]
fn groups_by_group_and_section() {
    let t = StructureType::parse(std::path::Path::new("t.ohls"), TRUSS).unwrap();
    let model = crate::model_of(&t, TRUSS, None, &library()).unwrap();
    let g = sizing::sizing_groups(&t, &model, &[]);
    let names: Vec<&str> = g.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["bottom", "top", "web"]);
    assert_eq!(g[2].members, ["CD", "BC", "DE"]);
    // Split: each member alone, named with its group.
    let g = sizing::sizing_groups(&t, &model, &["web".into()]);
    assert_eq!(g.len(), 5);
    assert!(
        g.iter()
            .any(|g| g.name == "web · BC" && g.members == ["BC"])
    );
    // Two sections in one group: two groups.
    let two = TRUSS.replacen(
        "id = \"CE\"\nnodes = [\"C\", \"E\"]\nsection = \"L80x8\"",
        "id = \"CE\"\nnodes = [\"C\", \"E\"]\nsection = \"L90x9\"",
        1,
    );
    let t = StructureType::parse(std::path::Path::new("t.ohls"), &two).unwrap();
    let g = sizing::sizing_groups(&t, &model, &[]);
    assert!(
        g.iter()
            .any(|g| g.name == "bottom · L80x8" && g.members == ["AC"])
    );
    assert!(
        g.iter()
            .any(|g| g.name == "bottom · L90x9" && g.members == ["CE"])
    );
}

/// Each group's choice passes, and the next lighter section of its family
/// fails its check or its joint fit: the lightest passing. The 40 mm legs
/// pass the check of BD (30 kN tension: 307 mm² × 355 MPa = 109 kN) but
/// not the joint fit (20 mm to the toe, 24 mm needed; the 45 mm legs 22.5
/// mm): L50×5 instead, said with the limits' effect.
#[test]
fn the_lightest_passing_section_per_group() {
    let s = size(TRUSS, &Settings::default());
    assert_eq!(s.settled, sizing::Settled::Settled);
    let by = |n: &str| s.groups.iter().find(|g| g.group.name == n).unwrap();
    let top = by("top");
    assert_eq!(top.to, "L50x5", "{:#?}", s.groups);
    assert_eq!(top.without_fit.as_deref(), Some("L40x4"));
    assert!(
        s.fit_effect.contains("kept 1 group(s) heavier"),
        "{}",
        s.fit_effect
    );
    let order = [
        "L40x4", "L45x4", "L50x5", "L60x6", "L70x7", "L80x8", "L90x9", "L100x10",
    ];
    for g in &s.groups {
        assert!(g.changed(), "{g:?}");
        assert!(g.usage[1].unwrap() <= 1.0, "{g:?}");
        assert!(!g.over_target);
        assert!(g.mass[1] < g.mass[0]);
        assert_eq!(g.fit[1], 0, "{g:?}");
        let at = order.iter().position(|x| *x == g.to).unwrap();
        if at > 0 && g.without_fit.is_none() {
            // The next lighter fails the check (no joint-fit problem from
            // 50 mm legs up).
            let lighter = sizing::apply(
                TRUSS,
                &sizing::Sizing {
                    groups: vec![sizing::GroupChange {
                        to: order[at - 1].into(),
                        ..g.clone()
                    }],
                    ..s.clone()
                },
                std::slice::from_ref(&g.group.name),
            )
            .unwrap();
            let u = usage_of(&lighter);
            assert!(
                g.group.members.iter().any(|m| u[m] > 1.0),
                "{}: {} passes: {u:?}",
                g.group.name,
                order[at - 1]
            );
        }
    }
    assert!(s.mass[1] < s.mass[0]);
    assert!(s.over_target.is_empty());
    // The core's simple check: NOT ON THE SAFE SIDE, said; no code limits.
    assert!(
        s.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE: sized by the core's simple check"))
    );
    assert!(
        s.notes
            .iter()
            .any(|n| n.contains("limits on the members' sizes") && n.contains("not checked"))
    );
    // AC's design thickness and w/t described the L80×8: removed, said.
    assert!(by("bottom").removed.iter().any(|r| r.contains("thickness")));
}

/// A lower target: heavier choices, every usage within it; the joint-fit
/// limits off: the 40 mm leg for BD, said.
#[test]
fn settings_change_the_choice() {
    let tight = size(
        TRUSS,
        &Settings {
            target: 0.5,
            ..Settings::default()
        },
    );
    let normal = size(TRUSS, &Settings::default());
    assert!(tight.mass[1] > normal.mass[1]);
    for g in &tight.groups {
        assert!(g.usage[1].unwrap() <= 0.5, "{g:?}");
    }
    let loose = size(
        TRUSS,
        &Settings {
            joint_fit: false,
            ..Settings::default()
        },
    );
    let top = loose.groups.iter().find(|g| g.group.name == "top").unwrap();
    assert_eq!(top.to, "L40x4");
    assert_eq!(top.fit[1], 2, "{top:?}");
    assert!(
        loose
            .notes
            .iter()
            .any(|n| n.starts_with("joint-fit limits off"))
    );
    // Kept: left as it is.
    let kept = size(
        TRUSS,
        &Settings {
            keep: vec!["web".into()],
            ..Settings::default()
        },
    );
    let web = kept.groups.iter().find(|g| g.group.name == "web").unwrap();
    assert!(!web.changed() && web.not_sized);
    assert_eq!(web.why, "left as it is (asked)");
}

/// With the members' own weight the forces change with the sections: the
/// loop takes rounds and settles; the final run's usage is the full run's.
#[test]
fn the_loop_settles_with_self_weight() {
    let heavy = TRUSS.replace("self_weight = false", "self_weight = true");
    let s = size(&heavy, &Settings::default());
    assert_eq!(s.settled, sizing::Settled::Settled);
    assert!(s.rounds.len() >= 2, "{:?}", s.rounds);
    let chosen = sizing::apply(
        &heavy,
        &s,
        &s.groups
            .iter()
            .map(|g| g.group.name.clone())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(chosen, s.text);
    let t = StructureType::parse(std::path::Path::new("t.ohls"), &chosen).unwrap();
    assert!(
        t.members
            .iter()
            .all(|m| m.section.as_deref() != Some("L80x8"))
    );
}

/// Apply takes only the groups ticked (one edit), and refuses a file whose
/// member is gone.
#[test]
fn apply_takes_the_ticked_groups_only() {
    let s = size(TRUSS, &Settings::default());
    let text = sizing::apply(TRUSS, &s, &["top".into()]).unwrap();
    let t = StructureType::parse(std::path::Path::new("t.ohls"), &text).unwrap();
    for m in &t.members {
        let want = if m.id == "BD" { "L50x5" } else { "L80x8" };
        assert_eq!(m.section.as_deref(), Some(want), "{}", m.id);
    }
    // AC kept: its design data untouched.
    assert!(text.contains("width_thickness = 8.9"));
    let all: Vec<String> = s.groups.iter().map(|g| g.group.name.clone()).collect();
    let text = sizing::apply(TRUSS, &s, &all).unwrap();
    assert!(!text.contains("width_thickness"));
    assert!(text.contains("bolts = { diameter = \"16 mm\", count = 2 }"));
    let gone = TRUSS.replace("id = \"BD\"", "id = \"BX\"");
    assert!(
        sizing::apply(&gone, &s, &["top".into()])
            .unwrap_err()
            .contains("BD")
    );
}

/// The joint fit by hand: a 40 mm leg with a 16 mm bolt — 20 mm to the
/// toe, below the default 1.5 d = 24 mm; a 16 mm bolt's hole in an L40×4
/// is clear of its root (4 + 5 + 8 = 17 mm ≤ 20 mm). AC goes on in line
/// through C as CE: of one section, one part — its end at C holds no bolts
/// (only A's checked); of two sections, a splice — both ends checked. A
/// member with two bolts at an end needs 2 × 24 + 48 = 96 mm there: a 2 m
/// member is long enough, a 0.08 m one not (96 mm with one end, 192 mm
/// with both).
#[test]
fn joint_fit_by_hand() {
    let fit = |text: &str| {
        let t = StructureType::parse(std::path::Path::new("t.ohls"), text).unwrap();
        let model = crate::model_of(&t, text, None, &library()).unwrap();
        sizing::joint_fit(&model, &[0], &[0.0; 6], &sizing::FitRules::default())
    };
    let small = TRUSS.replace("L80x8", "L40x4");
    let (p, unknown) = fit(&small);
    assert_eq!(unknown, 0);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(
        p[0].words
            .contains("AC at A: 20 mm to the toe at mid-leg, below the code's edge distance 24 mm"),
        "{p:?}"
    );
    let spliced = small.replacen(
        "id = \"CE\"\nnodes = [\"C\", \"E\"]\nsection = \"L40x4\"",
        "id = \"CE\"\nnodes = [\"C\", \"E\"]\nsection = \"L45x4\"",
        1,
    );
    let (p, _) = fit(&spliced);
    assert_eq!(p.len(), 2, "{p:?}");
    let short = |text: &str| {
        text.replace(
            "point = [\"2 m\", \"0 m\", \"0 m\"]",
            "point = [\"0.08 m\", \"0 m\", \"0 m\"]",
        )
    };
    let length = |p: &[sizing::FitProblem], need: &str| {
        p.iter()
            .any(|x| x.rule == sizing::FitRule::Length && x.words.contains(need))
    };
    let (p, _) = fit(&short(&small));
    assert!(length(&p, "need 96 mm"), "{p:?}");
    let (p, _) = fit(&short(&spliced));
    assert!(length(&p, "need 192 mm"), "{p:?}");
    assert!(length(&p, "; 48 mm apart: the default minimum)"), "{p:?}");
    // By a code whose spacing for strength is small, the bolts passing
    // little force: apart as their nuts need, 24 mm × 2/√3 + 9.5 = 37 mm, and
    // both said.
    let weak = "bolts = { diameter = \"16 mm\", count = 5, grade = \"8.8\", \
                shear_capacity = \"10 kN\" }";
    let coded = TRUSS
        .replace("capacity = \"simple\"", "capacity = \"asce10-97\"")
        .replace("bolts = { diameter = \"16 mm\", count = 2 }", weak);
    let (p, _) = fit(&short(&coded));
    assert!(
        length(
            &p,
            "; 37 mm apart: room to tighten the nuts, 27.7 mm across their points + 9.5 mm; the code's minimum "
        ),
        "{p:?}"
    );
}

/// A section not in the library: its group left as it is, said.
#[test]
fn a_section_outside_the_library_is_left() {
    let own = TRUSS.replacen(
        "id = \"BD\"\nnodes = [\"B\", \"D\"]\nsection = \"L80x8\"",
        "id = \"BD\"\nnodes = [\"B\", \"D\"]\nsection = \"own\"",
        1,
    ) + "\n[[section]]\nid = \"own\"\narea = \"10 cm2\"\niy = \"50 cm4\"\niz = \"50 cm4\"\ni_min = \"20 cm4\"\nmaterial = \"m\"\n[[material]]\nid = \"m\"\nelasticity = \"210 GPa\"\nyield = \"355 MPa\"\n";
    let s = size(&own, &Settings::default());
    let top = s.groups.iter().find(|g| g.group.name == "top").unwrap();
    assert!(top.not_sized && !top.changed());
    assert!(
        top.why.contains("not in the project's section library"),
        "{}",
        top.why
    );
}

/// The heavier of a cycle per group.
#[test]
fn a_cycle_takes_the_heavier() {
    let lib = library();
    let h = sizing::heavier(
        &lib,
        &[
            vec!["L50x5".into(), "L70x7".into()],
            vec!["L60x6".into(), "L45x4".into()],
        ],
    );
    assert_eq!(h, ["L60x6", "L70x7"]);
}

/// The summary names each change and every member above the target.
#[test]
fn summary_in_lines() {
    let s = size(TRUSS, &Settings::default());
    let lines = sizing::summary(&s);
    assert!(
        lines[0].starts_with("3 of 3 group(s) changed"),
        "{}",
        lines[0]
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("* top (1 member(s)): L80x8 → L50x5")),
        "{lines:#?}"
    );
}

/// The detailing practice's plate thicknesses (O44 L29) as joint-fit
/// limits: the shop makes plates up to 5 mm only, so a member with 6 mm
/// legs or more cannot go onto a plate. The bottom chord needs an L60×6 at
/// least for its check (AC: 60 kN in compression over 2 m; an L50×5 buckles
/// at about 24 kN): no section of its family both passes and fits — the
/// lightest passing taken, its problems said; the top chord (an L50×5)
/// fits as before.
#[test]
fn the_practice_plates_limit_the_choice() {
    let text = format!(
        "{TRUSS}\n[layout_practice.plates]\nleast_thickness = \"0 mm\"\nthicknesses = [\"4 mm\", \
         \"5 mm\"]\n"
    );
    let s = size(&text, &Settings::default());
    let free = size(TRUSS, &Settings::default());
    let by =
        |s: &sizing::Sizing, n: &str| s.groups.iter().find(|g| g.group.name == n).unwrap().clone();
    let bottom = by(&s, "bottom");
    assert_eq!(bottom.basis, sizing::Basis::FitNotMet, "{bottom:?}");
    assert_eq!(bottom.to, by(&free, "bottom").to);
    assert!(bottom.fit[1] > 0, "{bottom:?}");
    assert_eq!(by(&s, "top").to, "L50x5");
    assert!(
        s.notes
            .iter()
            .any(|n| n.contains("legs thicker than every plate the detailing practice lists")),
        "{:?}",
        s.notes
    );
    assert!(
        s.notes
            .iter()
            .any(|n| n.contains("joint fit by the detailing practice of this structure file's own")),
        "{:?}",
        s.notes
    );
    // Without the practice: the default, said.
    assert!(
        free.notes
            .iter()
            .any(|n| n == "joint fit by the default detailing practice"),
        "{:?}",
        free.notes
    );
}

/// The practice's bolts per end for ends without bolts of their own: per
/// member class, else its picked bolt's count (the layout's own values).
#[test]
fn the_practice_bolt_counts() {
    let t: toml::Table = "[bolts]\ncount = 3\n[classes.bracing.bolts]\ncount = 4\n"
        .parse()
        .unwrap();
    let p = crate::practice::in_force(Some(&t), None).unwrap();
    let r = sizing::FitRules::of(p.as_ref(), None);
    assert_eq!(r.picked_count(Some("bracing")), 4);
    assert_eq!(r.picked_count(Some("leg")), 3);
    assert_eq!(r.picked_count(None), 3);
    assert!(r.has_rules());
    let d = sizing::FitRules::default();
    assert_eq!(d.picked_count(Some("bracing")), 2);
    assert!(!d.has_rules());
}

/// Capacities written by hand describe their section: the group is left
/// as it is, said; a structure analysed from a model file of its own and a
/// target above 100 % are refused.
#[test]
fn what_the_sizer_leaves_and_refuses() {
    let hand = TRUSS.replace(
        "id = \"BD\"\nnodes = [\"B\", \"D\"]",
        "id = \"BD\"\nnodes = [\"B\", \"D\"]\ncapacity_tension = \"100 kN\"",
    );
    let s = size(&hand, &Settings::default());
    let top = s.groups.iter().find(|g| g.group.name == "top").unwrap();
    assert!(top.not_sized && !top.changed(), "{top:?}");
    assert!(
        top.why.contains("capacities written by hand"),
        "{}",
        top.why
    );
    let run = |text: &str, settings: &Settings| {
        let t = StructureType::parse(std::path::Path::new("t.ohls"), text).unwrap();
        let lib = library();
        let table = table(30e3);
        let cases = cases();
        sizing::size(
            &SizingInput {
                structure: &t,
                text,
                dir: None,
                bolts: None,
                sections: &lib,
                table: &table,
                recipes: &[],
                cases: &cases,
                extension: None,
                settings,
            },
            &ohl_core::budget::Budget::new(),
        )
    };
    let over = run(
        TRUSS,
        &Settings {
            target: 1.2,
            ..Settings::default()
        },
    )
    .unwrap_err();
    assert!(over.contains("at most 100 %"), "{over}");
    let own = TRUSS.replace(
        "kind = \"lattice\"",
        "kind = \"lattice\"\nmodel = \"t.ohlfe\"",
    );
    let e = run(&own, &Settings::default()).unwrap_err();
    assert!(e.contains("finite-element model file (t.ohlfe)"), "{e}");
}

/// O49 stage 1b (2026-11-27): the bolts govern. The truss checked by the
/// bundled ASCE 10-97 plugin, its bolts given 10 kN per plane: AC's 60 kN
/// needs six (20 kN with its two), more than any section gives — the
/// group is not made heavier for it, its bolts are proposed (more of its
/// own: no bolt library beside it), within the joint-fit limits; the run
/// with them passes; Apply writes them with the sections; a group not
/// ticked keeps its bolts.
#[test]
fn the_bolts_govern() {
    let text = TRUSS
        .replace("capacity = \"simple\"", "capacity = \"asce10-97\"")
        .replace(
            "bolts = { diameter = \"16 mm\", count = 2 }",
            "bolts = { diameter = \"16 mm\", count = 2, shear_capacity = \"10 kN\" }",
        );
    let s = size(&text, &Settings::default());
    let bottom = s.groups.iter().find(|g| g.group.name == "bottom").unwrap();
    let b = bottom.bolts.first().expect("bolts proposed");
    assert!(b.pick.count >= 6, "{b:?}");
    assert_eq!(b.from, "2 × 16 mm");
    assert!(
        bottom
            .bolts_govern
            .as_ref()
            .is_some_and(|w| w.starts_with("the bolts govern (bolt shear")),
        "{bottom:?}"
    );
    assert!(s.over_target.is_empty(), "{:?}", s.over_target);
    assert!(
        s.notes
            .iter()
            .any(|n| n.contains("group(s) where the bolts govern")),
        "{:?}",
        s.notes
    );
    assert!(
        sizing::summary(&s)
            .iter()
            .any(|l| l.starts_with("    bolts 2 × 16 mm → ")),
        "{:?}",
        sizing::summary(&s)
    );
    let applied = sizing::apply(&text, &s, std::slice::from_ref(&bottom.group.name)).unwrap();
    let t = StructureType::parse(std::path::Path::new("t.ohls"), &applied).unwrap();
    let count = |id: &str| {
        let m = crate::model_of(&t, &applied, None, &library()).unwrap();
        m.members
            .iter()
            .find(|m| m.id == id)
            .and_then(|m| m.design.bolts)
            .map(|b| b.count)
    };
    assert_eq!(count("AC"), Some(b.pick.count));
    assert_eq!(count("BD"), Some(2));
}

/// O49 stage 1b: a larger bolt of the library where more of the group's
/// own do not fit; the count by the per-plane capacities.
#[test]
fn a_larger_bolt_by_its_capacity() {
    use crate::sizing_bolts::{BoltPick, count_for};
    let m16 = BoltPick {
        count: 6,
        diameter: 0.016,
        hole: None,
        shear_capacity: Some(60e3),
        ultimate: None,
        bolt: None,
        grade: None,
    };
    let m20 = BoltPick {
        count: 2,
        diameter: 0.020,
        hole: Some(0.022),
        shear_capacity: Some(94e3),
        ultimate: Some(800e6),
        bolt: Some("M20".into()),
        grade: Some("8.8".into()),
    };
    assert_eq!(count_for(&m16, 6, &m20), 4);
    let m20_bare = BoltPick {
        shear_capacity: None,
        ..m20.clone()
    };
    // By the areas: 6 × (16/20)² = 3.84.
    assert_eq!(count_for(&m16, 6, &m20_bare), 4);
    // And by the strengths where both give one: 3.84 × 1000/800 = 4.8.
    let m16_strong = BoltPick {
        shear_capacity: None,
        ultimate: Some(1000e6),
        ..m16.clone()
    };
    assert_eq!(count_for(&m16_strong, 6, &m20_bare), 5);
    assert_eq!(m20.words(), "2 × 20 mm (M20)");
}

/// The larger bolts tried (2026-12-25): those of the members' own class
/// first, smallest first; another class only above the largest of these,
/// and said. The shipped invented bolts in the order as before.
#[test]
fn a_larger_bolt_of_the_same_grade_first() {
    use crate::sizing_bolts::{BoltPick, options, other_grade_words};
    let shipped = |at: &str, file: &str| {
        let p = ohl_core::files::shipped_library(at).join(file);
        ohl_structures::bolts::BoltLibrary::load(&p).unwrap()
    };
    let own = |d: f64, grade: Option<&str>| BoltPick {
        count: 4,
        diameter: d / 1e3,
        hole: None,
        shear_capacity: None,
        ultimate: None,
        bolt: None,
        grade: grade.map(str::to_owned),
    };
    let ids = |lib: &_, base: &BoltPick| -> Vec<String> {
        (options(lib, base).into_iter())
            .map(|o| o.bolt.unwrap())
            .collect()
    };
    let metric = shipped("start/bolts", "metric-bolts.ohlb");
    assert_eq!(
        ids(&metric, &own(16.0, Some("8.8"))),
        ["M20-8.8", "M22-8.8", "M24-8.8", "M27-8.8", "M30-8.8"]
    );
    assert_eq!(
        ids(&metric, &own(24.0, Some("5.6"))),
        ["M27-5.6", "M30-5.6"]
    );
    // Without a grade: any, the first by its id, as before.
    assert_eq!(ids(&metric, &own(27.0, None)), ["M30-10.9"]);
    // No larger one of its own left: another, above the largest of its own.
    let mut few = metric.clone();
    few.bolts
        .retain(|b| b.id != "M27-8.8" && b.id != "M30-8.8" && b.id != "M30-10.9");
    let base = own(20.0, Some("8.8"));
    assert_eq!(
        ids(&few, &base),
        ["M22-8.8", "M24-8.8", "M27-10.9", "M30-5.6"]
    );
    let said: Vec<Option<String>> = (options(&few, &base).iter())
        .map(|o| other_grade_words(&base, o))
        .collect();
    assert_eq!((&said[0], &said[1]), (&None, &None));
    let w = said[2].as_ref().unwrap();
    assert!(
        w.starts_with("ANOTHER BOLT GRADE: 10.9 instead of 8.8"),
        "{w}"
    );
    assert_eq!(
        other_grade_words(&own(20.0, None), &options(&few, &base)[2]),
        None
    );
    // The invented ones: two of 7.7, the largest of 9.7.
    let example = shipped("bolts", "example-bolts.ohlb");
    for grade in [None, Some("7.7")] {
        assert_eq!(
            ids(&example, &own(13.0, grade)),
            ["X17-example", "X21-example"]
        );
    }
    // A grade the model cannot read: that bolt is left out.
    let mut named = example.clone();
    named.bolts[1].grade = Some("A325".into());
    assert_eq!(ids(&named, &own(13.0, Some("7.7"))), ["X21-example"]);
}

/// The whole run with several classes per diameter beside the structure:
/// a truss a tenth as large under the same load, its members too short for
/// the 16 mm bolts of 8.8 their forces need: they go to larger ones of 8.8;
/// with none of 8.8 left, to another class, said on the group and in the
/// notes.
#[test]
fn a_larger_bolt_is_of_the_same_grade_in_a_run() {
    let bolted = "bolts = { diameter = \"16 mm\", count = 2, grade = \"8.8\", \
                  shear_capacity = \"10 kN\" }";
    let text = TRUSS
        .replace("\"2 m\"", "\"0.2 m\"")
        .replace("\"4 m\"", "\"0.4 m\"")
        .replace("capacity = \"simple\"", "capacity = \"asce10-97\"")
        .replace("bolts = { diameter = \"16 mm\", count = 2 }", bolted);
    let shipped = ohl_core::files::shipped_library("start/bolts").join("metric-bolts.ohlb");
    let all = std::fs::read_to_string(shipped).unwrap();
    for only_other in [false, true] {
        let lib = match only_other {
            false => all.clone(),
            true => all.replace("grade = \"8.8\"", "grade = \"9.8\""),
        };
        let bolts = ohl_structures::bolts::BoltLibrary::parse(&lib).unwrap();
        let s = size_with(&text, &Settings::default(), Some(&bolts));
        let larger: Vec<_> = (s.groups.iter().flat_map(|g| &g.bolts))
            .filter(|b| b.pick.diameter > 0.0161)
            .collect();
        assert!(!larger.is_empty(), "{:?}", s.groups);
        for b in larger {
            let other = b.why.contains("ANOTHER BOLT GRADE");
            assert_eq!(other, only_other, "{b:?}");
            assert_eq!(b.pick.grade.as_deref() == Some("8.8"), !only_other, "{b:?}");
        }
        let noted = s.notes.iter().any(|n| n.starts_with("ANOTHER BOLT GRADE"));
        assert_eq!(noted, only_other, "{:?}", s.notes);
    }
    // The shipped invented ones: the run goes through, a larger one taken.
    // One of them with a grade that is not two numbers: left out and said,
    // the run does not stop.
    let invented = ohl_core::files::shipped_library("bolts").join("example-bolts.ohlb");
    let invented = std::fs::read_to_string(invented).unwrap();
    for named in [false, true] {
        let lib = match named {
            false => invented.clone(),
            true => invented.replace("\"7.7\"", "\"x\""),
        };
        let bolts = ohl_structures::bolts::BoltLibrary::parse(&lib).unwrap();
        let s = size_with(&text, &Settings::default(), Some(&bolts));
        let taken: Vec<&str> = (s.groups.iter().flat_map(|g| &g.bolts))
            .filter_map(|b| b.pick.bolt.as_deref())
            .collect();
        assert!(!taken.is_empty(), "{:?}", s.groups);
        assert!(!named || !taken.contains(&"X17-example"), "{taken:?}");
        let said = (s.notes.iter()).any(|n| n.contains("not tried") && n.contains("X17-example"));
        assert_eq!(said, named, "{:?}", s.notes);
    }
}

/// A leg too narrow for its bolt asks for a wider one, not for a larger
/// bolt (2026-12-25): on the 2 m members there is room for more of the 16 mm
/// bolts, on the lightest angles none for the bolt itself. With the metric
/// bolts beside the structure the choice is that without them.
#[test]
fn a_leg_too_narrow_asks_for_no_larger_bolt() {
    let bolted = "bolts = { diameter = \"16 mm\", count = 2, grade = \"8.8\", \
                  shear_capacity = \"10 kN\" }";
    let text = TRUSS
        .replace("capacity = \"simple\"", "capacity = \"asce10-97\"")
        .replace("bolts = { diameter = \"16 mm\", count = 2 }", bolted);
    let shipped = ohl_core::files::shipped_library("start/bolts").join("metric-bolts.ohlb");
    let lib = ohl_structures::bolts::BoltLibrary::load(&shipped).unwrap();
    let with = size_with(&text, &Settings::default(), Some(&lib));
    let without = size_with(&text, &Settings::default(), None);
    for (a, b) in with.groups.iter().zip(&without.groups) {
        assert_eq!((&a.to, &a.bolts), (&b.to, &b.bolts));
        assert!(!a.bolts.is_empty() && a.bolts.iter().all(|x| x.pick.bolt.is_none()));
    }
    assert!(with.over_target.is_empty() && with.fit[1] == 0);
}

/// A larger bolt has its own strength (2026-12-25; before, the old bolt's
/// `ultimate` stayed beside the new grade): written into the file, read
/// again and checked again, the usages are the run's own. A library giving
/// a shear capacity only: the old strength is taken away, said; giving
/// neither: the bolt is not tried, said.
#[test]
fn a_larger_bolt_with_its_own_strength_checked_again() {
    let bolted = "bolts = { diameter = \"16 mm\", count = 2, grade = \"8.8\", \
                  ultimate = \"800 MPa\", shear_capacity = \"10 kN\" }";
    let text = TRUSS
        .replace("\"2 m\"", "\"0.2 m\"")
        .replace("\"4 m\"", "\"0.4 m\"")
        .replace("capacity = \"simple\"", "capacity = \"asce10-97\"")
        .replace("bolts = { diameter = \"16 mm\", count = 2 }", bolted);
    let shipped = ohl_core::files::shipped_library("start/bolts").join("metric-bolts.ohlb");
    let mut lib = ohl_structures::bolts::BoltLibrary::load(&shipped).unwrap();
    lib.bolts.retain(|b| b.grade.as_deref() == Some("5.6"));
    for only_capacity in [false, true] {
        if only_capacity {
            for b in &mut lib.bolts {
                b.ultimate = None;
                b.shear_capacity = Some(ohl_core::units::Force::from_si(40e3));
            }
        }
        let s = size_with(&text, &Settings::default(), Some(&lib));
        let all: Vec<String> = s.groups.iter().map(|g| g.group.name.clone()).collect();
        let applied = sizing::apply(&text, &s, &all).unwrap();
        let t = StructureType::parse(std::path::Path::new("t.ohls"), &applied).unwrap();
        let model = crate::model_of(&t, &applied, None, &library()).unwrap();
        let mut larger = 0;
        for m in &model.members {
            let b = m.design.bolts.unwrap();
            let own = (b.ultimate, b.grade.unwrap().name());
            if b.diameter < 0.0161 {
                assert_eq!(own, (Some(800e6), "8.8".into()));
                continue;
            }
            larger += 1;
            let strength = (!only_capacity).then_some(500e6);
            assert_eq!(own, (strength, "5.6".into()), "{applied}");
        }
        assert!(larger > 0, "{applied}");
        assert!(crate::bolt_strengths::notes(&t, &model, &lib).is_empty());
        let why = (s.groups.iter().flat_map(|g| &g.bolts)).any(|b| {
            b.why
                .contains("the old bolts' ultimate strength is taken away")
        });
        assert_eq!(why, only_capacity, "{:?}", s.groups);
        // Checked again as a file: what the run said.
        let again = size_with(&applied, &Settings::default(), Some(&lib));
        let (said, now) = (s.usage[1].unwrap(), again.usage[0].unwrap());
        assert!((said - now).abs() < 1e-9, "{said} {now}");
    }
    for b in &mut lib.bolts {
        b.shear_capacity = None;
    }
    let s = size_with(&text, &Settings::default(), Some(&lib));
    assert!((s.groups.iter().flat_map(|g| &g.bolts)).all(|b| b.pick.bolt.is_none()));
    assert!(
        (s.notes.iter()).any(|n| n.contains("not tried") && n.contains("neither a shear")),
        "{:?}",
        s.notes
    );
}

/// O49 stage 1c (the decision of 2026-11-27): a proposal per bolt
/// size within a group. The bottom group's AC bolted by 16 mm, CE by 20 mm,
/// both at 10 kN per plane (the ASCE 10-97 plugin): each size its own
/// proposal, more of its own bolts; stage 1b gave none (the sizes differ).
#[test]
fn a_proposal_per_bolt_size_within_a_group() {
    let text = TRUSS
        .replace("capacity = \"simple\"", "capacity = \"asce10-97\"")
        .replace(
            "bolts = { diameter = \"16 mm\", count = 2 }",
            "bolts = { diameter = \"16 mm\", count = 2, shear_capacity = \"10 kN\" }",
        )
        .replacen(
            "design = { bolts = { diameter = \"16 mm\", count = 2, shear_capacity = \"10 kN\" } }",
            "design = { bolts = { diameter = \"20 mm\", count = 2, shear_capacity = \"10 kN\" } }",
            1,
        );
    let s = size(&text, &Settings::default());
    let bottom = s.groups.iter().find(|g| g.group.name == "bottom").unwrap();
    assert_eq!(bottom.bolts.len(), 2, "{:?}", bottom.bolts);
    let by = |d: &str| {
        bottom
            .bolts
            .iter()
            .find(|b| b.from.contains(d))
            .unwrap_or_else(|| panic!("{d}: {:?}", bottom.bolts))
    };
    assert_eq!(by("16 mm").members, vec!["AC".to_owned()]);
    assert_eq!(by("20 mm").members, vec!["CE".to_owned()]);
    assert!(by("16 mm").pick.count >= 6 && by("16 mm").pick.diameter == 0.016);
    assert!(s.over_target.is_empty(), "{:?}", s.over_target);
    // No larger bolt was asked: every joint keeps its sizes.
    assert_eq!(s.joint_sizes.taken_along, 0);
    assert_eq!(s.joint_sizes.mixed[0], s.joint_sizes.mixed[1]);
    let applied = sizing::apply(&text, &s, std::slice::from_ref(&bottom.group.name)).unwrap();
    assert!(applied.contains("diameter = \"20 mm\""), "{applied}");
}

/// O49 stage 1c (the decision of 2026-11-27): the bolts govern and no
/// bolt proposal is possible (the bottom members' ends laid out, their
/// bolts given there): the group keeps its current section, said — not the
/// lightest of equally failing sections (stage 1's "least usage").
#[test]
fn bolts_governing_without_a_proposal_keep_the_section() {
    let mut text = TRUSS
        .replace("capacity = \"simple\"", "capacity = \"asce10-97\"")
        .replace(
            "bolts = { diameter = \"16 mm\", count = 2 }",
            "bolts = { diameter = \"16 mm\", count = 2, shear_capacity = \"1 kN\" }",
        );
    text = text.replacen(
        "kind = \"lattice\"",
        "kind = \"lattice\"\njoint_details = true",
        1,
    );
    for (m, j) in [
        ("AC", "A"),
        ("AC", "C"),
        ("CE", "C"),
        ("CE", "E"),
        ("BD", "B"),
        ("BD", "D"),
        ("CD", "C"),
        ("CD", "D"),
        ("BC", "B"),
        ("BC", "C"),
        ("DE", "D"),
        ("DE", "E"),
    ] {
        text.push_str(&format!(
            "\n[[connection]]\nmember = \"{m}\"\njoint = \"{j}\"\nbolts = {{ count = 2, \
             diameter = \"16 mm\" }}\n"
        ));
    }
    let t = StructureType::parse(std::path::Path::new("t.ohls"), &text).unwrap();
    assert_eq!(t.joint_details_not_applied(), None);
    let s = size(&text, &Settings::default());
    let bottom = s.groups.iter().find(|g| g.group.name == "bottom").unwrap();
    assert_eq!(bottom.basis, sizing::Basis::BoltsKept, "{bottom:?}");
    assert_eq!(bottom.to, bottom.from, "{bottom:?}");
    assert!(
        bottom.why.contains("current section kept"),
        "{}",
        bottom.why
    );
    assert!(bottom.bolts.is_empty());
    assert!(
        bottom
            .bolts_govern
            .as_ref()
            .is_some_and(|w| w.contains("no bolt proposal")),
        "{bottom:?}"
    );
}

/// O49 stage 1c (decided 2026-11-27): one bolt size per joint. AC goes
/// from 16 mm to 20 mm: the 16 mm bolts at its joints go with it, and on
/// through the joints those reach that had 16 mm alone (the whole truss);
/// CD kept (its leg does not take it): its joint C stops it — said, and
/// nothing is taken through C.
#[test]
fn one_bolt_size_per_joint() {
    use crate::sizing_bolts::{BoltPick, JointSizes, same_size, size_key};
    let t = StructureType::parse(std::path::Path::new("t.ohls"), TRUSS).unwrap();
    let model = crate::model_of(&t, TRUSS, None, &library()).unwrap();
    let place = |id: &str| model.members.iter().position(|m| m.id == id).unwrap();
    let joints = JointSizes::of(&model, &t, &Default::default());
    let m20 = BoltPick {
        count: 2,
        diameter: 0.020,
        hole: None,
        shear_capacity: None,
        ultimate: Some(800e6),
        bolt: None,
        grade: None,
    };
    let old = size_key(0.016, None, None);
    let none = vec![None; model.members.len()];
    let (taken, stops) = same_size(
        &model,
        &joints,
        &[place("AC")],
        &old,
        &m20,
        &none,
        &Default::default(),
    );
    let mut ids: Vec<&str> = taken
        .iter()
        .map(|(k, _)| model.members[*k].id.as_str())
        .collect();
    ids.sort();
    assert_eq!(ids, ["BC", "BD", "CD", "CE", "DE"], "{stops:?}");
    assert!(stops.is_empty(), "{stops:?}");
    let frozen: std::collections::HashMap<usize, String> =
        [(place("CD"), "its leg does not take it".to_owned())].into();
    let (taken, stops) = same_size(&model, &joints, &[place("AC")], &old, &m20, &none, &frozen);
    assert!(taken.is_empty(), "{taken:?}");
    assert!(
        stops
            .iter()
            .any(|(j, w)| j == "C" && w.contains("CD keeps its 16 mm")),
        "{stops:?}"
    );
    let (single, mixed) = joints.count(&model, &none);
    assert_eq!((single, mixed.len()), (5, 0));
}

#[test]
fn the_take_back_goes_half_way() {
    // (O49 question 9) The family L40×4 … L100×10 (eight angles, the
    // lightest first); a choice at L40×4 failing where L100×10 solved goes
    // back to L70×7 (index 0 + ⌈7 / 2⌉ = 4), then L90×9 (4 + ⌈3 / 2⌉ = 6),
    // then L100×10 (6 + 1): never lighter than a section it was taken
    // back to, all the way in three steps instead of one.
    let lib = library();
    let list = sizing::family_candidates(&lib, &("equal_angle".into(), Some("s355".into())));
    let ids: Vec<&str> = list.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "L40x4", "L45x4", "L50x5", "L60x6", "L70x7", "L80x8", "L90x9", "L100x10"
        ]
    );
    let step = |a: &str, b: &str| sizing::half_way(Some(&list), a, b);
    assert_eq!(step("L40x4", "L100x10"), "L70x7");
    assert_eq!(step("L70x7", "L100x10"), "L90x9");
    // Next to each other, or a section not in the family: all the way.
    assert_eq!(step("L90x9", "L100x10"), "L100x10");
    assert_eq!(step("T60", "L100x10"), "L100x10");
    assert_eq!(sizing::half_way(None, "L40x4", "L100x10"), "L100x10");
    // The steps in words: one is said already, two and more listed.
    assert_eq!(sizing::steps_words(&[("L40x4".into(), "L70x7".into())]), "");
    assert_eq!(
        sizing::steps_words(&[
            ("L40x4".into(), "L70x7".into()),
            ("L70x7".into(), "L90x9".into())
        ]),
        "; taken back 2 time(s): L40x4 → L70x7, L70x7 → L90x9"
    );
}

#[test]
fn one_grades_thickness_variants_are_one_family() {
    // (O49 question 12) The two thickest angles under a material of their
    // own with a lower yield strength: without a grade two families (6 and
    // 2 sections); both naming the grade "s355": one family of 8 from
    // either id, ordered by mass, each with its own material's strength;
    // the default family is the grade's, its strength the lower one.
    let split = LIBRARY
        .replacen(
            "[[section]]\nid = \"L90x9\"",
            "[[section]]\nid = \"L90x9\"\nmaterial = \"s355-16\"",
            1,
        )
        .replacen(
            "[[section]]\nid = \"L100x10\"",
            "[[section]]\nid = \"L100x10\"\nmaterial = \"s355-16\"",
            1,
        )
        .replacen(
            "\n[[section]]",
            "\n[[material]]\nid = \"s355-16\"\nelasticity = \"210 GPa\"\nshear_modulus = \
             \"81 GPa\"\ndensity = \"7850 kg/m3\"\nyield = \"345 MPa\"\n\n[[section]]",
            1,
        );
    let ids = |lib: &SectionLibrary, m: &str| -> Vec<(String, Option<f64>)> {
        sizing::family_candidates(lib, &("equal_angle".into(), Some(m.into())))
            .into_iter()
            .map(|c| (c.id, c.fy))
            .collect()
    };
    let lib = SectionLibrary::parse(&split).unwrap();
    assert_eq!(ids(&lib, "s355").len(), 6);
    assert_eq!(ids(&lib, "s355-16").len(), 2);
    let base = crate::outline_members::families(&library()).len();
    assert_eq!(crate::outline_members::families(&lib).len(), base + 1);
    let graded = split
        .replacen("version = 1", "version = 3", 1)
        .replacen(
            "ultimate = \"510 MPa\"\n",
            "ultimate = \"510 MPa\"\ngrade = \"s355\"\n",
            1,
        )
        .replacen(
            "yield = \"345 MPa\"\n",
            "yield = \"345 MPa\"\ngrade = \"s355\"\n",
            1,
        );
    let lib = SectionLibrary::parse(&graded).unwrap();
    let one = ids(&lib, "s355");
    assert_eq!(one, ids(&lib, "s355-16"));
    let names: Vec<&str> = one.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "L40x4", "L45x4", "L50x5", "L60x6", "L70x7", "L80x8", "L90x9", "L100x10"
        ]
    );
    assert_eq!(one[5].1, Some(355e6));
    assert_eq!(one[6].1, Some(345e6));
    let families = crate::outline_members::families(&lib);
    assert_eq!(families.len(), base);
    let angles = families
        .iter()
        .find(|f| f.0.shape == "equal_angle")
        .unwrap();
    assert_eq!(angles.1, 8);
    let d = crate::outline_members::default_family(&lib).unwrap();
    assert_eq!(d.material.as_deref(), Some("s355"));
    // A section's own family is its grade's.
    let s = lib.section("L90x9").unwrap();
    assert_eq!(
        sizing::family(&lib, s),
        ("equal_angle".to_owned(), Some("s355".to_owned()))
    );
}

#[test]
fn room_asked_sizes_only_those_groups_from_wider_legs() {
    // (O49 stage 3) Room for a joint at BD: legs of at least 85 mm. Only
    // BD's group "top" is sized, from the angles 90 mm and wider (the
    // lightest passing: L90x9); every other group left as it is, said.
    let s = size(
        TRUSS,
        &Settings {
            room: [("BD".to_owned(), 0.085)].into(),
            ..Settings::default()
        },
    );
    let top = s.groups.iter().find(|g| g.group.name == "top").unwrap();
    assert_eq!((top.from.as_str(), top.to.as_str()), ("L80x8", "L90x9"));
    assert!(!top.over_target && !top.not_sized, "{top:?}");
    for g in s.groups.iter().filter(|g| g.group.name != "top") {
        assert!(g.not_sized && g.from == g.to, "{g:?}");
        assert!(g.why.contains("no room asked"), "{}", g.why);
    }
    // Wider than the family has: the group left as it is, said.
    let s = size(
        TRUSS,
        &Settings {
            room: [("BD".to_owned(), 0.2)].into(),
            ..Settings::default()
        },
    );
    let top = s.groups.iter().find(|g| g.group.name == "top").unwrap();
    assert!(
        top.not_sized && top.why.contains("at least 200 mm"),
        "{top:?}"
    );
    assert_eq!(
        sizing::leg_width(&ohl_sections::Shape::UnequalAngle {
            h: 0.1,
            b: 0.08,
            t: 0.008,
            r: 0.0
        }),
        Some(0.08)
    );
}

/// (O49 question 23) The final choice is one the structure solves with,
/// by default: a choice the loop settled on solves at once (nothing taken
/// back, no note); the rule before (`final_solved` off) gives the same
/// answer where the final run solves.
#[test]
fn the_final_choice_is_one_that_solves() {
    assert!(Settings::default().final_solved);
    let text = TRUSS;
    let on = size(text, &Settings::default());
    let off = size(
        text,
        &Settings {
            final_solved: false,
            ..Settings::default()
        },
    );
    assert_eq!(on.text, off.text);
    assert!(
        !on.notes
            .iter()
            .any(|n| n.starts_with(sizing::FINAL_TAKEN_BACK))
    );
}

/// Two tubes of nearly the same mass, the heavier one the slimmer (80 × 3.2:
/// A 7.72 cm², I 57.0 cm⁴; 60 × 5: 8.64 cm², 32.9 cm⁴), a light one (40 ×
/// 2.5: 2.95 cm²) and the one drawn (80 × 5).
const WIDE_OR_THICK: &str = r#"format = "ohl-sections"
version = 1
name = "Wide or thick tubes (invented)"
default_material = "s355"

[[material]]
id = "s355"
name = "Steel (invented)"
elasticity = "210 GPa"
shear_modulus = "81 GPa"
density = "7850 kg/m3"
yield = "355 MPa"

[[section]]
id = "T40x2.5"
shape = "circular_hollow"
d = "40 mm"
t = "2.5 mm"

[[section]]
id = "T80x3.2"
shape = "circular_hollow"
d = "80 mm"
t = "3.2 mm"

[[section]]
id = "T60x5"
shape = "circular_hollow"
d = "60 mm"
t = "5 mm"

[[section]]
id = "T80x5"
shape = "circular_hollow"
d = "80 mm"
t = "5 mm"
"#;

/// A column of two 1 m pieces, held at its ends only (230 kN), and beside it
/// a joint Q (335 kN down, free only up and down) hung from a tie of 1 m
/// straight up and one of 2 m leaning 1.2 in 1.6. The column and the short
/// tie are one group.
const COLUMN_AND_TIES: &str = r#"format = "ohl-structure"
version = 21
id = "C"
name = "a column and two ties (invented)"
kind = "lattice"

[analysis]
nonlinear = true
self_weight = false
capacity = "simple"

[[node]]
id = "N0"
point = ["0 m", "0 m", "0 m"]
support = ["x", "y", "z", "rz"]

[[node]]
id = "M"
point = ["0 m", "0 m", "1 m"]

[[node]]
id = "T"
point = ["0 m", "0 m", "2 m"]
support = ["x", "y"]

[[node]]
id = "Q"
point = ["3 m", "0 m", "0 m"]
support = ["x", "y"]

[[node]]
id = "S1"
point = ["3 m", "0 m", "1 m"]
support = "pinned"

[[node]]
id = "S2"
point = ["4.2 m", "0 m", "1.6 m"]
support = "pinned"

[[member]]
id = "low"
nodes = ["N0", "M"]
section = "T80x5"
group = "column"
kind = "frame"

[[member]]
id = "high"
nodes = ["M", "T"]
section = "T80x5"
group = "column"
kind = "frame"

[[member]]
id = "short"
nodes = ["Q", "S1"]
section = "T80x5"
group = "column"

[[member]]
id = "long"
nodes = ["Q", "S2"]
section = "T80x5"
group = "tie"
"#;

/// A group the final run took back to the section last solved says that,
/// not "the heavier of the last choices", which it is not (code review
/// 2026-12-24).
///
/// By hand (f_y 355 MPa; a tie's share of Q's load goes by A cos² / L: the
/// short one's A, the long one's 0.32 A):
///
/// - As drawn (both 80 × 5): the short tie has 335 / 1.32 = 253.8 kN and
///   needs 7.15 cm²: 80 × 3.2; the long one (335 − 253.8) / 0.8 =
///   101.5 kN, 2.86 cm²: 40 × 2.5.
/// - With these: 335 · 7.72 / (7.72 + 0.32 · 2.95) = 298.6 kN on the short
///   tie, 8.41 cm²: 60 × 5. Two rounds: not settled, the heavier of the
///   last two taken, 60 × 5 by its area.
/// - The column buckles over its 2 m at π² E I / 4 m²: 295 kN with 80 × 3.2,
///   171 kN with 60 × 5, under its 230 kN. Each piece alone (1 m, four times
///   that) passes its check, so only the final run finds it: the group goes
///   back to 80 × 3.2, whose short tie is then at 298.6 / (7.72 · 35.5) =
///   1.089 of its strength, said as over the target.
#[test]
fn a_group_the_final_run_took_back_says_so() {
    let t = StructureType::parse(std::path::Path::new("c.ohls"), COLUMN_AND_TIES).unwrap();
    let lib = SectionLibrary::parse(WIDE_OR_THICK).unwrap();
    let mut loads = table(335e3);
    loads.rows[0].label = "Q".into();
    loads.rows.extend(table(230e3).rows);
    loads.rows[1].label = "T".into();
    let settings = Settings {
        rounds: sizing::MIN_ROUNDS,
        joint_fit: false,
        ..Settings::default()
    };
    let s = sizing::size(
        &SizingInput {
            structure: &t,
            text: COLUMN_AND_TIES,
            dir: None,
            bolts: None,
            sections: &lib,
            table: &loads,
            recipes: &[],
            cases: &cases(),
            extension: None,
            settings: &settings,
        },
        &ohl_core::budget::Budget::new(),
    )
    .unwrap();
    assert!(
        matches!(s.settled, sizing::Settled::NotSettled(_)),
        "{:?}",
        s.settled
    );
    let by = |n: &str| s.groups.iter().find(|g| g.group.name == n).unwrap();
    let (column, tie) = (by("column"), by("tie"));
    assert_eq!(
        (column.to.as_str(), tie.to.as_str()),
        ("T80x3.2", "T40x2.5"),
        "{:#?}",
        s.groups
    );
    assert_eq!(
        column.why,
        "back to the section last solved: with T60x5 the final run did not solve (the last \
         round's choice was T60x5)"
    );
    assert!(!tie.why.contains("back to"), "{}", tie.why);
    let note = (s.notes.iter())
        .find(|n| n.starts_with(sizing::FINAL_TAKEN_BACK))
        .unwrap();
    assert!(
        note.contains("1 group(s)") && note.contains("(column)"),
        "{note}"
    );
    let usage = column.usage[1].unwrap();
    assert!((usage - 1.089).abs() < 1e-3, "{usage}");
    assert!(column.over_target);
}

/// A member id on several extensions: the sizer on extension B changes B's
/// member, never another extension's (code review 2026-12-20, M4); the
/// body's member is found on any extension; without one, as written (the
/// first).
#[test]
fn the_sizer_edits_the_member_of_its_extension() {
    let text = "[[member]]\nid = \"m1\"\nsection = \"L50x5\"\n\n\
                [[extension]]\nname = \"A\"\n[[extension.member]]\nid = \"e1\"\nsection = \"L60x6\"\n\n\
                [[extension]]\nname = \"B\"\n[[extension.member]]\nid = \"e1\"\nsection = \"L60x6\"\n";
    let section = |doc: &toml_edit::DocumentMut, e: usize| {
        doc["extension"]
            .as_array_of_tables()
            .unwrap()
            .get(e)
            .unwrap()["member"]
            .as_array_of_tables()
            .unwrap()
            .get(0)
            .unwrap()["section"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let mut doc = sizing::structure_doc(text).unwrap();
    sizing::set_section(&mut doc, "e1", "L70x7", Some("B"));
    assert_eq!(section(&doc, 0), "L60x6");
    assert_eq!(section(&doc, 1), "L70x7");
    sizing::set_section(&mut doc, "m1", "L80x8", Some("B"));
    assert_eq!(doc["member"][0]["section"].as_str(), Some("L80x8"));
    let mut doc = sizing::structure_doc(text).unwrap();
    sizing::set_section(&mut doc, "e1", "L70x7", None);
    assert_eq!(section(&doc, 0), "L70x7");
    assert_eq!(section(&doc, 1), "L60x6");
}

/// The legs a placed structure chooses one by one are not sized on: said
/// with the sizer's own result (before, by the creation from an outline
/// only).
#[test]
fn leg_extensions_not_sized_on_are_said() {
    let said = |text: &str| {
        let r = size(text, &Settings::default());
        (r.notes.iter())
            .filter(|n| n.starts_with("NOT ON THE SAFE SIDE: not sized with the legs"))
            .count()
    };
    assert_eq!(said(TRUSS), 0);
    let legs = "\n[[leg_extension]]\nname = \"+1\"\ndz = \"1 m\"\n";
    assert_eq!(said(&format!("{TRUSS}{legs}")), 1);
}
