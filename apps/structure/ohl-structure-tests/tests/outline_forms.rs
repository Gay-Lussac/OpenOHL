// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Create the members from the outline (O49 stage 2) on outlines written
//! as a program writes them (made from scanned towers, 2026-12-18): joints
//! and members written inline (`member = [{…}]`) read as the tables
//! (`[[member]]`) do; the members of height extensions are created with
//! the structure standing on each, and the body is sized on each. An
//! invented two-panel square tower, 6 m high.

use std::path::{Path, PathBuf};

use ohl_sections::SectionLibrary;
use ohl_structure_link::outline_members as outline;
use ohl_structures::{LibraryItem, StructureType};
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// A small library of equal angles (invented values of the usual sizes).
const SECTIONS: &str = r#"format = "ohl-sections"
version = 1
name = "Angles"
default_material = "s355"
[[material]]
id = "s355"
name = "S355"
elasticity = "210 GPa"
shear_modulus = "81 GPa"
density = "7850 kg/m3"
yield = "355 MPa"
ultimate = "490 MPa"
"#;

/// The library: [`SECTIONS`] with angles from 45 × 5 to 200 × 20.
fn library() -> SectionLibrary {
    library_up_to(200)
}

/// [`library`] with the angles up to `largest` mm only.
fn library_up_to(largest: u32) -> SectionLibrary {
    let mut text = SECTIONS.to_owned();
    for (h, t, r) in [
        (45, 5, 6),
        (50, 5, 6),
        (60, 6, 6),
        (70, 7, 6),
        (80, 8, 7),
        (90, 9, 8),
        (100, 10, 9),
        (120, 10, 10),
        (120, 12, 10),
        (150, 12, 13),
        (150, 15, 13),
        (180, 16, 16),
        (200, 20, 18),
    ]
    .into_iter()
    .filter(|(h, ..)| *h <= largest)
    {
        text.push_str(&format!(
            "[[section]]\nid = \"L{h}x{t}\"\nshape = \"equal_angle\"\nh = \"{h} mm\"\n\
             t = \"{t} mm\"\nr = \"{r} mm\"\n"
        ));
    }
    SectionLibrary::parse(&text).unwrap()
}

/// The tower's joints: four at each level (z, half width), m.
const LEVELS: [(&str, f64, f64); 3] = [("A", 0.0, 1.0), ("B", 3.0, 0.8), ("C", 6.0, 0.6)];

/// The corners' signs (x, y), in order round the tower.
const CORNERS: [(f64, f64); 4] = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];

/// The joints as (id, [x, y, z], supported).
fn joints() -> Vec<(String, [f64; 3], bool)> {
    let mut out = Vec::new();
    for (level, z, w) in LEVELS {
        for (k, (sx, sy)) in CORNERS.iter().enumerate() {
            out.push((format!("{level}{k}"), [sx * w, sy * w, z], z == 0.0));
        }
    }
    out
}

/// The members of a panel from joints `low` to `high`: a leg, two
/// crossing diagonals and the horizontal at the top on each face, as
/// (id, [a, b], group).
fn panel(tag: &str, low: &str, high: &str) -> Vec<(String, [String; 2], &'static str)> {
    let mut out = Vec::new();
    for k in 0..4 {
        let n = (k + 1) % 4;
        let (l0, l1, h0, h1) = (
            format!("{low}{k}"),
            format!("{low}{n}"),
            format!("{high}{k}"),
            format!("{high}{n}"),
        );
        out.push((format!("{tag}leg{k}"), [l0.clone(), h0.clone()], "leg"));
        out.push((format!("{tag}d{k}"), [l0.clone(), h1.clone()], "diagonal"));
        out.push((format!("{tag}e{k}"), [l1, h0.clone()], "diagonal"));
        out.push((format!("{tag}h{k}"), [h0, h1], "horizontal"));
    }
    out
}

/// The point, the load case and the header of the tower.
const HEAD: &str = "format = \"ohl-structure\"\nversion = 8\nid = \"small\"\nname = \"small\"\n\
                    kind = \"lattice\"\nheight = \"6 m\"\n";

const LOADS: &str = "[[point]]\nlabel = \"top\"\nnode = \"C0\"\n\
                     [[load_case]]\nname = \"down and across\"\n\
                     [[load_case.load]]\nvalue = \"-20 kN\"\ndirection = \"z\"\npoints = [\"top\"]\n\
                     [[load_case.load]]\nvalue = \"10 kN\"\ndirection = \"x\"\npoints = [\"top\"]\n";

fn point_text(p: [f64; 3]) -> String {
    format!("[\"{} m\", \"{} m\", \"{} m\"]", p[0], p[1], p[2])
}

/// The outline (no member has a section): its joints and members written
/// inline (`node = [{…}]`, `member = [{…}]`) or one table each.
fn outline_text(inline: bool) -> String {
    let members: Vec<_> = panel("p", "A", "B")
        .into_iter()
        .chain(panel("q", "B", "C"))
        .collect();
    let mut s = HEAD.to_owned();
    if inline {
        let nodes: Vec<String> = joints()
            .iter()
            .map(|(id, p, sup)| {
                format!(
                    "{{id = \"{id}\", point = {}{}}}",
                    point_text(*p),
                    if *sup { ", support = \"pinned\"" } else { "" }
                )
            })
            .collect();
        s.push_str(&format!("node = [{}]\n", nodes.join(", ")));
        let ms: Vec<String> = members
            .iter()
            .map(|(id, [a, b], g)| {
                format!("{{id = \"{id}\", nodes = [\"{a}\", \"{b}\"], group = \"{g}\"}}")
            })
            .collect();
        s.push_str(&format!("member = [{}]\n", ms.join(", ")));
        s.push_str(LOADS);
    } else {
        s.push_str(LOADS);
        for (id, p, sup) in joints() {
            s.push_str(&format!(
                "[[node]]\nid = \"{id}\"\npoint = {}\n{}",
                point_text(p),
                if sup { "support = \"pinned\"\n" } else { "" }
            ));
        }
        for (id, [a, b], g) in &members {
            s.push_str(&format!(
                "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\ngroup = \"{g}\"\n"
            ));
        }
    }
    s
}

/// A folder where the bundled plugin is found, with the repository's
/// example bolts (invented) beside the structure.
fn dir() -> PathBuf {
    let d = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
        "ohl-outline-forms-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(d.join("Bolts")).unwrap();
    std::fs::write(
        d.join("Bolts/example-bolts.ohlb"),
        include_str!("../../../../libraries/bolts/example-bolts.ohlb"),
    )
    .unwrap();
    d
}

/// Create the members from the outline `text`.
fn created(text: &str, lib: &SectionLibrary, d: &Path) -> Result<outline::Creation, String> {
    created_with(text, lib, d, &outline::Settings::default())
}

/// [`created`] with the settings `settings`.
fn created_with(
    text: &str,
    lib: &SectionLibrary,
    d: &Path,
    settings: &outline::Settings,
) -> Result<outline::Creation, String> {
    let t = StructureType::parse(Path::new("t.ohls"), text).map_err(|e| e.message)?;
    let (table, recipes) = ohl_structure_export::own_load_table(text, lib)?;
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    outline::create(
        &outline::Input {
            structure: &t,
            text,
            dir: Some(d),
            sections: lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            settings,
        },
        &ohl_core::budget::Budget::new(),
        &|_| {},
    )
}

/// Per group its first and final section.
fn choices(c: &outline::Creation) -> Vec<(String, String, String)> {
    c.groups
        .iter()
        .zip(&c.sizing.groups)
        .map(|(g, x)| (g.name.clone(), g.first.clone(), x.to.clone()))
        .collect()
}

/// Joints and members written inline are created as written one table
/// each (before: "missing field `section`" — the members' sections were
/// written into `[[member]]` tables only, so none was found).
#[test]
fn members_written_inline_are_created_as_tables_are() {
    let lib = library();
    let d = dir();
    let inline = outline_text(true);
    let tables = outline_text(false);
    assert!(inline.contains("member = [{"));
    let a = created(&inline, &lib, &d).unwrap();
    let b = created(&tables, &lib, &d).unwrap();
    assert_eq!(a.groups.iter().map(|g| g.bare.len()).sum::<usize>(), 32);
    assert_eq!(a.left_bare(), 0);
    assert_eq!(choices(&a), choices(&b));
    assert_eq!(a.sizing.mass, b.sizing.mass);
    // Applied: every member has its section, the file now one table each.
    let applied = outline::apply(&inline, &a, &a.takeable()).unwrap();
    assert!(applied.contains("[[member]]") && !applied.contains("member = [{"));
    let t = StructureType::parse(Path::new("t.ohls"), &applied).unwrap();
    assert_eq!(t.detail(), ohl_structures::Detail::Design);
    assert!(t.members.iter().all(|m| m.section.is_some()));
    assert_eq!(t.members.len(), 32);
    assert_eq!(t.nodes.len(), 12);
}

/// The editor reads inline joints and members as one table each (the
/// file shows the change not saved yet); the text as given otherwise.
#[test]
fn the_editor_reads_inline_members_as_tables() {
    let inline = outline_text(true);
    let f = ohl_structure_edit::StructureFile::parse(&inline, None).unwrap();
    let text = f.text();
    assert!(
        text.contains("[[node]]") && text.contains("[[member]]"),
        "{text}"
    );
    assert_eq!(f.structure().members.len(), 32);
    let tables = outline_text(false);
    assert_eq!(ohl_structure_edit::edits::in_tables_form(&tables), tables);
    // A value that is not a table: left for the reading to refuse.
    let odd = format!("{HEAD}member = [1, 2]\n");
    assert_eq!(ohl_structure_edit::edits::in_tables_form(&odd), odd);
}

/// An extension `name` with a piece `dz` deep whose feet stand at half
/// width `w`: a leg from each foot to the body's foot above it, two
/// diagonals on each face and the horizontal between the body's feet (as
/// a program writes the piece of a scanned tower), the same ids on every
/// extension (an id is one member on the body and on each extension).
fn extension_text(name: &str, dz: f64, w: f64) -> String {
    let mut s = format!("[[extension]]\nname = \"{name}\"\ndz = \"{dz} m\"\n");
    for (k, (sx, sy)) in CORNERS.iter().enumerate() {
        s.push_str(&format!(
            "[[extension.node]]\nid = \"X{k}\"\npoint = {}\nsupport = \"pinned\"\n",
            point_text([sx * w, sy * w, -dz])
        ));
    }
    for k in 0..4 {
        let n = (k + 1) % 4;
        for (id, a, b, g) in [
            (format!("xleg{k}"), format!("X{k}"), format!("A{k}"), "leg"),
            (
                format!("xd{k}"),
                format!("X{k}"),
                format!("A{n}"),
                "diagonal",
            ),
            (
                format!("xe{k}"),
                format!("X{n}"),
                format!("A{k}"),
                "diagonal",
            ),
            (
                format!("xh{k}"),
                format!("A{k}"),
                format!("A{n}"),
                "horizontal",
            ),
        ] {
            s.push_str(&format!(
                "[[extension.member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\n\
                 group = \"{g}\"\n"
            ));
        }
    }
    s
}

/// Every member's usage in a full run of `text` on `extension` (none: as
/// written), by member id.
fn usages(
    text: &str,
    lib: &SectionLibrary,
    d: &Path,
    extension: Option<&str>,
) -> Vec<(String, Option<f64>)> {
    let t = StructureType::parse(Path::new("t.ohls"), text).unwrap();
    let (table, recipes) = ohl_structure_export::own_load_table(text, lib).unwrap();
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    let run = ohl_structure_link::analyse_structure(
        &ohl_structure_link::RunInput {
            structure: &t,
            text,
            dir: Some(d),
            sections: lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension,
            bolts: None,
            feet: None,
            legs: None,
        },
        &ohl_structures_fe::default_budget(),
    )
    .unwrap();
    let mut out = Vec::new();
    for c in &run.cases {
        let Some(Ok(r)) = &c.fe else {
            panic!("{}: not solved", c.name);
        };
        out.extend(r.members.iter().map(|m| (m.id.clone(), m.usage)));
    }
    out
}

/// The mass per metre of section `id`, kg/m.
fn mass(lib: &SectionLibrary, id: &str) -> f64 {
    let s = lib.section(id).unwrap();
    s.properties().area * lib.material_of(s).unwrap().density
}

/// The members of a height extension are created as the body's, with the
/// structure standing on it, and the body is sized on it too (before:
/// left to give by hand, the body sized as written only, said NOT ON THE
/// SAFE SIDE).
#[test]
fn an_extensions_members_are_created_on_it() {
    let lib = library();
    let d = dir();
    let body = outline_text(false);
    let text = format!("{body}{}", extension_text("+3", 3.0, 1.2));
    let c = created(&text, &lib, &d).unwrap();
    let bare: usize = c.groups.iter().map(|g| g.bare.len()).sum();
    assert_eq!(bare, 48, "{:#?}", c.groups);
    assert_eq!(c.left_bare(), 0);
    assert!(
        c.groups
            .iter()
            .any(|g| g.extension.as_deref() == Some("+3") && g.name.ends_with("· extension +3"))
    );
    let all_notes: Vec<&String> = c.notes.iter().chain(&c.sizing.notes).collect();
    assert!(
        !all_notes
            .iter()
            .any(|n| n.starts_with(ohl_structure_link::sizing::NOT_ON_EXTENSIONS)),
        "{all_notes:#?}"
    );
    assert!(
        all_notes
            .iter()
            .any(|n| n.starts_with("created on every form")),
        "{all_notes:#?}"
    );
    assert!(
        c.sizing.over_target.is_empty(),
        "{:?}",
        c.sizing.over_target
    );
    // Applied: every member, the extension's too, has its section and
    // class; the body's groups and the extension's members of one group
    // one section.
    let applied = outline::apply(&text, &c, &c.takeable()).unwrap();
    let t = StructureType::parse(Path::new("t.ohls"), &applied).unwrap();
    let e = t.extension("+3").unwrap();
    assert!(
        t.members
            .iter()
            .chain(&e.members)
            .all(|m| m.section.is_some())
    );
    assert!(
        t.members
            .iter()
            .chain(&e.members)
            .all(|m| m.design.is_some())
    );
    for g in ["leg", "diagonal", "horizontal"] {
        let secs: std::collections::BTreeSet<&str> = t
            .members
            .iter()
            .chain(&e.members)
            .filter(|m| m.group.as_deref() == Some(g))
            .filter_map(|m| m.section.as_deref())
            .collect();
        assert_eq!(secs.len(), 1, "group {g}: {secs:?}");
    }
    assert_eq!(outline::bare_members(&t), 0);
    // Every member passes as written and on the extension.
    for form in [None, Some("+3")] {
        for (id, u) in usages(&applied, &lib, &d, form) {
            assert!(u.is_some_and(|u| u <= 1.0), "{form:?} {id}: {u:?}");
        }
    }
    // The body no lighter than created as written alone.
    let alone = created(&body, &lib, &d).unwrap();
    for (x, g) in alone.sizing.groups.iter().zip(&alone.groups) {
        let k = c.groups.iter().position(|h| h.name == g.name).unwrap();
        let to = &c.sizing.groups[k].to;
        assert!(
            mass(&lib, to) >= mass(&lib, &x.to) - 1e-9,
            "{}: {to} < {}",
            g.name,
            x.to
        );
    }
}

/// Several extensions (the same member ids on each) and one making a leg
/// longer only: each extension's own members written into its own tables,
/// the body sized on every one.
#[test]
fn each_extension_is_created_on_its_own() {
    let lib = library();
    let d = dir();
    let text = format!(
        "{}{}{}[[extension]]\nname = \"A longer\"\ndz = \"0 m\"\n\
         [[extension.leg]]\nleg = \"A\"\ndz = \"0.5 m\"\n",
        outline_text(true),
        extension_text("+2", 2.0, 1.15),
        extension_text("+4", 4.0, 1.3)
    );
    let c = created(&text, &lib, &d).unwrap();
    assert_eq!(c.left_bare(), 0);
    let bare: usize = c.groups.iter().map(|g| g.bare.len()).sum();
    assert_eq!(bare, 32 + 16 + 16, "{:#?}", c.groups);
    assert!(
        c.notes
            .iter()
            .any(|n| n.starts_with("created on every form") && n.contains("+2, +4, A longer")),
        "{:#?}",
        c.notes
    );
    let applied = outline::apply(&text, &c, &c.takeable()).unwrap();
    let t = StructureType::parse(Path::new("t.ohls"), &applied).unwrap();
    assert_eq!(outline::bare_members(&t), 0);
    for form in [None, Some("+2"), Some("+4"), Some("A longer")] {
        for (id, u) in usages(&applied, &lib, &d, form) {
            assert!(u.is_some_and(|u| u <= 1.0), "{form:?} {id}: {u:?}");
        }
    }
}

/// Only the extension's members without a section: the body given by hand
/// is kept, the extension's members created on it.
#[test]
fn an_extension_alone_is_created_on_the_body_given() {
    let lib = library();
    let d = dir();
    let body = outline_text(false);
    let all = created(&body, &lib, &d).unwrap();
    let given_text = outline::apply(&body, &all, &all.takeable()).unwrap();
    let text = format!("{given_text}{}", extension_text("+3", 3.0, 1.2));
    let c = created(&text, &lib, &d).unwrap();
    assert!(
        c.groups
            .iter()
            .filter(|g| !g.bare.is_empty())
            .all(|g| g.extension.is_some())
    );
    let bare: usize = c.groups.iter().map(|g| g.bare.len()).sum();
    assert_eq!(bare, 16);
    // The body's diagonals (3.73 m long here) and horizontals are beyond the
    // slenderness limit on the extension: said, with what to do, and never
    // written (2026-12-22: a member beyond a limit fails).
    assert_eq!(c.takeable().len(), 1, "{:#?}", c.groups);
    assert_eq!(c.left_bare(), 12);
    for g in c
        .groups
        .iter()
        .filter(|g| !g.takeable && !g.bare.is_empty())
    {
        let said = g.said.as_deref().unwrap();
        assert!(
            said.contains("given by hand, does not pass")
                && said.contains("KL/r")
                && said.contains("tick Replace"),
            "{said}"
        );
    }
    assert!(outline::summary(&c).iter().all(|l| !l.contains("inf")));
    // With Replace the groups are sized with them: every member created.
    let c = created_with(
        &text,
        &lib,
        &d,
        &outline::Settings {
            replace: ["diagonal", "horizontal"].map(str::to_owned).into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(c.left_bare(), 0, "{:#?}", c.groups);
    let applied = outline::apply(&text, &c, &c.takeable()).unwrap();
    let t = StructureType::parse(Path::new("t.ohls"), &applied).unwrap();
    assert_eq!(outline::bare_members(&t), 0);
}

/// A group no section of the library passes for, on an outline with an
/// extension (before: the whole creation stopped, "missing field
/// `section`"): the groups that got a section are kept, the one that did
/// not stays without one, named with the reason, as on an outline without
/// an extension; what is said of the structure never says it passes.
#[test]
fn a_group_without_a_section_leaves_the_others_created() {
    // The legs carry some 2 000 kN together: too much for angles of 60 mm.
    let lib = library_up_to(60);
    let d = dir();
    let heavy = |s: String| s.replacen("\"-20 kN\"", "\"-400 kN\"", 1);
    let body = heavy(outline_text(false));
    let text = format!("{body}{}", extension_text("+3", 3.0, 1.2));
    let alone = created(&body, &lib, &d).unwrap();
    assert!(alone.left_bare() > 0, "{:#?}", alone.groups);
    let c = created(&text, &lib, &d).unwrap();
    let (kept, left): (Vec<_>, Vec<_>) = c.groups.iter().partition(|g| g.takeable);
    assert!(!kept.is_empty() && !left.is_empty(), "{:#?}", c.groups);
    let bare: usize = c.groups.iter().map(|g| g.bare.len()).sum();
    assert_eq!(bare, 48);
    assert_eq!(
        c.left_bare(),
        left.iter().map(|g| g.bare.len()).sum::<usize>()
    );
    // Named with the reason, group by group and in the notes.
    for g in &left {
        let said = g.said.as_deref().unwrap();
        assert!(
            said.contains("no section of the library passes") && said.contains("stay outline"),
            "{said}"
        );
        assert!(
            c.notes
                .iter()
                .any(|n| n.contains("not created") && n.contains(&g.name)),
            "{}: {:#?}",
            g.name,
            c.notes
        );
    }
    // Never presented as passing: above the target, said.
    assert!(!c.sizing.over_target.is_empty());
    assert!(c.sizing.usage[1].is_some_and(|u| u > 1.0));
    let summary = outline::summary(&c).join("\n");
    assert!(summary.contains(&format!("{} member(s) stay outline members", c.left_bare())));
    // Applied, with every group named too: those kept have their section,
    // the others none, the structure level 2.
    let every: Vec<String> = c.groups.iter().map(|g| g.name.clone()).collect();
    for accepted in [c.takeable(), every] {
        let applied = outline::apply(&text, &c, &accepted).unwrap();
        let t = StructureType::parse(Path::new("t.ohls"), &applied).unwrap();
        assert_eq!(t.detail(), ohl_structures::Detail::Outline);
        assert_eq!(outline::bare_members(&t), c.left_bare());
        let e = t.extension("+3").unwrap();
        for (x, g) in c.sizing.groups.iter().zip(&c.groups) {
            let of = if g.extension.is_some() {
                &e.members
            } else {
                &t.members
            };
            for m in of.iter().filter(|m| x.group.members.contains(&m.id)) {
                let want = g.takeable.then_some(x.to.as_str());
                assert_eq!(m.section.as_deref(), want, "{}", m.id);
            }
        }
    }
}

/// The same where only the extension's own piece has a group no section
/// passes for: the body, given by hand, stays as it is.
#[test]
fn an_extensions_group_without_a_section_is_named() {
    let d = dir();
    let body = outline_text(false);
    let all = created(&body, &library(), &d).unwrap();
    let given = outline::apply(&body, &all, &all.takeable()).unwrap();
    // (A leg of the piece 40 m long: no angle of the library is stiff
    // enough.)
    let text = format!("{given}{}", extension_text("+40", 40.0, 6.0));
    let c = created(&text, &library(), &d).unwrap();
    assert!(c.left_bare() > 0, "{:#?}", c.groups);
    let applied = outline::apply(&text, &c, &c.takeable()).unwrap();
    let t = StructureType::parse(Path::new("t.ohls"), &applied).unwrap();
    assert!(t.members.iter().all(|m| m.section.is_some()));
    assert_eq!(outline::bare_members(&t), c.left_bare());
}

/// Level 2 to 4 on such a structure (2026-12-21): what got a section is
/// laid out, the members without one are said, and it never passes.
#[test]
fn level_four_with_members_without_a_section_does_not_pass() {
    let lib = library_up_to(60);
    let d = dir();
    let mut text = outline_text(false).replacen("\"-20 kN\"", "\"-400 kN\"", 1);
    text.push_str(&extension_text("+3", 3.0, 1.2));
    let t = StructureType::parse(Path::new("t.ohls"), &text).unwrap();
    let (table, recipes) = ohl_structure_export::own_load_table(&text, &lib).unwrap();
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    use ohl_structure_link::level_four;
    let mut r = level_four::run(
        &level_four::Input {
            structure: &t,
            text: &text,
            dir: Some(&d),
            sections: &lib,
            bolts: &ohl_structures::bolts::BoltLibrary::beside(&d).0,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            layout: &Default::default(),
        },
        &Default::default(),
        &ohl_core::budget::Budget::new(),
        &|_| {},
    )
    .unwrap();
    assert!(r.bare > 0 && !r.passes());
    // (Neither with every joint whole and no member above the target.)
    let best = r.best;
    (r.rounds[best].left, r.rounds[best].over_target) = (0, 0);
    assert!(!r.passes(), "a member without a section");
    let said = level_four::summary(&r);
    assert!(said[1].contains("NOT PASSING"), "{said:#?}");
    assert!(
        said.iter()
            .any(|l| l.contains("no section of the library passes")),
        "{said:#?}"
    );
}
