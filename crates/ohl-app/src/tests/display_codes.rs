// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: display options, ratings, design codes, drawings, versions, the
//! coordinate system.

use super::*;

/// Terrain › Survey data › Class colours: a class's colour picked, the
/// scheme saved to a file and used for the project (this user's choice);
/// back to the cloud's own.
#[test]
fn class_colours_come_from_a_scheme_file() {
    use crate::class_colors::{ClassAction, set_color};
    let model = synthetic_project("class-colours");
    let dir = model.sources.file.parent().unwrap().to_owned();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // (Terrain › Survey data › Class colours…, with a point cloud.)
    harness.state_mut().ready().unwrap().class_window = Some(Default::default());
    harness.run();
    harness.get_by_label_contains("Scheme: ");
    let file = dir.join("mine.ohlc");
    {
        let r = harness.state_mut().ready().unwrap();
        set_color(&mut r.model.scheme, 2, Some("#123456".into()));
        set_color(&mut r.model.scheme, 77, Some("#abcdef".into()));
        assert_eq!(
            crate::scene::class_color(&r.model.scheme, 2),
            Some([0x12, 0x34, 0x56])
        );
        std::fs::write(&file, r.model.scheme.to_toml()).unwrap();
        r.model.use_class_scheme(Some(file.clone())).unwrap();
        assert_eq!(
            r.model.view_prefs().class_scheme.as_deref(),
            Some(file.as_path())
        );
    }
    // The file holds the colours and the class added.
    let s = ohl_lidar::ClassScheme::load(&file).unwrap();
    assert_eq!(crate::scene::class_color(&s, 77), Some([0xab, 0xcd, 0xef]));
    assert_eq!(s.class(77).unwrap().name, "Class 77");
    // Back to the cloud's own: no file; remembered as such (an empty path).
    let r = harness.state_mut().ready().unwrap();
    r.model.use_class_scheme(None).unwrap();
    assert!(r.model.scheme.class(77).is_none());
    assert_eq!(
        r.model.view_prefs().class_scheme,
        Some(std::path::PathBuf::new())
    );
    let _ = ClassAction::Recolor;
}

/// Section display options: nothing by default; a label per section and a
/// sag per span in the views ticked only; kept in the view preferences.
#[test]
fn section_labels_and_sags_per_view() {
    use crate::annotations::{Kind, View, notes};
    let mut m = synthetic();
    for v in View::ALL {
        assert!(notes(&m, 0, v, None).is_empty());
    }
    m.section_display.label[View::Plan as usize] = true;
    m.section_display.sag[View::ThreeD as usize] = true;
    let plan = notes(&m, 0, View::Plan, None);
    assert_eq!(plan.len(), m.line.sections.len());
    assert!(plan.iter().all(|n| n.kind == Kind::Label));
    assert!(notes(&m, 0, View::Profile, None).is_empty());
    let sags = notes(&m, 0, View::ThreeD, None);
    let spans: usize = m.cases[0].shapes.iter().map(|s| s.spans.len()).sum();
    assert_eq!(sags.len(), spans);
    let first = &m.cases[0].shapes[0].spans[0];
    assert_eq!(sags[0].text, format!("{:.2} m", first.sag));
    // Remembered with this user's view of the project.
    let prefs = m.view_prefs();
    assert_eq!(prefs.section_display, m.section_display);
    let back: crate::model::ViewPrefs =
        serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
    assert!(back.section_display.sag[View::ThreeD as usize]);
}

/// The plan's labels are placed anew only when what they say, the
/// selection or the view changed (2026-12-21: in every frame before), and
/// are then those placed from nothing.
#[test]
fn the_plans_labels_stay_while_nothing_of_them_changes() {
    use crate::annotations::View;
    let mut m = synthetic();
    m.section_display.structure_label[View::Plan as usize] = true;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run();
    h.state_mut().show_tab(crate::app::Tab::Plan);
    h.run();
    let steps = |h: &mut Harness<'_, App>| (0..3).for_each(|_| h.step());
    let made = |h: &mut Harness<'_, App>| h.state_mut().ready().unwrap().plan.labels_made;
    let mut before = made(&mut h);
    assert!(before > 0);
    steps(&mut h);
    assert_eq!(made(&mut h), before, "placed again, nothing changed");
    type Change = fn(&mut crate::app::Ready);
    let changes: [(&str, Change); 5] = [
        ("the view zoomed", |r| r.plan.scale *= 1.2),
        ("sags written", |r| {
            r.model.section_display.sag[View::Plan as usize] = true;
        }),
        ("a structure selected", |r| {
            let id = r.model.line.structures[1].id.clone();
            r.selection = Selection::Structure(id);
        }),
        ("the line another", |r| {
            r.model.line.structures[1].id.push_str("-new");
            r.model.line_version += 1;
        }),
        ("another case", |r| r.case = 1),
    ];
    for (what, change) in changes {
        change(h.state_mut().ready().unwrap());
        steps(&mut h);
        assert_eq!(made(&mut h), before + 1, "{what}");
        let kept = h.state_mut().ready().unwrap().plan.labels_taken();
        assert!(!kept.is_empty(), "{what}");
        steps(&mut h);
        let anew = h.state_mut().ready().unwrap().plan.labels_taken();
        assert_eq!(kept, anew, "{what}");
        steps(&mut h);
        before = made(&mut h);
    }
}

/// Menus of display options stay open while boxes are ticked: several are
/// ticked in a row.
#[test]
fn display_options_stay_open_while_ticking() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    crate::tests::line_menu(&mut harness, "Sections");
    harness.run();
    harness.get_by_label_contains("Display options").hover();
    harness.run();
    harness.get_by_label("Sag in Plan").click();
    harness.run();
    // Still open: the next box can be ticked.
    harness.get_by_label("Section label in 3D").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.model.section_display.sag[crate::annotations::View::Plan as usize]);
    assert!(r.model.section_display.label[crate::annotations::View::ThreeD as usize]);
}

/// Checks › Thermal rating: the ambient cases next to the model, an
/// ampacity per section and case (Ampacity page); the clearance-limited
/// temperature in the background with the rule file next to the model
/// (Clearance page).
#[test]
fn thermal_rating_window() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.get_by_label("Checks").click();
    harness.run();
    harness.get_by_label("Thermal rating…").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.thermal.open);
        assert!(matches!(&r.thermal.ambient, Some(Ok(set)) if set.cases.len() == 3));
    }
    // The ampacities at once, in the Ampacity page's Results tab.
    harness.get_by_label("Results").click();
    harness.run();
    harness.get_by_label("summer noon at 80 °C [A]");
    // The clearance limit: the Clearance page's Run.
    harness.state_mut().ready().unwrap().thermal.page = crate::thermal::Page::Clearance;
    harness.run();
    harness.get_by_label("Run").click();
    harness.step();
    run_until(&mut harness, |a| {
        let r = a.ready().unwrap();
        r.thermal.poll();
        !r.thermal.running() && r.thermal.limits.is_some()
    });
    harness.step();
    harness.step();
    let r = harness.state_mut().ready().unwrap();
    let limits = r.thermal.limits.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(limits.len(), r.model.line.sections.len());
    // S2 over the hill misses the 7 m ground rule even when cold.
    let s2 = limits.iter().find(|l| l.section == "S2").unwrap();
    assert_eq!(s2.result, Ok(ohl_thermal::limit::Limit::BelowRange));
    harness.get_by_label("Clearance limit [°C]");
}

/// Project › Structures › Staking table lists the typed example's structures
/// along its alignments with the survey's ground under them, and the four
/// feet of each lattice tower (type-02, T2 and T4) in the Feet tab; the
/// points set out in the Stakes tab; the legs, the extension to choose and
/// the guys in theirs — type-02 given leg extensions here and a guyed pole
/// G1 added beside the line, the lattice towers on foundations 0.3 m high.
#[test]
fn staking_table_window() {
    let ex = root().join("examples/synthetic-line");
    let mut model = model::load(
        Sources {
            file: ex.join("synthetic-line-typed.ohl.json"),
            library: Some(root().join("libraries/cables")),
            structures: Some(ex.join("Structures")),
            terrain: Some(ex.join("synthetic-survey.csv")),
            point_budget: 1000,
            corridor: 60.0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    with_legs_and_guys(&mut model);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.state_mut().ready().unwrap().staking.leg_options = ohl_construction::legs::LegOptions {
        reveal_min: 0.15,
        reveal_max: 0.35,
    };
    crate::tests::line_menu(&mut harness, "Structures");
    harness.get_by_label("Staking table…").click();
    run_until(&mut harness, |a| {
        let r = a.ready().unwrap();
        r.staking.result.is_some() && !r.staking.running()
    });
    harness.step();
    {
        let r = harness.state_mut().ready().unwrap();
        let s = r.staking.result.as_ref().unwrap().as_ref().unwrap();
        let t = &s.table;
        for x in &r.model.line.structures {
            assert!(t.rows.iter().any(|y| y.structure == x.id), "{}", x.id);
        }
        assert!(t.rows.iter().all(|x| x.ground.is_some()), "{:?}", t.notes);
        assert_eq!(t.feet.len(), 8 + 3, "{:?}", t.notes);
        let l = s.legs.as_ref().unwrap();
        assert_eq!(l.legs.len(), 8 + 1, "{:?}", l.notes);
        assert_eq!(l.guys.len(), 2);
        // T4's leg D stands highest: the extension lowering it chosen.
        let c = l.choice("T4").unwrap();
        assert_eq!(
            c.verdict,
            ohl_construction::legs::Verdict::Change,
            "{}",
            c.words
        );
        assert_eq!(
            l.choice("T2").unwrap().verdict,
            ohl_construction::legs::Verdict::Keep
        );
        assert!(
            s.stakes
                .stakes
                .iter()
                .any(|x| x.structure == "G1"
                    && x.kind == ohl_construction::stakes::StakeKind::Anchor)
        );
    }
    // The table (cells are painted) with its exports; the feet, stakes,
    // legs, extensions and guys in their tabs. With OHL_RENDER_PNG: the
    // tabs as pictures for the docs.
    let shot = |h: &mut Harness<'_, App>, name: &str| {
        h.run();
        if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
            && let Ok(image) = h.render()
        {
            let path = std::path::PathBuf::from(dir).join(name);
            crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        }
    };
    harness.get_by_label("Full report (CSV)…");
    harness.get_by_label("Staking table: user guide ↗");
    harness.get_by_label("Sheets (HTML)…");
    shot(&mut harness, "staking-structures.png");
    harness.get_by_label("Feet").click();
    harness.run();
    assert!(harness.query_by_label_contains("No feet").is_none());
    harness.get_by_label("Export CSV…");
    shot(&mut harness, "staking-feet.png");
    for (tab, picture) in [
        ("Stakes", "staking-stakes.png"),
        ("Legs", "staking-legs.png"),
        ("Extensions", "staking-extensions.png"),
        ("Guys", "staking-guys.png"),
    ] {
        harness.get_by_label(tab).click();
        harness.run();
        harness.get_by_label("Export CSV…");
        shot(&mut harness, picture);
    }
    // A sheet per structure, as the button writes them.
    let r = harness.state_mut().ready().unwrap();
    let s = r.staking.result.as_ref().unwrap().as_ref().unwrap();
    let ids = ohl_construction::staking_report::sheet_range(&s.table, "T4", "T4").unwrap();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-sheets-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sheets.html");
    let said = crate::staking::sheets_to(s, &ids, &path);
    assert!(said.contains("1 sheet"), "{said}");
    let html = std::fs::read_to_string(&path).unwrap();
    assert!(
        html.contains("Structure T4") && html.contains("<polyline"),
        "the centreline"
    );
    if let Some(out) = ohl_core::env::var_os("OHL_RENDER_PNG") {
        std::fs::copy(
            &path,
            std::path::PathBuf::from(out).join("staking-sheet-T4.html"),
        )
        .unwrap();
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// The typed example with leg extensions on type-02 (each leg lowered by
/// 0.1 or 0.2 m, at the type's own height), its two towers on foundations
/// 0.3 m high, and a guyed pole G1 beside the line (two guys to anchors
/// 6 m either way): for the Staking table's legs and guys.
fn with_legs_and_guys(model: &mut crate::model::Model) {
    use ohl_structures::LibraryItem as _;
    let ex = root().join("examples/synthetic-line/Structures");
    let (old, insulators) = model.types.take().unwrap();
    let mut lib = ohl_structures::StructureLibrary::default();
    for t in old.iter() {
        let path = old.path(&t.id).unwrap().to_owned();
        if t.id == "type-02" {
            let mut text = std::fs::read_to_string(ex.join("type-02.ohls")).unwrap();
            for leg in ["A", "B", "C", "D"] {
                for dz in ["0.1", "0.2"] {
                    text.push_str(&format!(
                        "\n[[extension]]\nname = \"{leg} +{dz}\"\ndz = \"0 m\"\n\
                         [[extension.leg]]\nleg = \"{leg}\"\ndz = \"{dz} m\"\n"
                    ));
                }
            }
            let t = ohl_structures::StructureType::parse(&path, &text).unwrap();
            lib.insert(&path, t).unwrap();
        } else {
            lib.insert(&path, t.clone()).unwrap();
        }
    }
    let guyed = "format = \"ohl-structure\"\nversion = 3\nid = \"guyed-pole\"\n\
        name = \"guyed pole (invented)\"\nkind = \"other\"\n\
        [[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\nsupport = \"fixed\"\n\
        [[node]]\nid = \"T\"\npoint = [\"0 m\", \"0 m\", \"10 m\"]\n\
        [[node]]\nid = \"G1\"\npoint = [\"6 m\", \"0 m\", \"0 m\"]\nsupport = \"pinned\"\n\
        [[node]]\nid = \"G2\"\npoint = [\"-6 m\", \"0 m\", \"0 m\"]\nsupport = \"pinned\"\n\
        [[member]]\nid = \"P\"\nnodes = [\"B\", \"T\"]\nkind = \"frame\"\n\
        [[member]]\nid = \"Y1\"\nnodes = [\"T\", \"G1\"]\nkind = \"cable\"\n\
        [[member]]\nid = \"Y2\"\nnodes = [\"T\", \"G2\"]\nkind = \"cable\"\n";
    let path = ex.join("guyed-pole.ohls");
    let t = ohl_structures::StructureType::parse(&path, guyed).unwrap();
    lib.insert(&path, t).unwrap();
    model.set_types(Some((lib, insulators)));
    for s in &mut model.line.structures {
        if s.structure_type.as_deref() == Some("type-02") {
            s.height_adjust = 0.3;
        }
    }
    let at = [700.0, 140.0];
    let z = model
        .ground
        .as_ref()
        .and_then(|g| g.height(at[0], at[1]))
        .unwrap();
    let mut pole = model.line.structures[0].clone();
    pole.id = "G1".into();
    pole.position = [at[0], at[1], z];
    pole.orientation_deg = 30.0;
    pole.structure_type = Some("guyed-pole".into());
    pole.extension = None;
    pole.height_adjust = 0.0;
    pole.points.clear();
    pole.strings.clear();
    pole.wires.clear();
    pole.members.clear();
    pole.routes.clear();
    model.line.structures.push(pole);
}

/// Checks › Bill of materials prices the typed example with the cost file
/// next to it; Tools › Spot structures proposes structures along the main
/// route on the survey, in the background.
#[test]
fn bill_of_materials_and_spotting_windows() {
    let ex = root().join("examples/synthetic-line");
    let model = model::load(
        Sources {
            file: ex.join("synthetic-line-typed.ohl.json"),
            library: Some(root().join("libraries/cables")),
            structures: Some(ex.join("Structures")),
            terrain: Some(ex.join("synthetic-survey.csv")),
            point_budget: 1000,
            corridor: 60.0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.get_by_label("Plans & sheets").click();
    harness.run();
    harness.get_by_label_contains("Bill of materials").hover();
    harness.run();
    harness.get_by_label("Wires…").click();
    run_until(&mut harness, |a| {
        let r = a.ready().unwrap();
        r.bom.result.is_some() && !r.bom.running()
    });
    harness.step();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(
            r.bom
                .cost_path
                .as_ref()
                .is_some_and(|p| p.ends_with("unit-costs.ohlcost"))
        );
        let e = r.bom.result.as_ref().unwrap().as_ref().unwrap();
        assert!(e.priced && e.missing.is_empty(), "{:?}", e.missing);
        assert_eq!(e.bom.structures.iter().map(|s| s.count).sum::<usize>(), 7);
        // Only the cables are offered yet.
        assert!(!e.lines.is_empty());
        assert!(
            e.lines
                .iter()
                .all(|l| crate::bom::CABLES.contains(&l.category.as_str()))
        );
    }
    assert!(
        harness
            .query_all_by_label_contains("Total: ")
            .next()
            .is_some()
    );
    // Options › Lengths per section (decided 2026-12-02): one row per
    // section and jumper, the totals per wire type and role under them;
    // the menu stays open on the tick; off again: the totals as before.
    assert!(harness.query_by_label("Per wire [m]").is_none());
    harness.get_by_label("Options").click();
    harness.run();
    harness.get_by_label("Lengths per section").click();
    harness.run();
    assert!(harness.state_mut().ready().unwrap().bom.per_section);
    harness.get_by_label("Lengths per section");
    harness.get_by_label("Per wire [m]");
    harness.get_by_label("Totals per wire type and role");
    harness.get_by_label("Full report (CSV)…");
    harness.get_by_label("jumper J-T3-branch");
    // A row's target: a section's spans, a jumper (a click goes to the
    // app's `go_to_all`, as every check table's).
    {
        let r = harness.state_mut().ready().unwrap();
        let e = r.bom.result.as_ref().unwrap().as_ref().unwrap();
        let k = e
            .bom
            .sections
            .iter()
            .position(|s| s.section == "S2")
            .unwrap();
        let picked = crate::bom::row_target(&e.bom, k);
        assert_eq!(picked.len(), 4, "{picked:?}");
        assert!(picked.iter().all(
            |s| matches!(s, crate::selection::Selection::Span { section, .. } if section == "S2")
        ));
        assert_eq!(
            crate::bom::row_target(&e.bom, e.bom.sections.len()),
            vec![crate::selection::Selection::Jumper("J-T3-branch".into())]
        );
    }
    // No stringing allowance in the example's cost file: the order
    // lengths say so (2026-12-02).
    harness.get_by_label("Order total [m]");
    assert!(harness.query_all_by_label("nothing added").next().is_some());

    // Options › Drums (2026-12-02): ticking it unticks Lengths per
    // section (the menu stays open); without a maximum length for any wire
    // type it says where to give one; with the cost file's (an [order]
    // with a drum length and an allowance) the drum table, the drum
    // lengths and the joints under it, the order lengths beside the cut
    // lengths.
    harness.get_by_label("Drums").click();
    harness.run();
    {
        let w = &harness.state_mut().ready().unwrap().bom;
        assert!(w.drums && !w.per_section);
    }
    harness.get_by_label("Drums");
    harness.get_by_label(crate::bom::NO_DRUMS);
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-bom-drums-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let costs = dir.join("costs.ohlcost");
    std::fs::write(
        &costs,
        std::fs::read_to_string(ex.join("unit-costs.ohlcost")).unwrap()
            + "\n[order]\ntail = \"15 m\"\n\n[[order.cable]]\nid = \"acsr-drake-26-7\"\n\
               max_length = \"1000 m\"\n",
    )
    .unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        r.bom.cost_path = Some(costs);
        r.bom.start(&r.model, &egui::Context::default());
    }
    run_until(&mut harness, |a| {
        let r = a.ready().unwrap();
        r.bom.result.is_some() && !r.bom.running()
    });
    harness.run();
    harness.get_by_label("On it");
    harness.get_by_label("Drum lengths");
    assert!(
        harness
            .query_all_by_label_contains("(cost file), by the order lengths")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Joint: section")
            .next()
            .is_some()
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let e = r.bom.result.as_ref().unwrap().as_ref().unwrap();
        let p = e.bom.drums.as_ref().unwrap();
        // A drum's row selects the spans of the sections on it.
        let picked = crate::bom::drum_target(&e.bom, 0);
        let on: std::collections::BTreeSet<&str> =
            p.drums[0].pieces.iter().map(|x| x.id.as_str()).collect();
        assert!(!picked.is_empty());
        assert!(picked.iter().all(|s| match s {
            crate::selection::Selection::Span { section, .. } => on.contains(section.as_str()),
            crate::selection::Selection::Jumper(j) => on.contains(j.as_str()),
            _ => false,
        }));
        assert!(e.bom.cables.iter().all(|c| c.order_length_m.is_some()));
    }
    // Lengths per section again: Drums unticked; the order lengths shown.
    harness.get_by_label("Lengths per section").click();
    harness.run();
    {
        let w = &harness.state_mut().ready().unwrap().bom;
        assert!(!w.drums && w.per_section);
    }
    assert!(harness.query_by_label("nothing added").is_none());
    harness.get_by_label("Lengths per section").click();
    harness.run();
    assert!(!harness.state_mut().ready().unwrap().bom.per_section);
    // Its button again closes the menu.
    harness.get_by_label("Options").click();
    harness.run();
    assert!(harness.query_by_label("Lengths per section").is_none());
    assert!(harness.query_by_label("Per wire [m]").is_none());
    assert!(harness.query_by_label("On it").is_none());

    // A row clicked, the Options menu still open (the click outside
    // closes it): the section's spans selected, no popup left open, no
    // focus kept, the window as large as before and under the menu bar;
    // then the menu bar opens Project › Structures (the next step).
    // 2026-12-02: the notes under the table wrapped past the room left to
    // them, and the window grew at every repaint (a row click repaints)
    // until egui moved it up over the menu bar, whose clicks then went to
    // the window; they are in a scroll box of that room now.
    let window = |h: &Harness<'_, App>| {
        h.query_all_by_label("Bill of materials: wires")
            .map(|n| n.rect())
            .next()
            .unwrap()
    };
    let before = window(&harness);
    harness.get_by_label("Options").click();
    harness.run();
    harness.get_by_label("Lengths per section").click();
    harness.run();
    for _ in 0..3 {
        harness.query_all_by_label("S2").next().unwrap().click();
        harness.run();
    }
    let after = window(&harness);
    assert_eq!(before, after);
    assert!(after.min.y > harness.get_by_label("Project").rect().center().y);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(
            matches!(&r.selection, crate::selection::Selection::Span { section, .. } if section == "S2"),
            "{:?}",
            r.selection
        );
        assert_eq!(r.model.selected_also.len(), 3);
    }
    assert!(harness.query_by_label("Drums").is_none());
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    assert_eq!(harness.ctx.memory(|m| m.focused()), None);

    // The menu: Project › Structures.
    crate::tests::line_menu(&mut harness, "Structures");
    harness.get_by_label("Spot structures…").click();
    harness.run();
    // The bill's window is open too: the spotting window's Run.
    run_in(&harness, "Spot structures").click_accesskit();
    run_until(&mut harness, |a| {
        let r = a.ready().unwrap();
        r.spot.result.is_some() && !r.spot.running()
    });
    harness.step();
    let r = harness.state_mut().ready().unwrap();
    let (_, run, line) = r.spot.result.as_ref().unwrap().as_ref().unwrap();
    let s = &run.result;
    assert!(run.kept);
    assert!(s.structures.len() >= 3);
    assert_eq!(line.structures.len(), s.structures.len());
    assert!(s.spans.iter().all(|x| x.clearance >= 7.0 - 1e-9));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Criteria › Design code: a design-code plugin's cases written into the
/// project's libraries, kept in the project and used for the model.
#[test]
fn design_code_cases_go_into_the_project() {
    let dir = root().join("plugins/codes/en50341");
    let built = dir
        .join("target/wasm32-wasip2/release/en50341.wasm")
        .exists();
    assert!(
        built || ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "en50341 plugin not built"
    );
    if !built {
        return;
    }
    let mut r = crate::app::Ready::new(synthetic_project("design-code"));
    let mut plugins = crate::plugins::Plugins::load(None, None);
    plugins.folders = vec![root().join("plugins/codes")];
    plugins.refresh();
    let choices = crate::codes::choices(&plugins);
    assert!(
        choices
            .iter()
            .any(|c| c.name == "en50341" && c.problem.is_none()),
        "{choices:?}"
    );
    let host = ohl_plugins::WasmHost::new().unwrap();
    let params = std::fs::read_to_string(dir.join("example-parameters.toml")).unwrap();
    let g = ohl_io::codes::generate(&host, &dir, &params).unwrap();
    let before: Vec<ohl_weather::WeatherCase> =
        r.model.cases.iter().map(|c| c.case.clone()).collect();
    let report = crate::codes::apply(&mut r, &g, "en50341", Some(&params)).unwrap();
    assert!(report.contains("6 weather cases ("), "{report}");
    // The project's cases kept, first; only the code's new ones added
    // (those of the same physics as one of the project's not).
    let names: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    let kept: Vec<String> = before.iter().map(|c| c.name.clone()).collect();
    assert_eq!(names[..kept.len()], kept[..]);
    let new = g
        .weather
        .cases
        .iter()
        .filter(|c| !before.iter().any(|b| b.same_physics(c)))
        .count();
    assert!(new > 0);
    assert_eq!(names.len(), kept.len() + new, "{names:?}");
    // The load cases name cases of the model.
    let lc_text = std::fs::read_to_string(r.model.sources.load_cases.clone().unwrap()).unwrap();
    for c in ohl_loads::LoadCases::parse(&lc_text).unwrap().cases {
        assert!(names.contains(&c.weather), "{}", c.weather);
    }
    // Generated again: every case already the project's, none added.
    let report = crate::codes::apply(&mut r, &g, "en50341", Some(&params)).unwrap();
    assert!(
        report.contains("6 already yours, used; 0 added"),
        "{report}"
    );
    assert_eq!(r.model.cases.len(), names.len());
    let lc = r.model.sources.load_cases.clone().unwrap();
    assert!(lc.ends_with("loadcases/en50341.ohllc"), "{}", lc.display());
    let session = &r.model.editing.as_ref().unwrap().session;
    for (kind, name) in [("weather", "en50341.ohlwc"), ("loadcases", "en50341.ohllc")] {
        let files = session.library_files(kind).unwrap();
        assert!(files.iter().any(|(n, _)| n == name), "{kind}: {name}");
    }
}

/// The parameter file a design code's cases were made with goes with the
/// project, beside the structure types: OHL-Structure and the member
/// checks read the same one, no copying by hand (2026-12-22). Opened again,
/// it is taken without being chosen; let go, it is gone from the project.
#[test]
fn a_design_code_s_parameter_file_reaches_ohl_structure() {
    let w = "format = \"ohl-weather-cases\"\nversion = 1\n[[case]]\nname = \"a\"\ntemperature = \"5 °C\"\n";
    let l = "format = \"ohl-load-cases\"\nversion = 1\n[[case]]\nname = \"x\"\nweather = \"a\"\n";
    let g =
        ohl_io::codes::Generated::check("code", w.into(), l.into(), vec![], Vec::new()).unwrap();
    let mut r = crate::app::Ready::new(synthetic_project("code-parameters"));
    let types = crate::model::structures_dir(&r.model.sources);
    let read = |d: &std::path::Path| {
        ohl_structure_link::plugin_check::parameters("code", Some(d))
            .unwrap()
            .map(|p| p.1)
    };
    let kept = |r: &crate::app::Ready| {
        r.model
            .editing
            .as_ref()
            .unwrap()
            .session
            .library_files(crate::model::PLUGIN_PARAMETERS)
            .unwrap()
    };
    // Made with the plugin's own values: nothing handed over.
    let report = crate::codes::apply(&mut r, &g, "code", None).unwrap();
    assert!(!report.contains("parameter file"), "{report}");
    assert_eq!((read(&types), kept(&r)), (None, Vec::new()));
    // With a file.
    let one = "ice = \"25 N/m\" # invented\n";
    let report = crate::codes::apply(&mut r, &g, "code", Some(one)).unwrap();
    assert!(
        report.contains("kept as Plugins/code.toml beside the structure types, where"),
        "{report}"
    );
    assert_eq!(read(&types).as_deref(), Some(one));
    assert_eq!(kept(&r), [("code.toml".to_owned(), one.to_owned())]);
    // With another one: in its place, said.
    let two = "ice = \"30 N/m\" # invented\n";
    let report = crate::codes::apply(&mut r, &g, "code", Some(two)).unwrap();
    assert!(report.contains("in place of the one before"), "{report}");
    assert_eq!(read(&types).as_deref(), Some(two));
    // Opened again: there, and taken without being chosen.
    let file = r.model.sources.file.clone();
    drop(r);
    let mut r = crate::app::Ready::new(
        crate::model::load(
            crate::model::Sources {
                file: file.clone(),
                point_budget: 1000,
                corridor: 60.0,
                user: Some("tester".into()),
                ..Default::default()
            },
            &|_| {},
        )
        .unwrap(),
    );
    let types = crate::model::structures_dir(&r.model.sources);
    assert_eq!(read(&types).as_deref(), Some(two));
    let plugin = std::path::Path::new("code");
    let taken = crate::codes::parameters_of(&r, "code", plugin).unwrap();
    assert!(taken.ends_with("structures/Plugins/code.toml"), "{taken:?}");
    assert!(crate::codes::parameters_of(&r, "another", plugin).is_none());
    // Let go: the plugin's own values again, everywhere.
    crate::codes::forget_parameters(&mut r, "code").unwrap();
    assert_eq!((read(&types), kept(&r)), (None, Vec::new()));
    assert!(crate::codes::parameters_of(&r, "code", plugin).is_none());
}

/// A design code's clearance presets: written into the project's rule
/// and weather case files when it generates; the Vertical clearances
/// window lists the vertical one, Load preset takes its rules (with their
/// own half widths), its circuits, method and search distance, its 80 °C
/// case taken as the project's of the same physics (none created).
#[test]
fn design_code_clearance_presets_load_into_the_window() {
    use ohl_plugins::{ClearanceMeasure, ClearancePreset};
    let mut r = crate::app::Ready::new(synthetic_project("clearance-preset"));
    let w = "format = \"ohl-weather-cases\"\nversion = 1\n[[case]]\nname = \"a\"\ntemperature = \"5 °C\"\n";
    let l = "format = \"ohl-load-cases\"\nversion = 1\n[[case]]\nname = \"x\"\nweather = \"a\"\n";
    let hot = "format = \"ohl-weather-cases\"\nversion = 1\nname = \"p\"\n\
               [[case]]\nname = \"Preset 80 °C\"\ntemperature = \"80 °C\"\n";
    let rules = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"Code vertical\"\n\
                 [wind]\nsteps = false\nsides = \"both\"\n\
                 [check]\nmethod = \"fe\"\nsearch_distance = \"30 m\"\n\
                 [[rule]]\nname = \"roads\"\ntarget = \"points\"\nclasses = [11]\n\
                 vertical = \"7.5 m\"\nvertical_band = \"1 m\"\nvoltages = [220.0]\ncases = [\"Preset 80 °C\"]\n\
                 [[rule]]\nname = \"water\"\ntarget = \"points\"\nclasses = [9]\n\
                 vertical = \"6 m\"\nvertical_band = \"3 m\"\nvoltages = [220.0]\ncases = [\"Preset 80 °C\"]\n";
    let g = ohl_io::codes::Generated::check(
        "code",
        w.into(),
        l.into(),
        vec![],
        vec![ClearancePreset {
            name: "vertical".into(),
            measure: ClearanceMeasure::Vertical,
            rules: rules.into(),
            weather_cases: hot.into(),
        }],
    )
    .unwrap();
    // Written next to the generated cases' files in the project.
    let work = r.model.library_dir.clone().unwrap();
    let report = crate::codes::apply(&mut r, &g, "code", None).unwrap();
    assert!(report.contains("code-vertical.ohlr"), "{report}");
    assert!(work.join("rules/code-vertical.ohlr").is_file());
    assert!(work.join("weather/code-vertical.ohlwc").is_file());
    // The model's cases: the project's and the code's "a" (none of the
    // project's at 5 °C); the preset's is not created.
    assert!(!r.model.cases.iter().any(|c| c.case.name == "Preset 80 °C"));
    assert!(r.model.cases.iter().any(|c| c.case.name == "a"));
    let mut win = crate::clearance_zones::ZoneWindow::new(ohl_clearance::Measure::Vertical);
    win.show(&r.model);
    let presets = crate::rule_table::project_presets_read(
        &r.model,
        crate::preset_cases::Part::of(ohl_clearance::Measure::Vertical),
    );
    assert_eq!(presets.len(), 1, "{presets:?}");
    assert_eq!(presets[0].name, "Code vertical");
    // The radial window has none.
    assert!(
        crate::rule_table::project_presets_read(
            &r.model,
            crate::preset_cases::Part::of(ohl_clearance::Measure::Radial)
        )
        .is_empty()
    );
    let mut out = crate::clearance_zones::Out::default();
    win.take_preset(
        &r.model,
        crate::rule_table::PresetPick {
            group: crate::rule_table::PROJECT_GROUP.into(),
            preset: presets[0].clone(),
            how: crate::rule_editor::Load::Replace,
        },
        &mut out,
    );
    assert_eq!(win.rules.len(), 2);
    // The first rule's half width is the window's, the other keeps its own.
    assert_eq!(win.zone.width, 1.0);
    assert_eq!((win.rules[0].width, win.rules[1].width), (None, Some(3.0)));
    assert_eq!(win.zone.search, Some(30.0));
    assert_eq!(win.check.method, Some(ohl_line::condition::Method::Fe));
    // Its 80 °C is the project's "max temperature" (the same physics):
    // nothing created, the rules naming the project's case.
    assert!(out.weather_saved.is_none());
    assert!(
        win.rules
            .iter()
            .all(|x| x.cases == vec!["max temperature".to_owned()]),
        "{:?}",
        win.rules.iter().map(|x| &x.cases).collect::<Vec<_>>()
    );
    let n = r.model.cases.len();
    crate::app::clearance_zone_out(&mut r, win.zone.measure, out);
    assert_eq!(r.model.cases.len(), n, "{:?}", r.status);
    // Kept: the window's rule file says it again.
    let text = win.rule_set().to_toml();
    assert!(text.contains("search_distance = \"30 m\""), "{text}");
    assert!(text.contains("vertical_band = \"3 m\""), "{text}");
}

/// A project preset of the Vertical clearances window whose cases the
/// project has under other names (decided 2026-10-21): "Utility 80 °C" is
/// the project's "max temperature" (80 °C, still air): no case created,
/// the rule names "max temperature"; its "everyday" (20 °C) is not the
/// project's "everyday" (10 °C): created as "everyday (preset)", the rule
/// naming it so.
#[test]
fn a_clearance_preset_uses_the_projects_cases_of_the_same_weather() {
    let mut r = crate::app::Ready::new(synthetic_project("clearance-preset-same"));
    let work = r.model.library_dir.clone().unwrap();
    std::fs::create_dir_all(work.join("rules")).unwrap();
    std::fs::create_dir_all(work.join("weather")).unwrap();
    let rules = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"Code vertical\"\n\
                 [[rule]]\nname = \"roads\"\ntarget = \"points\"\nclasses = [11]\n\
                 vertical = \"7.5 m\"\ncases = [\"Utility 80 °C\", \"everyday\"]\n";
    let cases = "format = \"ohl-weather-cases\"\nversion = 1\n\
                 [[case]]\nname = \"Utility 80 °C\"\ntemperature = \"80 °C\"\n\
                 [[case]]\nname = \"everyday\"\ntemperature = \"20 °C\"\n";
    std::fs::write(work.join("rules/code-same.ohlr"), rules).unwrap();
    std::fs::write(work.join("weather/code-same.ohlwc"), cases).unwrap();
    let before: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    let mut win = crate::clearance_zones::ZoneWindow::new(ohl_clearance::Measure::Vertical);
    win.show(&r.model);
    let presets = crate::rule_table::project_presets_read(
        &r.model,
        crate::preset_cases::Part::of(ohl_clearance::Measure::Vertical),
    );
    let p = presets.iter().find(|p| p.name == "Code vertical").unwrap();
    let mut out = crate::clearance_zones::Out::default();
    win.take_preset(
        &r.model,
        crate::rule_table::PresetPick {
            group: crate::rule_table::PROJECT_GROUP.into(),
            preset: p.clone(),
            how: crate::rule_editor::Load::Replace,
        },
        &mut out,
    );
    assert_eq!(win.rules[0].cases, ["max temperature", "everyday (preset)"]);
    crate::app::clearance_zone_out(&mut r, win.zone.measure, out);
    let after: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    assert!(!after.iter().any(|n| n == "Utility 80 °C"), "{after:?}");
    let everyday = |n: &str| {
        r.model
            .cases
            .iter()
            .find(|c| c.case.name == n)
            .unwrap()
            .case
            .temperature
            .celsius()
    };
    assert_eq!(everyday("everyday"), 10.0);
    assert_eq!(everyday("everyday (preset)"), 20.0);
}

/// One big combined preset (40 rules of both measures, a `[vegetation]`
/// table; decided 2026-10-21: presets are per check) in the Vertical
/// clearances window, as a project preset and as a plugin preset: only
/// its 24 vertical rules are taken, and only their cases reach the
/// project — "V hot" (80 °C) uses the project's "max temperature", "V
/// ice" and "B cold" are created; no radial or vegetation case.
#[test]
fn a_big_preset_brings_only_the_vertical_part_to_the_vertical_window() {
    let p = crate::preset_cases::tests::big_preset("");
    let mut r = crate::app::Ready::new(synthetic_project("big-preset-vertical"));
    let work = r.model.library_dir.clone().unwrap();
    std::fs::create_dir_all(work.join("rules")).unwrap();
    std::fs::create_dir_all(work.join("weather")).unwrap();
    std::fs::write(work.join("rules/code-big.ohlr"), &p.rules_text).unwrap();
    std::fs::write(work.join("weather/code-big.ohlwc"), &p.weather_text).unwrap();
    let before: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    let mut win = crate::clearance_zones::ZoneWindow::new(ohl_clearance::Measure::Vertical);
    win.show(&r.model);
    let presets = crate::rule_table::project_presets_read(
        &r.model,
        crate::preset_cases::Part::of(ohl_clearance::Measure::Vertical),
    );
    let file = presets.iter().find(|x| x.name == "big").unwrap();
    let mut out = crate::clearance_zones::Out::default();
    win.take_preset(
        &r.model,
        crate::rule_table::PresetPick {
            group: crate::rule_table::PROJECT_GROUP.into(),
            preset: file.clone(),
            how: crate::rule_editor::Load::Replace,
        },
        &mut out,
    );
    assert_eq!(win.rules.len(), 24);
    assert!(
        win.rules
            .iter()
            .all(|x| x.cases.iter().all(|c| c != "V hot" && !c.starts_with('R'))),
        "{:?}",
        win.rules.iter().map(|x| &x.cases).collect::<Vec<_>>()
    );
    assert!(
        win.rules
            .iter()
            .any(|x| x.cases.contains(&"max temperature".to_string()))
    );
    crate::app::clearance_zone_out(&mut r, win.zone.measure, out);
    let after: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    let added: Vec<&String> = after.iter().filter(|n| !before.contains(n)).collect();
    assert_eq!(added, ["V ice", "B cold"], "{:?}", r.status);
    // The plugin preset path takes the same part.
    let (adapted, plan) = crate::preset_cases::for_project(
        &r.model,
        &p,
        crate::preset_cases::Part::of(ohl_clearance::Measure::Vertical),
    )
    .unwrap();
    assert_eq!(adapted.rules.rules.len(), 24);
    assert_eq!(plan.names(), ["max temperature", "V ice", "B cold"]);
    // All three are the project's now: nothing more to create.
    assert!(adapted.weather.as_ref().unwrap().cases.is_empty());
}

/// Criteria › Design code… opens the window; without plugins it says how
/// to get one.
#[test]
fn the_design_code_window_opens_from_the_criteria_menu() {
    let model = synthetic_project("design-code-window");
    let mut app = App::with_model(model, None);
    app.plugins = crate::plugins::Plugins::load(None, None);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| app);
    harness.run();
    crate::tests::line_menu(&mut harness, "Criteria");
    harness.run();
    harness.get_by_label("Design code…").click();
    harness.run();
    assert!(harness.state_mut().ready().unwrap().design_code.open);
    harness.get_by_label_contains("No design-code plugin");
    harness.get_by_label("Generate");
}

/// Plans & sheets › Profile sheets: the main route's profile from 0+100 to 0+900
/// as PDF and DXF on A3, every solved case.
#[test]
fn drawings_export_in_the_background_job() {
    let m = synthetic();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-drawings-{}", std::process::id())),
    );
    let w = crate::drawings::DrawingsWindow {
        route: Some(0),
        formats: vec![
            ohl_drawing::export::Format::Pdf,
            ohl_drawing::export::Format::Dxf,
        ],
        range: true,
        from: 100.0,
        to: 900.0,
        profile_only: true,
        all_cases: true,
        out: Some(dir.clone()),
        ..Default::default()
    };
    let input = crate::drawings::Input::new(&m, 0, &w).unwrap();
    assert_eq!(input.cases.len(), 5);
    let report = crate::drawings::run(&input, &|_, _| {}).unwrap();
    // On A3 (772 m per sheet) split at T3: two DXF sheets, the profile in
    // model space, one PDF of two pages.
    assert!(report.starts_with("4 files"), "{report}");
    let pdf = std::fs::read(dir.join("main-profile.pdf")).unwrap();
    assert_eq!(ohl_drawing::pdf::read_back(&pdf).unwrap().len(), 2);
    assert!(dir.join("main-profile-model.dxf").is_file());
    let _ = std::fs::remove_dir_all(&dir);
    // Without a folder it does not start.
    let none = crate::drawings::DrawingsWindow::default();
    assert!(crate::drawings::Input::new(&m, 0, &none).is_err());
}

/// Regression (D5, D6): the export window draws each other weather case
/// from its own solution (not the case shown again), the markers of the
/// last clearance check, side profiles, the plan's own scale and logos,
/// and the clearance line of the project's ground rule.
#[test]
fn drawings_draw_every_case_from_its_own_solution() {
    let m = synthetic();
    let logo = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-logo-{}.svg", std::process::id())),
    );
    std::fs::write(
        &logo,
        "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='5'/>",
    )
    .unwrap();
    let rules = ohl_clearance::RuleSet::parse(
        "format = \"ohl-clearance-rules\"\nversion = 1\n[[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"6.5 m\"",
    )
    .unwrap()
    .rules;
    let w = crate::drawings::DrawingsWindow {
        route: Some(0),
        all_cases: true,
        out: Some(std::env::temp_dir()),
        side_offsets: vec![-10.0, 10.0],
        plan_scale: Some(1000.0),
        logos: vec![(logo.clone(), 20.0)],
        ground_rules: std::sync::Arc::new(rules),
        markers: std::sync::Arc::new(vec![([150.0, 0.0, 500.0], "test".into())]),
        ..Default::default()
    };
    // A logo the project names, not beside it nor added here: not read,
    // and said. Added by the user: drawn.
    let e = crate::drawings::Input::new(&m, 0, &w).err().unwrap();
    assert!(e.contains("is not beside the project"), "{e}");
    crate::named_files::give_logo(&logo);
    let input = crate::drawings::Input::new(&m, 0, &w).unwrap();
    assert_eq!(input.options.clearance, Some(6.5));
    assert_eq!(input.options.side_offsets, [-10.0, 10.0]);
    assert_eq!(input.options.plan_offset_scale, Some(1000.0));
    assert_eq!(input.options.logos.len(), 1);
    let route = input.routes[0].clone();
    let d = input.drawing(&route).unwrap();
    assert_eq!(d.sides.len(), 2);
    assert_eq!(d.markers.len(), 1);
    // The first span of S1 in each case: the dashed ones are the other
    // cases' (their sag differs from the case shown).
    let lowest =
        |t: &ohl_drawing::Trace| t.points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let spans: Vec<&ohl_drawing::Trace> = d
        .wires
        .iter()
        .filter(|t| t.label.starts_with("S1 span 0 "))
        .collect();
    let solid: Vec<f64> = spans
        .iter()
        .filter(|t| t.dash.is_none())
        .map(|t| lowest(t))
        .collect();
    let dashed: Vec<f64> = spans
        .iter()
        .filter(|t| t.dash.is_some())
        .map(|t| lowest(t))
        .collect();
    assert_eq!(solid.len(), 1);
    assert!(dashed.len() >= 4, "{dashed:?}");
    assert!(
        dashed
            .iter()
            .filter(|z| (**z - solid[0]).abs() > 0.05)
            .count()
            >= 3,
        "{solid:?} {dashed:?}"
    );
    // Without the ground rule tick: the typed clearance.
    let typed = crate::drawings::DrawingsWindow {
        clearance_rule: false,
        clearance: Some(8.0),
        ..w
    };
    assert_eq!(
        crate::drawings::Input::new(&m, 0, &typed)
            .unwrap()
            .options
            .clearance,
        Some(8.0)
    );
    let _ = std::fs::remove_file(&logo);
}

/// Edit › Versions: commit, branch (a project line), work on it and merge
/// as project operations; the model follows (re-solved) and the window lists them.
#[test]
fn versions_commit_branch_checkout_and_merge() {
    use ohl_server::Op;
    let mut m = synthetic_project("versions");
    let p = m.line.structure("T6").unwrap().position;
    for (what, op) in [
        (
            "commit",
            Op::Commit {
                message: "as imported".into(),
            },
        ),
        (
            "branch",
            Op::CreateBranch {
                name: "alt".into(),
                at: None,
            },
        ),
    ] {
        m.project_op(what, op).unwrap();
    }
    switch(&mut m, "alt");
    m.apply(
        "moved T6",
        ohl_session::Command::MoveStructure {
            id: "T6".into(),
            position: [p[0] + 4.0, p[1], p[2]],
        },
    )
    .unwrap();
    m.project_op(
        "commit",
        Op::Commit {
            message: "T6 east".into(),
        },
    )
    .unwrap();
    switch(&mut m, "main");
    assert_eq!(m.line.structure("T6").unwrap().position, p);
    assert_solved_fully(&m);
    m.project_op(
        "merge",
        Op::Merge {
            other: "alt".into(),
            message: None,
            choices: Default::default(),
        },
    )
    .unwrap();
    assert_eq!(m.line.structure("T6").unwrap().position[0], p[0] + 4.0);
    assert_solved_fully(&m);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    harness.run();
    harness.state_mut().ready().unwrap().versions.open = true;
    harness.run();
    assert!(harness.query_by_label_contains("On branch main").is_some());
    assert!(harness.query_by_label("T6 east").is_some());
    assert!(harness.query_by_label("as imported").is_some());
    // The working state against the head: the same.
    harness.get_by_label("Changes").click();
    harness.run();
    harness.get_by_label("Compare").click();
    harness.run();
    assert!(harness.query_by_label_contains("no differences").is_some());
}

/// Criteria › Bimetallic conductor model: bird cage for the line, one
/// command (undoable), every section solved again.
#[test]
fn the_bimetallic_model_is_chosen_for_the_line() {
    let model = synthetic_project("bimetallic");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    crate::tests::line_menu(&mut harness, "Criteria");
    harness.run();
    harness.get_by_label("Bimetallic conductor model…").click();
    harness.run();
    harness
        .get_by_label("The outer strands take no compression (bird cage)")
        .click();
    harness.run();
    harness.get_by_label("OK").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.bimetallic_window.is_none());
    assert_eq!(
        r.model.line.bimetallic.behavior,
        ohl_cables::BimetallicBehavior::BirdCage
    );
    // Kept in the project: the session's line has it.
    let e = r.model.editing.as_ref().unwrap();
    assert_eq!(
        e.session.line().bimetallic.behavior,
        ohl_cables::BimetallicBehavior::BirdCage
    );
    // Undone like any edit.
    r.model.undo().unwrap();
    assert!(r.model.line.bimetallic.is_default());
}

/// A transverse Mercator projection centred on the synthetic line's origin
/// (invented, for the tests).
pub(super) const LOCAL_TM: &str =
    "+proj=tmerc +lat_0=46 +lon_0=8 +k=1 +x_0=0 +y_0=0 +ellps=GRS80 +units=m +no_defs";

/// The coordinate-system picker: a code typed whole is chosen, words find
/// a system by its name, a row shows code, name and unit, Enter takes
/// the first row.
#[test]
fn the_coordinate_system_picker_searches() {
    let mut h = Harness::new_ui_state(
        |ui, p: &mut crate::crs::Picker| p.ui(ui, "test"),
        crate::crs::Picker::new(""),
    );
    h.run();
    h.get_by(|n| n.role() == egui::accesskit::Role::TextInput)
        .focus();
    h.run();
    h.event(egui::Event::Text("EPSG:2056".into()));
    h.run();
    assert_eq!(h.state().spec, "EPSG:2056", "a code typed whole is chosen");
    let lv95 = ohl_crs::known_code(2056).unwrap();
    let row = crate::crs::row_text(&lv95);
    assert!(
        row.contains("2056") && row.contains(lv95.name) && row.ends_with("·  m"),
        "{row}"
    );
    h.get_by_label(&row);
    // Words of the name: a row clicked is chosen.
    let utm = ohl_crs::known_code(32632).unwrap();
    h.state_mut().filter = utm.name.to_lowercase();
    h.run();
    h.get_by_label(&crate::crs::row_text(&utm)).click();
    h.run();
    assert_eq!(h.state().spec, "EPSG:32632");
    // Enter in the search takes the first row.
    h.state_mut().filter = "lv95".into();
    h.run();
    let first = ohl_crs::search("lv95")[0].spec();
    h.get_by(|n| n.role() == egui::accesskit::Role::TextInput)
        .focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().spec, first);
    // Nothing found: nothing listed, the choice stays.
    h.state_mut().filter = "no such system at all".into();
    h.run();
    h.get_by_label_contains("0 systems listed");
    assert_eq!(h.state().spec, first);
}

#[test]
fn the_coordinate_system_is_defined_converted_and_the_project_reprojected() {
    let model = synthetic_project("crs");
    let file = model.sources.file.clone();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // Define: from the menu; the system typed as a proj4 string.
    crate::tests::line_menu(&mut harness, "Terrain");
    harness.run();
    harness.get_by_label("Coordinate system ⏵").click();
    harness.run();
    harness.get_by_label("Define…").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let d = r.crs.define.as_mut().unwrap();
        d.picker.category = crate::crs::Category::Proj4;
        d.picker.proj4 = LOCAL_TM.into();
        d.picker.spec = LOCAL_TM.into();
    }
    harness.run();
    harness.get_by_label("OK").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.crs.define.is_none());
    assert_eq!(r.model.line.crs, LOCAL_TM);
    let e = r.model.editing.as_ref().unwrap();
    assert_eq!(e.session.line().crs, LOCAL_TM, "kept in the project");
    // The calculator opens with the project's system.
    crate::tests::line_menu(&mut harness, "Terrain");
    harness.run();
    harness.get_by_label("Coordinate system ⏵").click();
    harness.run();
    harness
        .get_by_label("Coordinate system calculator…")
        .click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let c = r.crs.calculator.as_mut().unwrap();
    assert_eq!(c.from.spec, LOCAL_TM);
    c.input = "0 0 500\n\n# a note\n1000, 2000".into();
    c.compute();
    let out: Vec<&str> = c.output.lines().collect();
    assert_eq!(out[0], "8.000000000 46.000000000 500.0000", "{}", c.output);
    assert_eq!(&out[1..3], ["", "# a note"]);
    assert!(out[3].starts_with("8.01"), "{}", c.output);
    c.input = "1 2 3 4".into();
    c.compute();
    assert!(c.output.starts_with('—'), "{}", c.output);
    r.crs.calculator = None;
    harness.run();
    // Reproject into UTM 32N: a new project, this one unchanged.
    crate::tests::line_menu(&mut harness, "Terrain");
    harness.run();
    harness.get_by_label("Coordinate system ⏵").click();
    harness.run();
    harness.get_by_label("Reproject project…").click();
    harness.run();
    assert!(harness.state_mut().ready().unwrap().crs.reproject.is_some());
    let target = file.with_file_name("moved.ohl");
    std::fs::remove_file(&target).ok();
    {
        let s = ohl_session::Session::open(&file).unwrap();
        s.put_surface(
            "tester",
            "ground",
            "test",
            &[[0.0, 0.0, 400.0], [500.0, 0.0, 410.0], [0.0, 500.0, 420.0]],
            &[[0, 1, 2]],
        )
        .unwrap();
    }
    let mut store = ohl_pointcloud::Store::open(&file).unwrap();
    let pts = (0..50).map(|k| ohl_lidar::LidarPoint {
        x: k as f64 * 3.0,
        y: 10.0,
        z: 400.0,
        class: 2,
        intensity: 7,
        return_number: 1,
        number_of_returns: 1,
    });
    store
        .import_points(
            "lidar",
            LOCAL_TM,
            None,
            64.0,
            0.001,
            pts,
            &ohl_core::budget::Budget::new(),
        )
        .unwrap();
    drop(store);
    let (from, to) = (
        ohl_crs::Crs::parse(LOCAL_TM).unwrap(),
        ohl_crs::Crs::parse("EPSG:32632").unwrap(),
    );
    let report =
        crate::crs::reproject_file(&file, &target, &from, &to, "tester", &|_, _| {}).unwrap();
    assert!(report.contains("1 surface"), "{report}");
    let t = ohl_crs::Transformation::new(&from, &to, ohl_crs::Heights::Keep);
    let old = ohl_session::Session::open(&file).unwrap();
    let new = ohl_session::Session::open(&target).unwrap();
    assert_eq!(old.line().crs, LOCAL_TM, "the old project is not changed");
    assert_eq!(new.line().crs, "EPSG:32632");
    for (a, b) in old.line().structures.iter().zip(&new.line().structures) {
        let p = t.point(a.position).unwrap();
        assert!((p[0] - b.position[0]).hypot(p[1] - b.position[1]) < 1e-6);
        assert_eq!(p[2], b.position[2]);
    }
    let (points, _) = new.surface("ground").unwrap();
    assert!((points[0][0] - t.point([0.0, 0.0, 400.0]).unwrap()[0]).abs() < 1e-6);
    let store = ohl_pointcloud::Store::open(&target).unwrap();
    let cloud = store.cloud(Some("lidar")).unwrap();
    assert_eq!((cloud.points, cloud.crs.as_str()), (50, "EPSG:32632"));
    assert!(cloud.bounds[0][0] > 400_000.0, "{:?}", cloud.bounds);
    // Not again into an existing file.
    let r = harness.state_mut().ready().unwrap();
    let err = crate::crs::reproject_check_for_tests(&r.model, "EPSG:32632", &target);
    assert!(err.unwrap_err().contains("exists already"));
}

/// The height datum in Terrain › Coordinate system › Define…, next to
/// the coordinate system (kept as it is: the project's local system is
/// no cartographic one, and OK still takes the datum): a code that is no
/// number is said and OK is off; a name and a code set the project's
/// datum (one edit, kept in the project, undone as any edit), shown in
/// the menu, the window and the properties of the project.
#[test]
fn the_height_datum_is_defined_with_the_coordinate_system() {
    let model = synthetic_project("height-datum");
    let crs = model.line.crs.clone();
    assert!(ohl_crs::Crs::parse(&crs).is_err(), "{crs}");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h.get_by_label("height datum");
    h.get_by_label("not given");
    let open_define = |h: &mut Harness<'_, App>| {
        crate::tests::line_menu(h, "Terrain");
        h.run();
        h.get_by_label("Coordinate system ⏵").click();
        h.run();
        h.get_by_label("Define…").click();
        h.run();
    };
    open_define(&mut h);
    {
        let d = h.state_mut().ready().unwrap().crs.define.as_mut().unwrap();
        assert_eq!((d.datum_name.as_str(), d.datum_epsg.as_str()), ("", ""));
        d.datum_name = "LN02".into();
        d.datum_epsg = "LN".into();
    }
    h.run();
    h.get_by_label_contains("is not an EPSG code");
    h.get_by_label("OK").click();
    h.run();
    assert!(
        h.state_mut().ready().unwrap().crs.define.is_some(),
        "OK is off"
    );
    h.state_mut()
        .ready()
        .unwrap()
        .crs
        .define
        .as_mut()
        .unwrap()
        .datum_epsg = "EPSG:5728".into();
    h.run();
    h.get_by_label("On the sheets: LN02 (EPSG:5728)");
    h.get_by_label("OK").click();
    h.run();
    let r = h.state_mut().ready().unwrap();
    assert!(r.crs.define.is_none());
    let want = Some(ohl_line::HeightDatum {
        name: "LN02".into(),
        epsg: Some(5728),
    });
    assert_eq!(r.model.line.height_datum, want);
    assert_eq!(r.model.line.crs, crs, "the system kept");
    let e = r.model.editing.as_ref().unwrap();
    assert_eq!(e.session.line().height_datum, want, "kept in the project");
    h.run();
    h.get_by_label("LN02 (EPSG:5728)");
    // Shown again when the window opens.
    open_define(&mut h);
    h.get_by_label("Height datum now: LN02 (EPSG:5728)");
    {
        let r = h.state_mut().ready().unwrap();
        let d = r.crs.define.as_ref().unwrap();
        assert_eq!(
            (d.datum_name.as_str(), d.datum_epsg.as_str()),
            ("LN02", "5728")
        );
        r.crs.define = None;
    }
    // Undone as any edit.
    let r = h.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Undo));
    assert_eq!(r.model.line.height_datum, None);
}

#[test]
#[ignore = "writes images of the coordinate system windows to OHL_SHOTS (a look by eye)"]
fn coordinate_system_window_images() {
    let Ok(dir) = ohl_core::env::var("OHL_SHOTS") else {
        return;
    };
    let model = synthetic_project("crs-shots");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let shot = |h: &mut Harness<'_, App>, name: &str| {
        h.run();
        h.render()
            .unwrap()
            .save(format!("{dir}/{name}.png"))
            .unwrap();
    };
    {
        let r = harness.state_mut().ready().unwrap();
        let mut p = crate::crs::Picker::new("EPSG:2056");
        p.filter = "LV95".into();
        let mut d = crate::crs::Define::new(&r.model);
        d.picker = p;
        d.datum_name = "LN02".into();
        d.datum_epsg = "5728".into();
        r.crs.define = Some(d);
    }
    shot(&mut harness, "define");
    {
        let r = harness.state_mut().ready().unwrap();
        r.crs.define = None;
        let mut c = crate::crs::Calculator::new(&r.model);
        c.from = crate::crs::Picker::new(LOCAL_TM);
        c.input = "0 0 500\n1000 2000".into();
        c.compute();
        r.crs.calculator = Some(c);
    }
    shot(&mut harness, "calculator");
    {
        let r = harness.state_mut().ready().unwrap();
        r.crs.calculator = None;
        r.crs.reproject = Some(crate::crs::Reproject::new());
    }
    shot(&mut harness, "reproject");
}
