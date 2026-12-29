// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The two tutorials "Design a lattice pylon from nothing" and "Design a
//! pole from nothing" (docs/tutorial/structure-lattice.md and
//! structure-pole.md), done step by step with the buttons a person uses:
//! a change that breaks a step of theirs fails here, and the numbers the
//! pages give are those measured here.
//!
//! **The pictures, all in one run**: with `OHL_RENDER_PNG` set to a folder
//! (and a GPU) each moment in [`IMAGES`] is saved there as `<name>.png`
//! (docs/images/tutorial-structure/; made as `USER=tester`), and the two
//! finished structures as `tutorial-pylon.ohls` and `tutorial-pole.ohls`
//! (examples/tutorial-structures/):
//!
//! ```text
//! USER=tester OHL_RENDER_PNG=/some/folder cargo test --release \
//!     -p ohl-structure-app tutorial_tests -- --nocapture
//! ```
//!
//! What the harness cannot do is done through the function the window
//! calls, said where: the file dialogs, and the values typed into a form.

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;
use ohl_structure_link::joint_kinds_near::{KindRow, NEAR_DEG, kind_rows};
use ohl_structures::Detail;

use crate::app::StructureApp;
use crate::layout::Panel;
use crate::start::{NewStructure, Source};
use crate::tests::press;

/// Every picture of the two tutorials, in their order.
const IMAGES: &[&str] = &[
    "pylon-new",
    "pylon-body",
    "pylon-loads",
    "pylon-steps",
    "pylon-create",
    "pylon-results",
    "pylon-layout",
    "pylon-kinds",
    "pylon-paste",
    "pole-new",
    "pole-describe",
    "pole-design",
    "pole-loads",
    "pole-results",
    "pole-wood",
];

/// The pylon's dimensions in New structure (m; invented).
const PYLON: &[(&str, f64)] = &[
    ("lower_level", 22.0),
    ("lower_half", 5.0),
    ("upper_level", 28.0),
    ("upper_across", 4.0),
    ("peak", 34.0),
];

/// What steps 6 and 7 of the lattice page say, measured here: kinds of
/// joint, joints, laid out whole by Lay out joints, detailed (every end
/// with its connection, no hand detail asked), kinds without any detail
/// (one joint of each by hand), joints without a detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct JointsLeft {
    kinds: usize,
    joints: usize,
    whole: usize,
    detailed: usize,
    kinds_by_hand: usize,
    joints_left: usize,
}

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
    // (A notice of a temporary folder says nothing to the reader.)
    h.state_mut().message = None;
    h.state_mut()
        .notices
        .items
        .retain(|n| !n.text.contains("/T/"));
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

/// The window titled `title`, with a margin, for [`shot`].
fn window(h: &Harness<'static, StructureApp>, title: &str) -> Option<egui::Rect> {
    crate::tool_window_tests::window_rect(h, title).map(|r| r.expand(6.0))
}

/// The whole window without its lowest line (messages name the folder).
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

/// Step 1 of both: **New structure…**, the shape, its dimensions, the id
/// and the name, **Create…** (the file dialog's answer given here). The
/// file.
fn new_from(
    h: &mut Harness<'static, StructureApp>,
    template: &str,
    sizes: &[(&str, f64)],
    (id, name): (&str, &str),
    picture: &str,
) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-{id}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    h.get_by_label("New structure…").click();
    h.run();
    let shape = h
        .state()
        .new_structure
        .as_ref()
        .unwrap()
        .templates
        .iter()
        .find(|t| t.1 == template)
        .map(|t| t.2.clone())
        .expect("a shipped template");
    h.get_by_label(&shape).click();
    h.run();
    {
        let n = h.state_mut().new_structure.as_mut().unwrap();
        assert!(matches!(n.source, Source::Template(..)));
        let s = n.sizes.as_mut().expect("its dimensions");
        for (k, v) in sizes {
            assert!(s.values.dimensions.contains_key(*k), "{k}");
            s.values.dimensions.insert((*k).into(), *v);
        }
        n.id = id.into();
        n.name = name.into();
        assert!(n.examples, "the examples ticked");
    }
    h.run_steps(3);
    h.get_by_label("Front view");
    let r = window(h, "New structure");
    shot(h, picture, r);
    let path = dir.join(format!("{id}.ohls"));
    let n: NewStructure = h.state_mut().new_structure.take().unwrap();
    h.state_mut().create_structure(&path, &n).unwrap();
    h.run_steps(3);
    for f in [
        "Sections/example-sections.ohlsec",
        "Sections/example-angles.ohlsec",
        "Bolts/example-bolts.ohlb",
    ] {
        assert!(dir.join(f).is_file(), "{f}");
    }
    path
}

/// The header's **Next: …** button, which must say `what`.
fn next(h: &mut Harness<'static, StructureApp>, what: &str) {
    h.get_by_label(&format!("Next: {what}")).click();
    h.run_steps(3);
}

/// The Design steps' button `button` of step `title` (unfolded first).
fn step_button(h: &mut Harness<'static, StructureApp>, title: &str, button: &str) {
    h.state_mut().focus(Panel::Level);
    h.run_steps(3);
    if h.query_by_label(button).is_none() {
        h.get_all_by_label_contains(&format!(". {title}"))
            .next()
            .unwrap_or_else(|| panic!("no step {title}"))
            .click();
        h.run_steps(3);
    }
    h.get_by_label(button).click();
    h.run_steps(3);
}

/// The Design steps as they stand, printed.
fn print_steps(h: &mut Harness<'static, StructureApp>) {
    let ctx = h.ctx.clone();
    for s in h.state_mut().design_steps(&ctx).iter() {
        println!("  step {} {:?}: {}", s.title, s.status, s.detail);
        for i in &s.items {
            println!("    {i:?}");
        }
    }
}

/// File › Import › Load cases…, the file chosen.
fn import_cases(h: &mut Harness<'static, StructureApp>, file: &str) {
    let f = h.state_mut().file.as_mut().unwrap();
    crate::load_cases_tab::import_recipes(f, &examples().join(file)).unwrap();
    h.run();
}

/// Loads without a line: the wind on wires of `rows` (weight N/m, width
/// m, tension N), their spans (wind, weight; m), 950 Pa; both sides. Its picture `picture`.
fn wind_without_a_line(
    h: &mut Harness<'static, StructureApp>,
    rows: &[(f64, f64, f64)],
    [wind_span, weight_span]: [f64; 2],
    picture: &str,
) {
    {
        let w = h
            .state_mut()
            .hand_loads
            .as_mut()
            .expect("Loads without a line");
        assert_eq!(w.rows.len(), rows.len(), "{:?}", w.rows);
        assert!(w.both_sides);
        w.wind = 950.0;
        for (r, &(weight, width, tension)) in w.rows.iter_mut().zip(rows) {
            r.wire.weight = weight;
            r.wire.width = width;
            r.wire.wind_span = wind_span;
            r.wire.weight_span = weight_span;
            r.wire.tension = tension;
        }
    }
    h.run_steps(3);
    let r = window(h, crate::hand_loads::TITLE);
    shot(h, picture, r);
    press(h, "Add the two cases");
    h.get_by_label_contains("Added: Wind, from the left; Wind, from the right");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().hand_loads.is_none());
}

/// Runs the cases (the header's next step) and waits for them.
fn run_cases(h: &mut Harness<'static, StructureApp>) {
    next(h, "Calculate");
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
/// with what governs; the joints apart.
fn largest(h: &Harness<'static, StructureApp>) -> (f64, String) {
    let run = h.state().results.run().expect("a run");
    assert!(run.cases.len() >= 2);
    run.cases
        .iter()
        .map(|c| match (&c.pole, &c.fe) {
            (Some(Ok(p)), _) => (p.usage, format!("{}: {}", c.name, p.governs)),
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

/// The kinds of joint as Joints to detail lists them.
fn kinds(h: &mut Harness<'static, StructureApp>) -> Vec<KindRow> {
    let d = h.state_mut().joint_details().expect("the joints read");
    let d = d.as_ref().as_ref().expect("the joints read").clone();
    let t = h.state().file.as_ref().unwrap().structure();
    kind_rows(t, &d, NEAR_DEG, true)
}

/// What Ctrl/Cmd+C put on the clipboard.
fn copied(h: &mut Harness<'static, StructureApp>) -> String {
    h.step();
    h.input_mut().events.push(egui::Event::Copy);
    h.step();
    h.output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(s) => Some(s.clone()),
            _ => None,
        })
        .expect("nothing copied")
}

#[test]
fn a_lattice_pylon_from_nothing() {
    // Step 1: the shape and its dimensions.
    let mut h = start_page();
    new_from(
        &mut h,
        "delta-1c",
        PYLON,
        ("tutorial-pylon", "Tutorial pylon"),
        "pylon-new",
    );
    {
        let t = h.state().file.as_ref().unwrap().structure();
        assert_eq!(t.detail(), Detail::Stick);
        assert_eq!(t.sets().len(), 4);
    }
    // Step 2: the body from the attachment points.
    next(&mut h, "Propose the body…");
    crate::proposal_ui_tests::wait_for_answer(&mut h);
    {
        let w = h.state().body_window.as_ref().unwrap();
        assert!(matches!(w.stands(), Some(Ok(()))), "it stands");
        assert!(w.plan.as_ref().unwrap().pin_feet);
    }
    let r = above_the_message(&h);
    shot(&mut h, "pylon-body", r);
    h.get_by_label("Apply").click();
    h.run_steps(4);
    assert!(h.state().body_window.is_none());
    let (joints, members) = {
        let t = h.state().file.as_ref().unwrap().structure();
        assert_eq!(t.detail(), Detail::Outline);
        assert_eq!(t.nodes.iter().filter(|n| n.support.is_some()).count(), 4);
        (t.nodes.len(), t.members.len())
    };
    println!("body: {joints} joints, {members} members");
    // Step 3: the loads, without a line: the wind on the wires from their
    // spans; ice and a broken wire from the shipped file.
    next(&mut h, "Loads without a line…");
    wind_without_a_line(
        &mut h,
        &[(16.0, 0.030, 30e3), (6.0, 0.016, 15e3)],
        [350.0, 420.0],
        "pylon-loads",
    );
    import_cases(&mut h, "pylon-load-cases.ohlslc");
    assert_eq!(h.state().loads.recipes().unwrap().len(), 4);
    // Step 4: the steel.
    h.state_mut().focus(Panel::Level);
    h.run_steps(3);
    let r = above_the_message(&h);
    shot(&mut h, "pylon-steps", r);
    next(&mut h, "Create the members…");
    assert!(h.state().create_window.is_some());
    assert!(!h.state().create_window.as_ref().unwrap().to_level_4);
    h.get_all_by_label("Create the members")
        .last()
        .unwrap()
        .click();
    h.run_steps(2);
    for _ in 0..6000 {
        h.step();
        let w = h.state().create_window.as_ref().unwrap();
        assert!(w.error.is_none(), "{:?}", w.error);
        if w.result.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    h.run_steps(6);
    // Apply is in sight on a screen of this size, whatever the result.
    let apply = h
        .get_all_by_label_contains("Apply (")
        .last()
        .unwrap()
        .rect();
    assert!(h.ctx.content_rect().contains_rect(apply), "{apply:?}");
    let r = window(&h, crate::create_window::CREATE_TITLE);
    shot(&mut h, "pylon-create", r);
    let (groups, steel_kg) = {
        let w = h.state().create_window.as_ref().unwrap();
        let c = &w.result.as_ref().unwrap().creation;
        assert_eq!(c.left_bare(), 0);
        println!("members: {:.0} kg", c.sizing.mass[1]);
        (w.accepted.len(), c.sizing.mass[1])
    };
    h.get_by_label(&format!("Apply ({groups} group(s))"))
        .click();
    h.run_steps(3);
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
    // Step 5: the calculation; no member over 100 %.
    run_cases(&mut h);
    let r = above_the_message(&h);
    shot(&mut h, "pylon-results", r);
    let (usage, what) = largest(&h);
    println!("pylon: {:.1} % ({what})", usage * 100.0);
    assert!(usage > 0.3 && usage < 1.0, "{usage} {what}");
    let (first_usage, first_case) = (usage, what);
    keep(&h, "tutorial-pylon");
    // Step 6: the joints, laid out in one window, the angles oriented
    // first.
    print_steps(&mut h);
    step_button(&mut h, "Joints", "Lay out joints…");
    assert!(h.state().layout_window.is_some());
    crate::layout_ui_tests::wait_apply(&mut h);
    let (whole, feet, part, left_as_is, wholes) = {
        let w = h.state().layout_window.as_ref().unwrap();
        let p = w.preview.as_ref().unwrap();
        let run = &p.run;
        // The window's own count, by the one rule of a whole joint (a foot
        // waits for its base detail and is counted apart).
        let c = p.counts;
        let (whole, part, left) = (c.whole, c.part, c.left);
        let ids: Vec<String> = run
            .laid_out()
            .filter(|o| o.whole())
            .map(|o| o.joint.clone())
            .collect();
        (whole, c.feet, part, left, ids)
    };
    println!(
        "layout: {whole} whole, {part} in part, {left_as_is} left; orient {:?}",
        h.state().layout_window.as_ref().unwrap().orient
    );
    // Apply writes the feet too (laid out but for their base).
    let laid = whole + feet + part;
    let r = window(&h, "Lay out joints");
    shot(&mut h, "pylon-layout", r);
    h.get_all_by_label_contains("Apply (")
        .next()
        .unwrap()
        .click();
    h.run_steps(3);
    assert!(h.state().layout_window.is_none());
    run_cases(&mut h);
    let (usage, what) = largest(&h);
    let state = h.state_mut().design_state().words();
    println!(
        "after the layout: members {:.1} % ({what}); {state}",
        usage * 100.0
    );
    print_steps(&mut h);
    assert!(usage < 1.0, "the members still pass: {usage} {what}");
    let not_passing = state
        .strip_prefix("calculated: ")
        .and_then(|s| s.strip_suffix(" joints not passing"))
        .unwrap_or_else(|| panic!("{state}"))
        .to_owned();
    // Step 7: Joints to detail: the kinds, how many of each are detailed.
    h.state_mut().focus(Panel::Joints);
    h.run_steps(3);
    h.get_by_label("Joints to detail").click();
    h.run_steps(6);
    let rows = kinds(&mut h);
    let summary = crate::joint_kinds_panel::summary(&rows);
    println!("{summary}");
    h.get_by_label(&summary);
    let r = above_the_message(&h);
    shot(&mut h, "pylon-kinds", r);
    for r in &rows {
        println!(
            "  {} ({}): {} of {} detailed",
            r.joints[0],
            r.what,
            r.detailed.len(),
            r.joints.len()
        );
    }
    let detailed: Vec<&String> = rows.iter().flat_map(|r| &r.detailed).collect();
    println!(
        "  whole, not counted detailed: {:?}",
        wholes
            .iter()
            .filter(|j| !detailed.contains(j))
            .collect::<Vec<_>>()
    );
    // No kind has a detail at some joints and none at others: no "Use …'s
    // at the others…" is offered (each kind left needs one joint by hand).
    assert!(h.query_by_label_contains("at the others…").is_none());
    let left = JointsLeft {
        kinds: rows.len(),
        joints: rows.iter().map(|r| r.joints.len()).sum(),
        whole,
        detailed: detailed.len(),
        // (The feet's kind waits for its base detail, not for a joint
        // detail: not counted here.)
        kinds_by_hand: rows
            .iter()
            .filter(|r| r.detailed.is_empty() && !r.to_do().is_empty())
            .count(),
        joints_left: rows.iter().map(|r| r.to_do().len()).sum(),
    };
    println!("joints: {left:?}");
    // Every kind left has none detailed: one joint of each by hand, the
    // rest copies of it.
    assert!(
        rows.iter()
            .all(|r| r.to_do().is_empty() || r.detailed.is_empty()),
        "a kind with a detail and joints without: Use at the others"
    );
    // Step 8: copy and paste: the upper arm's members onto the other side
    // of the body, drawn there before anything is written; left undone.
    let before = h.state().file.as_ref().unwrap().text();
    let (arm, root) = {
        let t = h.state().file.as_ref().unwrap().structure();
        let at: std::collections::BTreeMap<&str, [f64; 3]> = t
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n.point.map(|v| v.si())))
            .collect();
        let arm: Vec<&ohl_structures::structures::TypeMember> = t
            .members
            .iter()
            .filter(|m| {
                m.made_by.as_deref().is_some_and(|g| g.starts_with("arm"))
                    && m.nodes.iter().all(|n| at[n.as_str()][2] > 26.0)
            })
            .collect();
        // Where it meets the body, lowest and nearest first.
        let from = arm
            .iter()
            .flat_map(|m| &m.nodes)
            .filter(|n| n.starts_with("body-"))
            .map(|n| at[n.as_str()])
            .min_by(|a, b| a[2].total_cmp(&b[2]).then(a[1].total_cmp(&b[1])))
            .expect("the arm meets the body");
        let root = at
            .iter()
            .find(|(_, p)| {
                (p[0] - from[0]).abs() < 1e-6
                    && (p[1] - from[1]).abs() < 1e-6
                    && (p[2] - from[2]).abs() < 1e-6
            })
            .map(|(id, _)| (*id).to_owned())
            .expect("the joint where it meets the body");
        (
            arm.iter()
                .map(|m| Handle::Member(m.id.clone()))
                .collect::<Vec<_>>(),
            root,
        )
    };
    println!("arm: {} members, onto {root}", arm.len());
    h.state_mut().selected = arm;
    let clip = copied(&mut h);
    h.input_mut().events.push(egui::Event::Paste(clip));
    h.run_steps(3);
    // At the height of the joint clicked, turned half round: on the
    // other side.
    h.state_mut().selected = vec![Handle::Joint(root)];
    let settle = |h: &mut Harness<'static, StructureApp>| {
        // (Twice: a setting changed starts its try a frame later.)
        let t0 = std::time::Instant::now();
        for _ in 0..2 {
            let t = std::time::Instant::now();
            loop {
                h.step();
                if h.state().paste_window.as_ref().is_some_and(|w| w.settled()) {
                    break;
                }
                assert!(t.elapsed().as_secs() < 90, "the paste is never tried");
                std::thread::sleep(Duration::from_millis(20));
            }
            h.run_steps(3);
        }
        println!("paste tried in {:.1} s", t0.elapsed().as_secs_f64());
    };
    settle(&mut h);
    h.get_by_label("180°").click();
    settle(&mut h);
    h.get_by_label_contains("4 new member(s)");
    let r = above_the_message(&h);
    shot(&mut h, "pylon-paste", r);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    // The page says these numbers.
    let page = std::fs::read_to_string(root_page("structure-lattice.md")).unwrap();
    for said in [
        format!("{joints} joints and {members} members"),
        format!("{} kinds", left.kinds),
        format!("**{}** of the {} joints", left.whole, left.joints),
        format!("{} joints detailed", left.detailed),
        format!("**{}** kinds", left.kinds_by_hand),
        format!("**{}** joints", left.joints_left),
        format!("the other {} copies", left.joints_left - left.kinds_by_hand),
        format!("Apply ({groups} group(s))"),
        format!("about {:.1} t of steel", steel_kg / 1000.0),
        format!("{:.0} % in *{first_case}*", first_usage * 100.0),
        format!("Apply ({laid} joints)"),
        format!("calculated: {not_passing} joints not passing"),
    ] {
        assert!(page.contains(&said), "the page says {said:?}");
    }
}

fn root_page(name: &str) -> PathBuf {
    root().join("docs/tutorial").join(name)
}

#[test]
fn a_pole_from_nothing() {
    use ohl_structure_edit::pole as pole_edit;
    // Step 1.
    let mut h = start_page();
    new_from(
        &mut h,
        "pole-1c",
        &[],
        ("tutorial-pole", "Tutorial pole"),
        "pole-new",
    );
    // Step 2: its outline.
    assert_eq!(h.state_mut().focused(), Some(Panel::Pole));
    h.get_by_label("Describe the pole").click();
    h.run();
    let r = above_the_message(&h);
    shot(&mut h, "pole-describe", r);
    // Step 3: steel, a shaft of the library: its shape, its width at the
    // ground, its steel's yield stress, elasticity and density follow.
    next(&mut h, "Pole design");
    assert_eq!(h.state_mut().focused(), Some(Panel::PoleDesign));
    let f = h.state_mut().file.as_mut().unwrap();
    f.edit("pole material", |doc, _| {
        pole_edit::set_field(doc, "material", "steel")
    })
    .unwrap();
    f.edit("pole section", |doc, t| {
        pole_edit::set_section(doc, t, "POLE-12-430", Some(12), 0.43)
    })
    .unwrap();
    h.run_steps(3);
    h.get_by_label("Level 3 — full design");
    assert!(h.query_by_label_contains("NOT ON THE SAFE SIDE").is_none());
    assert!(h.query_by_label_contains("ot on the safe side").is_none());
    let r = above_the_message(&h);
    shot(&mut h, "pole-design", r);
    // Step 4: the load cases.
    next(&mut h, "Loads without a line…");
    wind_without_a_line(&mut h, &[(5.0, 0.012, 8e3)], [150.0, 180.0], "pole-loads");
    import_cases(&mut h, "pole-load-cases.ohlslc");
    assert_eq!(h.state().loads.recipes().unwrap().len(), 3);
    // Step 5: the check, by the steel pole's code.
    run_cases(&mut h);
    let r = above_the_message(&h);
    shot(&mut h, "pole-results", r);
    let (steel, what) = largest(&h);
    println!("steel pole: {:.1} % ({what})", steel * 100.0);
    print_steps(&mut h);
    assert!(steel > 0.3 && steel < 1.0, "{steel} {what}");
    assert!(!what.contains("NOT ON THE SAFE SIDE"), "{what}");
    assert!(what.starts_with("Wind, from the left"), "{what}");
    keep(&h, "tutorial-pole");
    // Step 7: the same pole in wood, by its strength class: no density
    // and no elasticity yet, both said.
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
    h.run_steps(3);
    h.get_by_label("Level 3 — full design, without the pole's elasticity");
    h.get_by_label_contains("⏵ Not on the safe side: no density: the pole's own weight");
    h.get_by_label_contains("⏵ Not on the safe side: no elasticity: the bending");
    let r = above_the_message(&h);
    shot(&mut h, "pole-wood", r);
    h.get_by_label("take…").click();
    h.run();
    h.get_by_label_contains("GPa — C24").click();
    h.run();
    // (The supplier's density; this one invented.)
    let f = h.state_mut().file.as_mut().unwrap();
    f.edit("pole density", |doc, _| {
        pole_edit::set_field(doc, "density", "500 kg/m3")
    })
    .unwrap();
    h.run_steps(3);
    assert!(h.query_by_label_contains("NOT ON THE SAFE SIDE").is_none());
    assert!(h.query_by_label_contains("ot on the safe side").is_none());
    run_cases(&mut h);
    let (wood, what) = largest(&h);
    println!("wood pole: {:.1} % ({what})", wood * 100.0);
    assert!(
        wood > 10.0,
        "a solid C24 pole of the same outline fails by far: {wood}"
    );
    let page = std::fs::read_to_string(root_page("structure-pole.md")).unwrap();
    let hundreds = (wood * 100.0 / 100.0).round() as usize * 100;
    for said in [
        format!("{:.0} % with the wind from the left", steel * 100.0),
        format!("some {} {:03} %", hundreds / 1000, hundreds % 1000),
    ] {
        assert!(page.contains(&said), "the page says {said:?}");
    }
}

/// The finished structures shipped with the tutorials read and stand at
/// level 3 with every member's cross-section in the libraries beside them;
/// the shipped load cases are among theirs.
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
        for c in &shipped.cases {
            assert!(own.contains(&c.name), "{file}: {}", c.name);
        }
        let lib = ohl_structure_link::SectionLibrary::load(&examples().join("Sections")).unwrap();
        for m in &f.structure().members {
            let s = m.section.as_deref().expect("a section");
            assert!(lib.section(s).is_some(), "{file}: {s}");
        }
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
    // Every picture in the folder is one of them.
    for e in std::fs::read_dir(&folder).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().into_owned();
        assert!(made.contains(name.trim_end_matches(".png")), "{name}");
    }
}
