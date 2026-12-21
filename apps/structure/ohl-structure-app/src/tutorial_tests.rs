// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The two tutorials "Design a lattice pylon from nothing" and "Design a
//! pole from nothing" (docs/tutorial/structure-lattice.md and
//! structure-pole.md), done step by step: a change that breaks a step of
//! theirs fails here.
//!
//! **The pictures, all in one run**: with `OHL_RENDER_PNG` set to a folder
//! (and a GPU) each moment in [`IMAGES`] is saved there as `<name>.png`
//! (docs/images/tutorial-structure/; made as `USER=tester`), and the two
//! finished structures as `tutorial-pylon.ohls` and `tutorial-pole.ohls`
//! (examples/tutorial-structures/):
//!
//! ```text
//! USER=tester OHL_RENDER_PNG=/some/folder cargo test --release \
//!     -p ohl-structure-app tutorial_tests
//! ```
//!
//! The joints of the pylon are laid out in that run only (half a minute);
//! without pictures its members alone are created.
//!
//! What the harness cannot do is done through the function the window
//! calls, said where: the file dialogs, and the long forms (a generator's
//! table, a load case), whose own tests are elsewhere.

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structure_edit::body::{
    Bracing, Crossarm, Generator, Kind, Panels, Peak, Plan, Redundants,
};
use ohl_structures::Detail;

use crate::app::StructureApp;
use crate::layout::Panel;
use crate::start::{NewStructure, Source};
use crate::tests::{menu, press};

/// Every picture of the two tutorials, in their order.
const IMAGES: &[&str] = &[
    "pylon-new",
    "pylon-points",
    "pylon-body",
    "pylon-load-case",
    "pylon-create",
    "pylon-results",
    "pylon-joints",
    "pole-describe",
    "pole-design",
    "pole-load-case",
    "pole-results",
    "pole-wood",
];

/// The pylon's panels (step 3): their tops, m; a width at the top; the
/// lower two with redundants.
const PANELS: [(f64, Option<f64>, bool); 10] = [
    (5.0, None, true),
    (9.5, None, true),
    (13.5, None, false),
    (17.0, None, false),
    (20.0, None, false),
    (22.0, Some(1.6), false),
    (23.5, Some(1.6), false),
    (26.0, None, false),
    (28.0, None, false),
    (30.0, None, false),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn examples() -> PathBuf {
    root().join("examples/tutorial-structures")
}

/// The folder the pictures go to, when they are made.
fn rendering() -> Option<PathBuf> {
    ohl_core::env::var_os("OHL_RENDER_PNG")
        .filter(|_| ohl_render::headless_device().is_ok())
        .map(PathBuf::from)
}

/// The window as `<name>.png` (`rect`: that part of it, points).
fn shot(h: &mut Harness<'static, StructureApp>, name: &str, rect: Option<egui::Rect>) {
    assert!(IMAGES.contains(&name), "{name}: in IMAGES");
    let Some(dir) = rendering() else {
        return;
    };
    h.event(egui::Event::PointerGone);
    h.run_steps(4);
    let image = h.render().unwrap();
    let all = h.ctx.content_rect();
    let k = image.width() as f32 / all.width();
    let r = rect.unwrap_or(all).intersect(all);
    let (x, y) = ((r.left() * k) as u32, (r.top() * k) as u32);
    let (w, t) = ((r.width() * k) as u32, (r.height() * k) as u32);
    image::imageops::crop_imm(&image, x, y, w, t)
        .to_image()
        .save(dir.join(format!("{name}.png")))
        .unwrap();
}

/// The left half and the 3D view below the menu are the whole window: a
/// picture without its lowest line (messages name the folder).
fn above_the_message(h: &Harness<'static, StructureApp>) -> Option<egui::Rect> {
    let all = h.ctx.content_rect();
    Some(egui::Rect::from_min_max(
        all.min,
        egui::pos2(all.right(), all.bottom() - 24.0),
    ))
}

/// The start page of the program, in a window of 1200 × 800 points.
fn start_page() -> Harness<'static, StructureApp> {
    let mut b = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .with_max_steps(8);
    if ohl_render::headless_device().is_ok() {
        b = b.wgpu();
    }
    let mut h = b.build_eframe(|cc| StructureApp::new(cc.wgpu_render_state.clone()));
    h.run();
    h
}

/// Step 1 of both: **New structure…**, the template, the id and the name,
/// **Create…** (the file dialog's answer given here). The folder and the
/// file.
fn new_from(
    h: &mut Harness<'static, StructureApp>,
    template: &str,
    id: &str,
    name: &str,
    picture: Option<&str>,
) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-{id}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    h.get_by_label("New structure…").click();
    h.run();
    let radio = h
        .state()
        .new_structure
        .as_ref()
        .unwrap()
        .templates
        .iter()
        .find(|t| t.1 == template)
        .map(|t| format!("Template {}: {}", t.1, t.2))
        .expect("a shipped template");
    h.get_by_label(&radio).click();
    h.run();
    let n = h.state_mut().new_structure.as_mut().unwrap();
    n.id = id.into();
    n.name = name.into();
    h.run();
    assert!(matches!(
        h.state().new_structure.as_ref().unwrap().source,
        Source::Template(..)
    ));
    if let Some(p) = picture {
        // The window alone, the shipped templates named from OpenOHL's
        // folder (the window shows where the chosen one is).
        let kept = h.state().new_structure.clone().unwrap();
        let n = h.state_mut().new_structure.as_mut().unwrap();
        let short = |p: &Path| {
            Path::new("libraries/structure-templates").join(p.file_name().unwrap_or_default())
        };
        for t in &mut n.templates {
            t.0 = short(&t.0);
        }
        if let Source::Template(p, _) = &mut n.source {
            *p = short(p);
        }
        h.run();
        shot(
            h,
            p,
            Some(egui::Rect::from_min_max(
                egui::pos2(14.0, 14.0),
                egui::pos2(478.0, 494.0),
            )),
        );
        h.state_mut().new_structure = Some(kept);
    }
    let path = dir.join(format!("{id}.ohls"));
    let n: NewStructure = h.state_mut().new_structure.take().unwrap();
    h.state_mut().create_structure(&path, &n).unwrap();
    h.run();
    assert!(dir.join("Sections/example-sections.ohlsec").is_file());
    // The example bolts and the series of angles beside it (a new
    // structure brings them, or File › Import does).
    for (kind, into, file) in [
        ("sections", "Sections", "example-angles.ohlsec"),
        ("bolts", "Bolts", "example-bolts.ohlb"),
    ] {
        let to = dir.join(into);
        std::fs::create_dir_all(&to).unwrap();
        std::fs::copy(
            root().join("libraries").join(kind).join(file),
            to.join(file),
        )
        .unwrap();
    }
    h.state_mut().open(&path);
    h.run();
    path
}

/// File › Import › Load cases…, the file chosen.
fn import_cases(h: &mut Harness<'static, StructureApp>, file: &str) {
    let f = h.state_mut().file.as_mut().unwrap();
    crate::load_cases_tab::import_recipes(f, &examples().join(file)).unwrap();
    h.run();
}

/// The load case editor's window closed (its ✕), the view free again.
fn close_editor(h: &mut Harness<'static, StructureApp>) {
    crate::layout::close_panel(&mut h.state_mut().dock, Panel::LoadRecipes);
    h.run();
    assert!(!h.state().is_open(Panel::LoadRecipes));
}

/// Results › Run the cases, awaited.
fn run_cases(h: &mut Harness<'static, StructureApp>) {
    h.state_mut().focus(Panel::Results);
    let ctx = h.ctx.clone();
    assert!(h.state_mut().run_results(&ctx), "the cases can run");
    for _ in 0..1200 {
        h.step();
        if !h.state().results.running() && h.state().results.run().is_some() {
            h.run_steps(3);
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("no results");
}

/// The largest usage of the members (or the pole) over the run's cases,
/// with what governs.
fn largest(h: &Harness<'static, StructureApp>) -> (f64, String) {
    let run = h.state().results.run().expect("a run");
    assert!(run.cases.len() >= 2);
    run.cases
        .iter()
        .map(|c| match (&c.pole, &c.fe) {
            (Some(Ok(p)), _) => (p.usage, format!("{}: {}", c.name, p.governs)),
            // (The joints not finished fail, as the page says.)
            (_, Some(Ok(r))) => {
                let g = r.governing().expect("a member checked");
                (g.usage.expect("a usage"), c.name.clone())
            }
            _ => panic!("{}: not solved", c.name),
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
}

/// The finished structure beside the pictures, for
/// examples/tutorial-structures/.
fn keep(h: &Harness<'static, StructureApp>, name: &str) {
    if let Some(dir) = rendering() {
        std::fs::write(
            dir.join(format!("{name}.ohls")),
            h.state().file.as_ref().unwrap().text(),
        )
        .unwrap();
    }
}

#[test]
fn a_lattice_pylon_from_nothing() {
    // Step 1: the file from the template.
    let mut h = start_page();
    let _path = new_from(
        &mut h,
        "delta-1c",
        "tutorial-pylon",
        "Tutorial pylon",
        Some("pylon-new"),
    );
    // Step 2: its points, strings and set numbers.
    menu(&mut h, "Geometry", "Points & strings");
    {
        let t = h.state().file.as_ref().unwrap().structure();
        assert_eq!(t.detail(), Detail::Stick);
        let g = ohl_structure_edit::geometry::geometry(t, &Default::default());
        let at = |l: &str| {
            let p = g.points.iter().find(|p| p.0 == l).unwrap().1;
            [p[0], p[2]]
        };
        assert_eq!(
            [at("A-L1"), at("A-L2"), at("A-L3"), at("A-E1")],
            [[-5.0, 22.0], [4.0, 28.0], [5.0, 22.0], [0.0, 34.0]]
        );
        assert_eq!(t.sets().len(), 4);
    }
    let r = above_the_message(&h);
    shot(&mut h, "pylon-points", r);
    // Step 3: legs and panels, crossarms, peak (Body › Generators; the
    // forms' values given here), and the feet.
    let body = Generator {
        id: "body".into(),
        kind: Kind::Panels(Panels {
            bottom: None,
            feet: [5.0; 2],
            waist: [1.6; 2],
            panels: PANELS
                .iter()
                .map(|&(top, width, two)| ohl_structure_edit::body::Panel {
                    top,
                    bracing: Bracing::X,
                    horizontal: true,
                    width: width.map(|w| [w; 2]),
                    redundants: if two {
                        Redundants::One
                    } else {
                        Redundants::None
                    },
                    plan: Plan::default(),
                })
                .collect(),
            plan_auto: Plan::X,
        }),
    };
    let arms = Generator {
        id: "arms".into(),
        kind: Kind::Crossarm(Crossarm {
            points: ["A-L1", "A-L2", "A-L3"].map(String::from).to_vec(),
            ..Crossarm::default()
        }),
    };
    let peak = Generator {
        id: "peak".into(),
        kind: Kind::Peak(Peak {
            points: vec!["A-E1".into()],
            height: 4.0,
        }),
    };
    for g in [body, arms, peak] {
        let f = h.state_mut().file.as_mut().unwrap();
        f.edit(&format!("generator {}", g.id), |doc, t| {
            ohl_structure_edit::apply(doc, t, &g)
        })
        .unwrap();
        h.run();
    }
    // (The window builds the body again after the arms: its plan bracing
    // at their levels.)
    let f = h.state_mut().file.as_mut().unwrap();
    f.edit("rebuild body", |doc, t| {
        ohl_structure_edit::rebuild(doc, t, "body")
    })
    .unwrap();
    h.run();
    menu(&mut h, "Design", "Support the feet (pinned)");
    h.state_mut().focus(Panel::Generators);
    h.run();
    {
        let t = h.state().file.as_ref().unwrap().structure();
        assert_eq!((t.nodes.len(), t.members.len()), (64, 224));
        assert_eq!(t.detail(), Detail::Outline);
        assert_eq!(t.nodes.iter().filter(|n| n.support.is_some()).count(), 4);
    }
    let r = above_the_message(&h);
    shot(&mut h, "pylon-body", r);
    // Step 4: the load cases, before the steel.
    import_cases(&mut h, "pylon-load-cases.ohlslc");
    menu(&mut h, "Loads", "Load case editor");
    let r = above_the_message(&h);
    shot(&mut h, "pylon-load-case", r);
    close_editor(&mut h);
    assert_eq!(h.state().loads.recipes().unwrap().len(), 3);
    // Step 5: every member's cross-section, and its joints.
    menu(&mut h, "Design", "Create the members from the outline…");
    h.run_steps(2);
    let joints = rendering().is_some();
    if joints {
        press(&mut h, "5. Level 2 to 4: lay out the joints too");
        press(&mut h, "Lay out the joints too (level 2 to 4)");
        press(&mut h, "Orient angles before each layout");
        h.state_mut().create_window.as_mut().unwrap().rounds = 1;
        h.get_by_label("Create and lay out the joints").click();
        h.run_steps(2);
    } else {
        h.get_all_by_label("Create the members")
            .last()
            .unwrap()
            .click();
        h.run_steps(2);
    }
    for _ in 0..6000 {
        h.step();
        let w = h.state().create_window.as_ref().unwrap();
        assert!(w.error.is_none(), "{:?}", w.error);
        if w.result.is_some() && !joints || w.level4.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    h.run_steps(4);
    // Apply is in sight on a screen of this size, whatever the result.
    let apply = h
        .get_all_by_label_contains("Apply (")
        .last()
        .unwrap()
        .rect();
    assert!(h.ctx.content_rect().contains_rect(apply), "{apply:?}");
    shot(&mut h, "pylon-create", None);
    if joints {
        let w = h.state().create_window.as_ref().unwrap();
        let r = &w.level4.as_ref().unwrap().run;
        let best = &r.rounds[r.best];
        println!(
            "joints whole {} of {}, steel {:.0} kg",
            best.whole,
            best.whole + best.left,
            best.mass
        );
        assert!(best.whole > 0);
        press(&mut h, "Apply (the best round)");
    } else {
        let w = h.state().create_window.as_ref().unwrap();
        let n = w.accepted.len();
        assert_eq!(w.result.as_ref().unwrap().creation.left_bare(), 0);
        press(&mut h, &format!("Apply ({n} group(s))"));
    }
    h.run_steps(2);
    assert!(h.state().create_window.is_none());
    assert!(
        h.state()
            .file
            .as_ref()
            .unwrap()
            .structure()
            .detail()
            .is_design()
    );
    // Step 6: the calculation; no member over 100 %.
    run_cases(&mut h);
    let r = above_the_message(&h);
    shot(&mut h, "pylon-results", r);
    let (usage, what) = largest(&h);
    println!("pylon: {:.1} % ({what})", usage * 100.0);
    assert!(usage > 0.3 && usage < 1.0, "{usage} {what}");
    if joints {
        // Step 8: what is left at the joints.
        h.state_mut().focus(Panel::JointDetails);
        h.run_steps(4);
        let r = above_the_message(&h);
        shot(&mut h, "pylon-joints", r);
    }
    keep(&h, "tutorial-pylon");
}

#[test]
fn a_pole_from_nothing() {
    use ohl_structure_edit::pole as pole_edit;
    // Step 1.
    let mut h = start_page();
    let _path = new_from(&mut h, "pole-1c", "tutorial-pole", "Tutorial pole", None);
    // Step 2: its outline; the program is on Body › Pole.
    menu(&mut h, "Body", "Pole");
    h.get_by_label("Describe the pole").click();
    h.run();
    let r = above_the_message(&h);
    shot(&mut h, "pole-describe", r);
    // Step 3: steel, a shaft of the library: its shape and its width at
    // the ground follow, its top typed.
    menu(&mut h, "Design", "Pole design");
    let f = h.state_mut().file.as_mut().unwrap();
    f.edit("pole material", |doc, _| {
        pole_edit::set_field(doc, "material", "steel")
    })
    .unwrap();
    f.edit("pole section", |doc, t| {
        pole_edit::set_section(doc, t, "POLE-12-430", Some(12), 0.43)
    })
    .unwrap();
    h.run();
    h.get_by_label("Level 3 — full design");
    // (Its yield stress and its elasticity.)
    assert_eq!(
        h.get_all_by_label("the cross-section's material's").count(),
        2
    );
    let r = above_the_message(&h);
    shot(&mut h, "pole-design", r);
    // Step 4: the load cases.
    import_cases(&mut h, "pole-load-cases.ohlslc");
    menu(&mut h, "Loads", "Load case editor");
    let r = above_the_message(&h);
    shot(&mut h, "pole-load-case", r);
    close_editor(&mut h);
    // Step 5: the check, by the steel pole's code.
    run_cases(&mut h);
    let r = above_the_message(&h);
    shot(&mut h, "pole-results", r);
    let (steel, what) = largest(&h);
    println!("steel pole: {:.1} % ({what})", steel * 100.0);
    assert!(steel > 0.3 && steel < 1.0, "{steel} {what}");
    assert!(!what.contains("NOT ON THE SAFE SIDE"), "{what}");
    keep(&h, "tutorial-pole");
    // Step 7: the same pole in wood, by its strength class.
    let f = h.state_mut().file.as_mut().unwrap();
    f.edit("pole section", |doc, t| {
        pole_edit::set_section(doc, t, "", None, 0.0)
    })
    .unwrap();
    f.edit("a wood pole", |doc, _| {
        pole_edit::set_shape(doc, ohl_structures::PoleShape::Round, 0);
        for (k, v) in [
            ("material", "wood"),
            ("wall", "solid"),
            ("strength_class", "C24"),
            ("moisture_class", "3"),
        ] {
            pole_edit::set_field(doc, k, v)?;
        }
        Ok::<(), String>(())
    })
    .unwrap();
    h.run();
    h.state_mut().focus(Panel::PoleDesign);
    h.run();
    h.get_by_label("Level 3 — full design, without the pole's elasticity");
    let r = above_the_message(&h);
    shot(&mut h, "pole-wood", r);
    h.get_by_label("take…").click();
    h.run();
    h.get_by_label_contains("GPa — C24").click();
    h.run();
    run_cases(&mut h);
    let (wood, what) = largest(&h);
    println!("wood pole: {:.1} % ({what})", wood * 100.0);
    assert!(wood > steel, "a solid C24 pole of the same outline fails");
}

/// The finished structures shipped with the tutorials read, stand at level
/// 3 with every member's cross-section in the libraries beside them, and
/// their load cases are the tutorials'.
#[test]
fn the_finished_structures_are_shipped() {
    for (file, cases) in [
        ("tutorial-pylon.ohls", "pylon-load-cases.ohlslc"),
        ("tutorial-pole.ohls", "pole-load-cases.ohlslc"),
    ] {
        let path = examples().join(file);
        let f = ohl_structure_edit::StructureFile::open(&path).unwrap();
        assert!(f.structure().detail().is_design(), "{file}");
        let text = std::fs::read_to_string(examples().join(cases)).unwrap();
        let shipped = ohl_structure_loads::StructureLoadCases::parse(&text).unwrap();
        let own: Vec<String> = ohl_structure_edit::load_cases(f.doc())
            .into_iter()
            .map(|c| c.get("name").to_owned())
            .collect();
        let names: Vec<String> = shipped.cases.iter().map(|c| c.name.clone()).collect();
        assert_eq!(own, names, "{file}");
    }
}

/// Every picture the two pages show is made here and is there, and every
/// one made is shown.
#[test]
fn every_picture_is_made_here() {
    let docs = root().join("docs");
    let folder = docs.join("images/tutorial-structure");
    let mut shown = std::collections::BTreeSet::new();
    for page in ["structure-lattice.md", "structure-pole.md", "index.md"] {
        let text = std::fs::read_to_string(docs.join("tutorial").join(page)).unwrap();
        for (k, m) in text.match_indices("images/tutorial-structure/") {
            let rest = &text[k + m.len()..];
            let end = rest.find(".png").expect("a .png");
            assert!(folder.join(&rest[..end + 4]).is_file(), "{}", &rest[..end]);
            shown.insert(rest[..end].to_owned());
        }
    }
    let made: std::collections::BTreeSet<String> = IMAGES.iter().map(|s| (*s).into()).collect();
    assert_eq!(shown, made);
}
