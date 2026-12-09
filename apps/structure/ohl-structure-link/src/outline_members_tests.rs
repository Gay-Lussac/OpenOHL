// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Level 3 members created from a level 2 outline (O49 stage 2) on an
//! invented plane frame, statically determinate: A (−1, 0, 0) and
//! B (1, 0, 0) pinned, C (−1, 0, 1.5 m) and D (1, 0, 1.5 m) held across the
//! plane; the legs AC and BD, the horizontal CD, the diagonal AD; 20 kN
//! along x and 40 kN down at C, 40 kN down at D. By hand: CD 20 kN in
//! compression; AD (2.5 m, 0.8 along x, 0.6 along z) 25 kN in tension; BD
//! 40 + 15 = 55 kN and AC 40 kN in compression. The core's simple check
//! (tension A f_y, compression the smaller of A f_y and π² E I_v / L²); no
//! bolt library beside it (the joint fit has no bolt to check with).

use ohl_structure_loads::{At, LoadRow, LoadTable, Source};
use ohl_structures::{Detail, LibraryItem, StructureType};

use crate::outline_members::{self as outline, Creation, Input, Role, RoleFrom, Settings};
use crate::sizing_tests::{cases, library};

const HEAD: &str = r#"format = "ohl-structure"
version = 21
id = "O"
name = "outline"
kind = "lattice"

[analysis]
nonlinear = false
self_weight = false
capacity = "simple"

[[node]]
id = "A"
point = ["-1 m", "0 m", "0 m"]
support = "pinned"

[[node]]
id = "B"
point = ["1 m", "0 m", "0 m"]
support = "pinned"

[[node]]
id = "C"
point = ["-1 m", "0 m", "1.5 m"]
support = ["y"]

[[node]]
id = "D"
point = ["1 m", "0 m", "1.5 m"]
support = ["y"]
"#;

/// The outline: `extra` per member id written into its table.
fn outline_text(extra: &[(&str, &str)]) -> String {
    let mut s = HEAD.to_owned();
    for (id, a, b) in [
        ("AC", "A", "C"),
        ("BD", "B", "D"),
        ("CD", "C", "D"),
        ("AD", "A", "D"),
    ] {
        s.push_str(&format!(
            "\n[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\n"
        ));
        for (_, x) in extra.iter().filter(|x| x.0 == id) {
            s.push_str(x);
            s.push('\n');
        }
    }
    s
}

fn row(label: &str, force: [f64; 3]) -> LoadRow {
    LoadRow {
        case: "down".into(),
        load: None,
        at: At::Joint,
        label: label.into(),
        force,
        source: Source::Typed,
        evaluated: None,
        missing: None,
        note: String::new(),
        area: None,
        moment: [0.0; 3],
    }
}

/// 20 kN along x and `down` at C, `down` at D.
fn loads(down: f64) -> LoadTable {
    LoadTable {
        rows: vec![row("C", [20e3, 0.0, down]), row("D", [0.0, 0.0, down])],
    }
}

fn create_with(text: &str, s: &Settings, down: f64) -> Result<Creation, String> {
    let t = StructureType::parse(std::path::Path::new("o.ohls"), text).unwrap();
    let (lib, table, cases) = (library(), loads(down), cases());
    outline::create(
        &Input {
            structure: &t,
            text,
            dir: None,
            sections: &lib,
            table: &table,
            recipes: &[],
            cases: &cases,
            settings: s,
        },
        &ohl_core::budget::Budget::new(),
        &|_| {},
    )
}

fn create(text: &str, s: &Settings) -> Creation {
    create_with(text, s, 40e3).unwrap()
}

fn parsed(text: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("o.ohls"), text).unwrap()
}

/// The group named `name` of `c` with the sizer's change.
fn group<'a>(
    c: &'a Creation,
    name: &str,
) -> (&'a outline::Created, &'a crate::sizing::GroupChange) {
    let k = c
        .groups
        .iter()
        .position(|g| g.name == name)
        .unwrap_or_else(|| panic!("no group {name}: {:?}", c.groups));
    (&c.groups[k], &c.sizing.groups[k])
}

#[test]
fn roles_from_the_class_the_generator_and_the_shape() {
    let t = parsed(&outline_text(&[]));
    let r = outline::roles(&t);
    // AC, BD: steep from a pinned joint; CD lies horizontal; AD neither.
    assert_eq!(
        r,
        vec![
            (Role::Leg, RoleFrom::Shape),
            (Role::Leg, RoleFrom::Shape),
            (Role::Horizontal, RoleFrom::Shape),
            (Role::Diagonal, RoleFrom::Shape),
        ]
    );
    // A class wins over the shape; a generator's leg and redundant groups
    // are read where the member has no class.
    let t = parsed(&outline_text(&[
        ("AC", "design = { class = \"bracing\" }"),
        ("CD", "design = { class = \"redundant\" }"),
        ("AD", "group = \"body-redundant-1\"\nmade_by = \"body\""),
        ("BD", "group = \"body-leg\"\nmade_by = \"body\""),
    ]));
    assert_eq!(
        outline::roles(&t),
        vec![
            (Role::Diagonal, RoleFrom::Class),
            (Role::Leg, RoleFrom::Generator),
            (Role::Redundant, RoleFrom::Class),
            (Role::Redundant, RoleFrom::Generator),
        ]
    );
}

#[test]
fn a_leg_from_the_shape_runs_on_in_line_from_a_foot_only() {
    // A second panel: CE, DF run on in line (legs); a steep member from a
    // joint held across the plane only (no foot) is no leg.
    let mut s = outline_text(&[]);
    s.push_str(
        r#"
[[node]]
id = "E"
point = ["-1 m", "0 m", "3 m"]
support = ["y"]

[[node]]
id = "F"
point = ["1 m", "0 m", "3 m"]
support = ["y"]

[[node]]
id = "G"
point = ["0.2 m", "0 m", "3 m"]
support = ["y"]

[[member]]
id = "CE"
nodes = ["C", "E"]

[[member]]
id = "DF"
nodes = ["D", "F"]

[[member]]
id = "CG"
nodes = ["C", "G"]
"#,
    );
    let t = parsed(&s);
    let r = outline::roles(&t);
    let of = |id: &str| r[t.members.iter().position(|m| m.id == id).unwrap()].0;
    assert_eq!(of("CE"), Role::Leg);
    assert_eq!(of("DF"), Role::Leg);
    // CG: 1.2 m along x over 1.5 m up — 38.7° off the vertical.
    assert_eq!(of("CG"), Role::Diagonal);
    // The groups: the legs' pieces in line and their mirror images one.
    let g = outline::proposed_groups(&t, &r);
    for id in ["AC", "BD", "CE", "DF"] {
        assert_eq!(g[id], "leg-1", "{id}");
    }
    assert_eq!(g["CD"], "horizontal-1");
    assert_eq!(g["AD"], "diagonal-1");
    assert_eq!(g["CG"], "diagonal-2");
}

#[test]
fn a_longest_piece_splices_the_legs() {
    // (O49 question 4) The two-panel frame of the test above: the legs AC +
    // CE and BD + DF run 3 m in line from the feet.
    let mut s = outline_text(&[]);
    s.push_str(
        r#"
[[node]]
id = "E"
point = ["-1 m", "0 m", "3 m"]
support = ["y"]

[[node]]
id = "F"
point = ["1 m", "0 m", "3 m"]
support = ["y"]

[[member]]
id = "CE"
nodes = ["C", "E"]

[[member]]
id = "DF"
nodes = ["D", "F"]
"#,
    );
    let t = parsed(&s);
    let r = outline::roles(&t);
    // 3 m or longer, or none: one group, as before.
    for longest in [None, Some(3.0), Some(12.0)] {
        let (g, sp) = outline::proposed_groups_with(&t, &r, longest);
        for id in ["AC", "BD", "CE", "DF"] {
            assert_eq!(g[id], "leg-1", "{id} {longest:?}");
        }
        assert_eq!(sp.runs, 0);
    }
    // 2 m: each run spliced at C and D, from the foot up — the lower
    // pieces one group with their mirror image, the upper ones another.
    let (g, sp) = outline::proposed_groups_with(&t, &r, Some(2.0));
    assert_eq!(g["AC"], "leg-1");
    assert_eq!(g["BD"], "leg-1");
    assert_eq!(g["CE"], "leg-2");
    assert_eq!(g["DF"], "leg-2");
    assert_eq!((sp.runs, sp.pieces), (2, 4));
    assert!(sp.too_long.is_empty());
    // 1 m: every leg member longer than a piece on its own — a piece
    // each, said.
    let (g, sp) = outline::proposed_groups_with(&t, &r, Some(1.0));
    assert_ne!(g["AC"], g["CE"]);
    assert_eq!(sp.too_long.len(), 4, "{sp:?}");
    // The other roles are not spliced.
    assert_eq!(g["CD"], "horizontal-1");
}

#[test]
fn groups_are_proposed_only_for_members_without_one() {
    let t = parsed(&outline_text(&[
        ("AC", "group = \"leg-1\""),
        ("CD", "section = \"L80x8\""),
    ]));
    let g = outline::proposed_groups(&t, &outline::roles(&t));
    // AC has a group, CD a section: neither is proposed one; BD's name
    // skips the one in use.
    assert_eq!(g.len(), 2, "{g:?}");
    assert_eq!(g["BD"], "leg-2");
    assert_eq!(g["AD"], "diagonal-1");
}

#[test]
fn the_members_are_created_from_the_first_choice_by_hand() {
    let text = outline_text(&[]);
    let c = create(&text, &Settings::default());
    // The first choice, by hand (r_v: L70×7 13.7 mm, L80×8 15.6 mm, L90×9
    // 17.6 mm): the legs 1.5 m at L_k/r ≤ 100 need r ≥ 15 mm — L80×8; the
    // horizontal 2 m at 150 needs 13.3 mm — L70×7; the diagonal 2.5 m at
    // 150 needs 16.7 mm — L90×9. Half of A·f_y and of each Euler load
    // (the L80×8 on 1.5 m: 276 kN; the L70×7 on 2 m: 92 kN) is above
    // every force.
    let (leg, leg_x) = group(&c, "leg-1");
    assert_eq!(
        (leg.role, leg.role_from, leg.proposed),
        (Role::Leg, RoleFrom::Shape, true)
    );
    assert_eq!(leg.bare, ["AC", "BD"]);
    assert_eq!(leg.first, "L80x8");
    assert!((leg.longest - 1.5).abs() < 1e-9);
    assert_eq!(group(&c, "horizontal-1").0.first, "L70x7");
    assert_eq!(group(&c, "diagonal-1").0.first, "L90x9");
    // The final choice, the simple check by hand: the legs' 55 kN on
    // 1.5 m — π² E I_v / L² of the L50×5 is 41.9 kN, of the L60×6 87 kN;
    // the horizontal's 20 kN on 2 m — L45×4 14 kN, L50×5 23.5 kN; the
    // diagonal's 25 kN in tension — the L40×4's A f_y is 109 kN.
    assert_eq!(leg_x.to, "L60x6");
    assert_eq!(group(&c, "horizontal-1").1.to, "L50x5");
    assert_eq!(group(&c, "diagonal-1").1.to, "L40x4");
    assert!(c.sizing.over_target.is_empty());
    assert!(c.groups.iter().all(|g| g.takeable), "{:?}", c.groups);
    assert_eq!(c.left_bare(), 0);
    // Said: the starting rule is the program's own, the simple check and
    // the roles from the shape are not on the safe side.
    assert!(c.notes[0].contains("program's own starting rule"));
    assert!(
        c.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE") && n.contains("redundant"))
    );
    assert!(
        c.sizing
            .notes
            .iter()
            .any(|n| n == crate::sizing::SIMPLE_NOTE)
    );
    // Apply: every member its section, its proposed group and its class;
    // the structure is level 3. Nothing but those three fields per member.
    let new = outline::apply(&text, &c, &c.takeable()).unwrap();
    let t = parsed(&new);
    assert_eq!(t.detail(), Detail::Design);
    let of = |id: &str| t.members.iter().find(|m| m.id == id).unwrap();
    assert_eq!(of("AC").section.as_deref(), Some("L60x6"));
    assert_eq!(of("BD").group.as_deref(), Some("leg-1"));
    let class = |id: &str| {
        of(id)
            .design
            .as_ref()
            .and_then(|d| d.get("class"))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
    };
    assert_eq!(class("AC").as_deref(), Some("leg"));
    assert_eq!(class("CD").as_deref(), Some("bracing"));
    // Only the ticked groups: the others stay outline members (level 2).
    let part = outline::apply(&text, &c, &["leg-1".to_owned()]).unwrap();
    let t = parsed(&part);
    assert_eq!(t.detail(), Detail::Outline);
    assert!(
        t.members
            .iter()
            .all(|m| m.section.is_some() == (m.group.as_deref() == Some("leg-1")))
    );
    // Deterministic: the same outline, the same proposal.
    let again = create(&text, &Settings::default());
    assert_eq!(again.sizing.text, c.sizing.text);
}

#[test]
fn the_first_choice_takes_the_forces() {
    // A tenth of A·f_y: the legs' 55 kN need A ≥ 55 / 35.5 = 15.5 cm² —
    // the L90×9 (15.5 cm² by its legs, a little more with its root) or the
    // next; the final choice does not depend on the start (a determinate
    // frame).
    let text = outline_text(&[]);
    let s = Settings {
        start_stress: 0.1,
        ..Settings::default()
    };
    let c = create(&text, &s);
    let lib = library();
    let (leg, leg_x) = group(&c, "leg-1");
    let area = |id: &str| lib.section(id).unwrap().properties().area;
    assert!(area(&leg.first) * 355e6 * 0.1 >= 55e3, "{}", leg.first);
    assert!(area("L80x8") * 355e6 * 0.1 < 55e3);
    assert_ne!(leg.first, "L80x8");
    assert!(leg.first_why.contains("10 % of A·f_y"), "{}", leg.first_why);
    assert_eq!(leg_x.to, "L60x6");
    // A starting slenderness no section reaches: the heaviest, said.
    let s = Settings {
        start_slenderness: [20.0, 150.0, 150.0, 200.0],
        ..Settings::default()
    };
    let c = create(&text, &s);
    let (leg, leg_x) = group(&c, "leg-1");
    assert_eq!(leg.first, "L100x10");
    assert!(leg.first_why.contains("heaviest"), "{}", leg.first_why);
    assert_eq!(leg_x.to, "L60x6");
}

#[test]
fn a_group_no_section_passes_stays_an_outline_member() {
    // 4 000 kN down: no angle of the library carries the legs.
    let text = outline_text(&[]);
    let c = create_with(&text, &Settings::default(), 4000e3).unwrap();
    let (leg, _) = group(&c, "leg-1");
    assert!(!leg.takeable);
    assert!(
        leg.said
            .as_deref()
            .unwrap()
            .contains("stay outline members"),
        "{:?}",
        leg.said
    );
    assert_eq!(c.left_bare(), 2);
    assert!(c.notes.iter().any(|n| n.contains("not created")));
    // Apply with every group named: the legs are not written, level 2.
    let all: Vec<String> = c.groups.iter().map(|g| g.name.clone()).collect();
    let t = parsed(&outline::apply(&text, &c, &all).unwrap());
    assert_eq!(t.detail(), Detail::Outline);
    assert!(
        t.members
            .iter()
            .filter(|m| ["AC", "BD"].contains(&m.id.as_str()))
            .all(|m| m.section.is_none() && m.group.is_none())
    );
}

#[test]
fn a_section_given_by_hand_is_kept_unless_asked() {
    let text = outline_text(&[("CD", "section = \"L80x8\"")]);
    let c = create(&text, &Settings::default());
    let (cd, cd_x) = group(&c, "CD");
    assert!(!cd.takeable && cd.bare.is_empty());
    assert_eq!((cd_x.from.as_str(), cd_x.to.as_str()), ("L80x8", "L80x8"));
    assert!(cd.said.as_deref().unwrap().contains("given by hand"));
    let new = outline::apply(&text, &c, &c.takeable()).unwrap();
    assert!(new.contains("section = \"L80x8\""));
    // Asked: sized as the member sizer does, from its own section.
    let s = Settings {
        replace: vec!["CD".into()],
        ..Settings::default()
    };
    let c = create(&text, &s);
    let (cd, cd_x) = group(&c, "CD");
    assert!(cd.takeable);
    assert_eq!(cd_x.to, "L50x5");
    let t = parsed(&outline::apply(&text, &c, &c.takeable()).unwrap());
    assert_eq!(
        t.members
            .iter()
            .find(|m| m.id == "CD")
            .unwrap()
            .section
            .as_deref(),
        Some("L50x5")
    );
}

#[test]
fn bare_members_of_a_group_with_a_section_take_it() {
    let text = outline_text(&[
        ("AC", "group = \"legs\"\nsection = \"L90x9\""),
        ("BD", "group = \"legs\""),
    ]);
    let c = create(&text, &Settings::default());
    let (legs, x) = group(&c, "legs");
    assert_eq!(legs.bare, ["BD"]);
    assert!(legs.takeable && !legs.proposed);
    assert_eq!((x.from.as_str(), x.to.as_str()), ("L90x9", "L90x9"));
    assert!(
        legs.said
            .as_deref()
            .unwrap()
            .contains("group's own section")
    );
    let t = parsed(&outline::apply(&text, &c, &c.takeable()).unwrap());
    assert_eq!(t.detail(), Detail::Design);
    assert_eq!(
        t.members
            .iter()
            .find(|m| m.id == "BD")
            .unwrap()
            .section
            .as_deref(),
        Some("L90x9")
    );
}

#[test]
fn without_proposed_groups_each_member_is_sized_alone() {
    let text = outline_text(&[]);
    let s = Settings {
        propose_groups: false,
        ..Settings::default()
    };
    let c = create(&text, &s);
    assert!(c.proposed.is_empty());
    // AC's 40 kN: the L50×5's 41.9 kN is enough; BD's 55 kN: the L60×6.
    assert_eq!(group(&c, "AC").1.to, "L50x5");
    assert_eq!(group(&c, "BD").1.to, "L60x6");
    let new = outline::apply(&text, &c, &c.takeable()).unwrap();
    assert!(!new.contains("group ="), "{new}");
    assert!(c.groups_effect.contains("no group proposed"));
}

#[test]
fn a_family_per_role() {
    // The diagonal as a tube: the library's only one.
    let text = outline_text(&[]);
    let mut s = Settings::default();
    s.families[Role::Diagonal.place()] = Some(outline::Family {
        shape: "circular_hollow".into(),
        material: Some("s355".into()),
    });
    let c = create(&text, &s);
    assert_eq!(group(&c, "diagonal-1").1.to, "T60");
    assert_eq!(group(&c, "leg-1").1.to, "L60x6");
    assert!(
        c.families_effect
            .contains("diagonals: circular_hollow · s355 (1 section(s))")
    );
    // A family the library does not have: refused, said.
    s.families[Role::Leg.place()] = Some(outline::Family {
        shape: "channel".into(),
        material: Some("s355".into()),
    });
    let e = create_with(&text, &s, 40e3).unwrap_err();
    assert!(e.contains("no section of channel · s355"), "{e}");
    // The default family: the equal angles of the library's steel.
    assert_eq!(
        outline::default_family(&library()).unwrap().words(),
        "equal_angle · s355"
    );
}

/// (O49 question 11) The detailing practice's longest piece and steel per
/// class are taken where the settings give none; the settings win.
#[test]
fn the_detailing_practice_gives_the_longest_piece_and_the_steel() {
    let text = outline_text(&[]).replace("version = 21", "version = 38")
        + "\n[layout_practice]\nformat = \"ohl-layout-practice\"\nversion = 5\n\
           [layout_practice.sizing]\nlongest_piece = \"1 m\"\n\
           [layout_practice.classes.bracing]\nsteel = \"s355\"\n";
    let c = create(&text, &Settings::default());
    assert!(
        c.groups_effect
            .contains("legs spliced by the longest piece 1.00 m")
            && c.groups_effect
                .contains("(the longest piece the detailing practice's)"),
        "{}",
        c.groups_effect
    );
    // The bracing's steel the practice's (said), the legs' the default.
    let f = &c.families_effect;
    let legs = &f[..f.find(')').unwrap()];
    assert!(
        legs.starts_with("legs: ")
            && !legs.contains("practice")
            && f.contains("the detailing practice's steel"),
        "{f}"
    );
    // A steel the library does not have: refused, said with the family.
    let none = text.replace("steel = \"s355\"", "steel = \"s999\"");
    let e = create_with(&none, &Settings::default(), 40e3).unwrap_err();
    assert!(e.contains("no section of equal_angle · s999"), "{e}");
    // The settings win: a family per role and a longest piece of their own.
    let mut s = Settings {
        longest_piece: Some(12.0),
        ..Settings::default()
    };
    for r in [Role::Diagonal, Role::Horizontal] {
        s.families[r.place()] = outline::default_family(&library());
    }
    let c = create(&none, &s);
    assert!(!c.groups_effect.contains("practice"), "{}", c.groups_effect);
    assert!(
        !c.families_effect.contains("practice"),
        "{}",
        c.families_effect
    );
}

#[test]
fn what_cannot_be_created_is_refused_in_words() {
    let s = Settings::default();
    let all = outline_text(&[
        ("AC", "section = \"L80x8\""),
        ("BD", "section = \"L80x8\""),
        ("CD", "section = \"L80x8\""),
        ("AD", "section = \"L80x8\""),
    ]);
    let e = create_with(&all, &s, 40e3).unwrap_err();
    assert!(e.contains("every member has a section"), "{e}");
    let free = outline_text(&[]).replace("support = \"pinned\"\n", "");
    let free = free.replace("support = [\"y\"]\n", "");
    let e = create_with(&free, &s, 40e3).unwrap_err();
    assert!(e.contains("no supported joint"), "{e}");
    let cable = outline_text(&[("AD", "kind = \"cable\"")]);
    let e = create_with(&cable, &s, 40e3).unwrap_err();
    assert!(e.contains("cables or not design-checked (AD)"), "{e}");
}

/// The first choice's buckling length runs along the member's line
/// between the points held in two directions: a column of two pieces of
/// 1 m whose middle joint is held along x only (one horizontal member)
/// buckles over 2 m; held along x and y (two members) over 1 m. (The
/// first value is the piece's own length.)
#[test]
fn the_buckling_length_runs_between_points_held_in_two_directions() {
    let column = |with_y: bool| {
        let mut s = String::from(
            r#"format = "ohl-structure"
version = 21
id = "C"
name = "column"
kind = "lattice"

[[node]]
id = "A"
point = ["0 m", "0 m", "0 m"]
support = "pinned"

[[node]]
id = "M"
point = ["0 m", "0 m", "1 m"]

[[node]]
id = "B"
point = ["0 m", "0 m", "2 m"]
support = ["x", "y"]

[[node]]
id = "X"
point = ["1 m", "0 m", "1 m"]
support = "pinned"

[[node]]
id = "Y"
point = ["0 m", "1 m", "1 m"]
support = "pinned"

[[member]]
id = "AM"
nodes = ["A", "M"]
section = "L80x8"

[[member]]
id = "MB"
nodes = ["M", "B"]
section = "L80x8"

[[member]]
id = "MX"
nodes = ["M", "X"]
section = "L80x8"
"#,
        );
        if with_y {
            s.push_str("\n[[member]]\nid = \"MY\"\nnodes = [\"M\", \"Y\"]\nsection = \"L80x8\"\n");
        }
        s
    };
    for (with_y, euler) in [(false, 2.0), (true, 1.0)] {
        let text = column(with_y);
        let t = parsed(&text);
        let model = crate::model_of(&t, &text, None, &library()).unwrap();
        let l = outline::buckling_lengths(&t, &model);
        for piece in l.iter().take(2) {
            assert!((piece[0] - 1.0).abs() < 1e-9, "{l:?}");
            assert!((piece[1] - euler).abs() < 1e-9, "{with_y}: {l:?}");
        }
    }
}

/// (O49 question 19) Where the first choice does not solve, the groups of
/// the members the solver names and of those meeting at the joints the
/// mode moves most start heavier at once (each member once); then those
/// around alone. The rule before (`heavier_named_only`): the named ones,
/// then those around.
#[test]
fn the_groups_at_the_joints_the_mode_moves_most_start_heavier_at_once() {
    let v = |x: &[&str]| x.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let named = v(&["D1", "D2"]);
    let around = v(&["D2", "L1", "H1"]);
    let [first, then] = outline::heavier_asked(&named, &around, false);
    assert_eq!(first, v(&["D1", "D2", "L1", "H1"]));
    assert_eq!(then, around);
    let [first, then] = outline::heavier_asked(&named, &around, true);
    assert_eq!(first, named);
    assert_eq!(then, around);
    assert!(!Settings::default().heavier_named_only);
}

/// (O49 question 25) A joint the mode moves most is named with the members
/// holding it and, where they all lie in one plane, that plane; the mode
/// returning to such a joint after its groups started heavier refuses at
/// once (with `heavier_every_try` the tries go on, the rule before).
#[test]
fn a_mode_returning_to_a_joint_held_in_one_plane_is_refused_at_once() {
    let s = "section = \"L80x8\"";
    let text = outline_text(&[("AC", s), ("BD", s), ("CD", s), ("AD", s)]);
    let t = parsed(&text);
    let lib = library();
    let model = crate::model_of(&t, &text, None, &lib).unwrap();
    let held = crate::sizing::held_of(&model, &["D".to_owned()]);
    assert_eq!(held.len(), 1);
    let mut by = held[0].members.clone();
    by.sort();
    assert_eq!(by, ["AD", "BD", "CD"]);
    assert_eq!(
        held[0].plane.as_deref(),
        Some("in the vertical plane y = 0.00 m")
    );
    assert!(held[0].words().starts_with("D (held by "));
    assert!(
        held[0]
            .words()
            .ends_with("all in the vertical plane y = 0.00 m)")
    );
    // Not named before: the tries go on.
    let mut before = std::collections::BTreeMap::new();
    assert!(outline::returning(&held, &before).is_none());
    // Named before: refused at once, with the other joints held so.
    before.insert("D".to_owned(), held[0].clone());
    let mut other = held[0].clone();
    other.joint = "C".into();
    before.insert("C".to_owned(), other);
    let back = outline::returning(&held, &before).unwrap();
    assert_eq!(
        back.iter().map(|h| h.joint.as_str()).collect::<Vec<_>>(),
        ["D", "C"]
    );
    // A joint held out of every plane: the tries go on.
    let mut spread = held.clone();
    spread[0].plane = None;
    assert!(outline::returning(&spread, &before).is_none());
    assert!(!Settings::default().heavier_every_try);
}
