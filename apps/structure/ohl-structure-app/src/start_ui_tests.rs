// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! From nothing to a first design, driven as a user would (2026-12-21):
//! the ways that were dead ends — the body of a new structure, the bolts
//! and the angles there are to choose from, what the header says, a
//! pole's menus.

use std::path::{Path, PathBuf};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structures::templates::Role;

use crate::app::StructureApp;
use crate::design_state::{DesignState, Tone};
use crate::layout::Panel;
use crate::start::{NewStructure, Source, copy_examples, create};
use crate::tests::{harness, menu, press};

/// A new structure from shipped template `id` in a folder of its own,
/// `examples`: with the example libraries beside it.
pub(crate) fn new_from(id: &str, tag: &str, examples: bool) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-start-{tag}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let mut n = NewStructure::default();
    let file = n
        .templates
        .iter()
        .find(|t| t.1 == id)
        .unwrap_or_else(|| panic!("template {id}"))
        .0
        .clone();
    n.id = id.into();
    n.source = Source::Template(file, Role::Suspension);
    let path = dir.join(format!("{id}.ohls"));
    create(&path, &n).unwrap();
    if examples {
        copy_examples(&dir).unwrap();
    }
    path
}

/// Three invented load cases on every set of `path`'s structure (its
/// strings' ends and the body): wind across, ice, one wire broken.
const CASES: &str = r#"
[[load_case]]
name = "wind across"
[[load_case.load]]
value = "12 kN"
direction = "down"
points = "all"
[[load_case.load]]
value = "9 kN"
direction = "x"
points = "all"
[[load_case.load]]
pressure = "0.95 kPa"
direction = "x"
members = "all"

[[load_case]]
name = "ice"
[[load_case.load]]
value = "24 kN"
direction = "down"
points = "all"

[[load_case]]
name = "broken wire"
[[load_case.load]]
value = "12 kN"
direction = "down"
points = "all"
[[load_case.load]]
value = "16 kN"
direction = "y"
sets = [2]
"#;

fn with_cases(path: &Path) {
    let mut text = std::fs::read_to_string(path).unwrap();
    text.push_str(CASES);
    std::fs::write(path, text).unwrap();
}

pub(crate) fn structure(h: &Harness<'static, StructureApp>) -> ohl_structures::StructureType {
    h.state().file.as_ref().unwrap().structure().clone()
}

/// The legs-and-panels form of a structure with arms at two or more
/// heights opened on an error ("the last panel's width is the waist"):
/// every shipped lattice template has a preview at once.
#[test]
fn the_body_form_opens_with_a_preview_for_every_template() {
    let templates = NewStructure::default().templates;
    assert!(templates.len() >= 5);
    for (_, id, _) in templates {
        let path = new_from(&id, &format!("body-{id}"), false);
        let mut h = harness(&path);
        if structure(&h).kind == ohl_structures::structures::StructureKind::Pole {
            continue;
        }
        menu(&mut h, "Body", "Generators");
        press(&mut h, "legs and panels");
        assert!(
            h.query_by_label_contains("preview (in the view)").is_some(),
            "{id}"
        );
        assert!(
            h.query_by_label_contains("is the waist: give").is_none(),
            "{id}"
        );
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}

/// From a template to a first design with nothing but what is shipped:
/// body, feet, members from the invented series, a run. The header says
/// what is known at each step.
#[test]
fn a_pylon_is_sized_with_what_is_shipped() {
    let path = new_from("barrel-2c", "sized", true);
    with_cases(&path);
    let mut h = harness(&path);
    h.state_mut().open_body_window();
    crate::proposal_ui_tests::wait_for_answer(&mut h);
    press(&mut h, "Apply");
    let t = structure(&h);
    assert!(t.members.len() >= 100, "{} members", t.members.len());
    assert_eq!(t.detail().level(), 2);
    // Members to create: the item opens the window that does it.
    h.state_mut().focus(Panel::Level);
    h.run();
    press_containing(&mut h, "Create the members from the outline…");
    assert!(h.state().create_window.is_some());
    assert!(h.query_by_label_contains("Bring the example").is_none());
    h.get_all_by_label("Create the members")
        .last()
        .unwrap()
        .click();
    h.run_steps(2);
    for _ in 0..4800 {
        h.step();
        let w = h.state().create_window.as_ref().unwrap();
        assert!(w.error.is_none(), "{:?}", w.error);
        if w.result.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // The window takes a few frames to its height with the proposal.
    h.run_steps(6);
    {
        let w = h.state().create_window.as_ref().unwrap();
        let c = &w.result.as_ref().expect("no proposal").creation;
        assert_eq!(
            c.left_bare(),
            0,
            "{:?} {:?} {:?}",
            c.notes,
            c.sizing.notes,
            c.groups
        );
        assert!(
            c.sizing.over_target.is_empty(),
            "the series is not wide enough: {:?}",
            c.sizing.over_target
        );
    }
    crate::tool_window_tests::window_shot(
        &mut h,
        crate::create_window::CREATE_TITLE,
        "start-members-from-the-series",
    );
    let n = {
        let w = h.state().create_window.as_ref().unwrap();
        w.result.as_ref().unwrap().creation.groups.len()
    };
    h.get_by_label(&format!("Apply ({n} group(s))")).click();
    h.run_steps(3);
    assert!(structure(&h).detail().is_design());
    // Complete is not calculated.
    assert_eq!(
        h.state_mut().design_state(),
        DesignState::NotCalculated { cases: 3 }
    );
    assert!(h.query_by_label_contains("ready").is_none());
    h.get_by_label("not calculated").click();
    h.run_steps(3);
    assert_eq!(h.state_mut().focused(), Some(Panel::Results));
    run_to_the_end(&mut h);
    let s = h.state_mut().design_state();
    let DesignState::Calculated { verdict, left, .. } = &s else {
        panic!("{s:?}");
    };
    assert_eq!((*left, verdict.cases), (0, 3));
    assert!(!verdict.fails(), "{}", verdict.failing_words());
    h.get_by_label(&s.words());
    screen(&mut h, "start-sized-pylon");
    // Something changed: the results are no longer of it.
    h.state_mut().file.as_mut().unwrap().edit("name", |doc, _| {
        doc["name"] = toml_edit::value("changed");
    });
    h.run();
    assert_eq!(h.state_mut().design_state(), DesignState::OutOfDate);
    h.get_by_label("results out of date");
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// Clicks the first widget whose label contains `text`.
fn press_containing(h: &mut Harness<'static, StructureApp>, text: &str) {
    h.query_all_by_label_contains(text)
        .next()
        .unwrap_or_else(|| panic!("nothing says {text:?}"))
        .click();
    h.run_steps(3);
}

/// Runs every case and waits for the answer.
pub(crate) fn run_to_the_end(h: &mut Harness<'static, StructureApp>) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().run_results(&ctx));
    for _ in 0..1200 {
        h.step();
        if !h.state().results.running() {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("the run does not end");
}

/// The screen as `screen-<name>.png` in `OHL_RENDER_PNG`.
pub(crate) fn screen(h: &mut Harness<'static, StructureApp>, name: &str) {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    h.run_steps(4);
    h.render()
        .unwrap()
        .save(PathBuf::from(dir).join(format!("screen-{name}.png")))
        .unwrap();
}

/// Without bolts and with a single angle the member windows say so once,
/// each with the button that brings the example; nothing by itself.
#[test]
fn what_is_missing_to_choose_from_is_said_and_brought() {
    let path = new_from("barrel-2c", "gaps", false);
    let dir = path.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../libraries/sections/example-sections.ohlsec"),
        dir.join("Sections/example-sections.ohlsec"),
    )
    .unwrap();
    let mut h = harness(&path);
    h.state_mut().open_create_window();
    h.run_steps(2);
    h.get_by_label_contains("Only 1 equal angle");
    h.get_by_label_contains("No bolt library beside the structure");
    crate::tool_window_tests::window_shot(
        &mut h,
        crate::create_window::CREATE_TITLE,
        "start-nothing-to-choose-from",
    );
    assert!(!dir.join("Bolts").exists());
    h.get_by_label("Bring the example bolts (invented)").click();
    h.run_steps(3);
    assert!(dir.join("Bolts/example-bolts.ohlb").is_file());
    h.get_by_label("Bring the example angles (invented)")
        .click();
    h.run_steps(3);
    assert!(dir.join("Sections/example-angles.ohlsec").is_file());
    assert!(h.query_by_label_contains("Bring the example").is_none());
    assert!(h.query_by_label_contains("No bolt library").is_none());
    std::fs::remove_dir_all(dir).ok();
}

/// The common sizes are offered beside the invented ones: in the member
/// windows, in New structure and in the Libraries panel, where each says
/// what it is; what is there is not brought twice.
#[test]
fn common_sizes_are_offered_by_name() {
    let path = new_from("barrel-2c", "starters", false);
    let dir = path.parent().unwrap().to_path_buf();
    let mut h = harness(&path);
    h.state_mut().open_create_window();
    h.run_steps(2);
    h.get_by_label("Bring the European equal angles").click();
    h.run_steps(3);
    assert!(dir.join("Sections/european-equal-angles.ohlsec").is_file());
    assert!(dir.join("Sections/european-steels.ohlsec").is_file());
    h.get_by_label("Bring the metric bolts").click();
    h.run_steps(3);
    assert!(dir.join("Bolts/metric-bolts.ohlb").is_file());
    assert!(h.query_by_label_contains("Bring the").is_none());
    h.state_mut().create_window = None;
    h.state_mut().focus(Panel::Libraries);
    h.run_steps(3);
    press(&mut h, "Shipped with OpenOHL");
    h.run_steps(3);
    assert_eq!(h.query_all_by_label("there").count(), 3);
    h.get_by_label("Example angles (invented)");
    h.get_by_label("European round tubes");
    screen(&mut h, "libraries-to-start-with");
    // The first of those not there: the unequal angles.
    h.query_all_by_label("Bring").next().unwrap().click();
    h.run_steps(3);
    assert!(
        dir.join("Sections/european-unequal-angles.ohlsec")
            .is_file()
    );
    let message = h.state().message.clone().unwrap();
    assert!(!message.1, "{message:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// New structure takes them along when ticked; an existing library with one
/// of their ids is left as it is, and it is said.
#[test]
fn a_new_structure_takes_the_common_sizes_when_ticked() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-start-common-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let mut app = StructureApp::new(None);
    let mut n = NewStructure::default();
    assert!(!n.starters, "not by itself");
    (n.starters, n.examples) = (true, false);
    n.id = "a".into();
    app.create_structure(&dir.join("a.ohls"), &n).unwrap();
    let ids = |app: &StructureApp| app.loads.sections.sections.len();
    assert_eq!(ids(&app), 92, "{:?}", app.message);
    assert_eq!(app.bolt_library().0.bolts.len(), 21);
    // Beside another structure of the folder: nothing new, nothing wrong.
    n.id = "b".into();
    app.create_structure(&dir.join("b.ohls"), &n).unwrap();
    assert!(!app.message.as_ref().unwrap().1, "{:?}", app.message);
    // One's own L100x10 there: kept, said.
    let own = dir.join("own/Sections/mine.ohlsec");
    std::fs::create_dir_all(own.parent().unwrap()).unwrap();
    std::fs::write(
        &own,
        "[[section]]\nid = \"L100x10\"\nshape = \"round_bar\"\nd = \"20 mm\"\n",
    )
    .unwrap();
    n.id = "c".into();
    app.create_structure(&dir.join("own/c.ohls"), &n).unwrap();
    let (text, bad) = app.message.clone().unwrap();
    assert!(bad && text.contains("without"), "{text}");
    assert_eq!(ids(&app), 1);
    std::fs::remove_dir_all(dir).ok();
}

/// A pole is not offered a lattice's panels nor its actions, and what it
/// lacks leads to its own panel.
#[test]
fn a_new_pole_is_led_to_its_outline() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-start-pole-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let mut n = NewStructure::default();
    "pole".clone_into(&mut n.kind);
    let path = dir.join("p.ohls");
    create(&path, &n).unwrap();
    let mut h = harness(&path);
    h.get_by_label("Body").click();
    h.run();
    h.get_by_label("Pole");
    for no in ["Generators", "Add a joint", "Symmetry"] {
        assert!(h.query_by_label(no).is_none(), "{no}");
    }
    h.key_press(eframe::egui::Key::Escape);
    h.run();
    h.get_by_label("Design").click();
    h.run();
    h.get_by_label("Pole design");
    for no in ["Groups", "Supports", "Lay out joints…"] {
        assert!(h.query_by_label(no).is_none(), "{no}");
    }
    h.key_press(eframe::egui::Key::Escape);
    h.run();
    h.state_mut().focus(Panel::Level);
    h.run();
    let ctx = h.ctx.clone();
    let steps = h.state_mut().design_steps(&ctx);
    let next = crate::design_steps::next(&steps).unwrap();
    assert_eq!(steps[next].title, "Shaft", "{steps:?}");
    press_containing(&mut h, "Next: Pole");
    assert_eq!(h.state_mut().focused(), Some(Panel::Pole));
    std::fs::remove_dir_all(dir).ok();
}

/// A pole at level 3 that still lacks something of its shaft is not said to
/// have its material given.
#[test]
fn a_pole_that_lacks_a_value_is_not_given() {
    use crate::design_steps::{Facts, Status};
    use ohl_structure_edit::{Missing, Need, Place};
    let path = crate::tests::copy_of("type-05.ohls", "pole-lacks");
    crate::tests::copy_of("steel-pole-30m.ohlp", "pole-lacks");
    let h = harness(&path);
    let t = structure(&h);
    assert!(t.detail().is_design());
    let status = |items: &[Missing]| {
        let steps = Facts {
            t: &t,
            items,
            cases: 1,
            line_cases: 0,
            state: crate::design_state::DesignState::NotCalculated { cases: 1 },
            to_turn: Some(0),
            ran_on: None,
            dirty: false,
            placed: None,
        }
        .steps();
        steps
            .into_iter()
            .find(|s| s.title == "Material and wall")
            .unwrap()
    };
    assert_eq!(status(&[]).status, Status::Done);
    let lacks = status(&[Missing {
        need: Need::Level,
        reason: "no elasticity".into(),
        target: None,
        place: Place::Pole,
    }]);
    assert_eq!(lacks.status, Status::Open);
    assert_eq!(lacks.items.len(), 1);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// A check's words with the cause first, and a usage over the limit never
/// said as 100 %.
#[test]
fn a_reason_is_said_in_words() {
    use crate::design_steps::plain_reason;
    let net = plain_reason(
        "tension 55.4 kN of 60.8 kN (net section) [assumed: no bolts or holes given: a 14.5 mm \
         hole in each leg (2 in the section)]",
    );
    assert_eq!(
        net,
        "tension 55.4 kN of 60.8 kN (net section); assumed: no bolts or holes given"
    );
    assert_eq!(
        plain_reason("compression 40.0 kN of 0.1 kN (KL/r 310 above 200 (a, b))"),
        "too slender: KL/r 310, at most 200"
    );
    use crate::design_state::percent;
    assert_eq!(percent(0.913), "91 %");
    assert_eq!(percent(1.0), "100 %");
    assert_eq!(percent(1.002), "100.2 %");
    assert_eq!(percent(1.0004), "100.04 %");
    assert_eq!(percent(12.0), "over 1000 %");
    // Members with one cause are one line, on the worst of them.
    let over = |m: &str, usage: f64, governs: &str| crate::design_state::Over {
        what: format!("member {m}"),
        member: Some(m.into()),
        usage,
        case: "Wind".into(),
        governs: governs.into(),
    };
    let lines = crate::design_steps::by_cause(&[
        over(
            "M1",
            1.4,
            "compression 40.0 kN of 28.6 kN (KL/r 210 above 200 (a))",
        ),
        over(
            "M2",
            1.9,
            "compression 40.0 kN of 21.0 kN (KL/r 260 above 200 (a))",
        ),
        over("M3", 1.2, "tension 60.0 kN of 50.0 kN (net section)"),
    ]);
    assert_eq!(
        lines,
        [
            crate::design_steps::Item::Member(
                "M2".into(),
                "member M2 at 190 % (case Wind): too slender: KL/r 260, at most 200 (1 more for \
                 the same reason)"
                    .into()
            ),
            crate::design_steps::Item::Member(
                "M3".into(),
                "member M3 at 120 % (case Wind): tension 60.0 kN of 50.0 kN (net section)".into()
            ),
        ]
    );
}

/// A run is read at one place: a failure, a doubt and a pass are three
/// states, and only the last is good.
#[test]
fn a_run_with_a_doubt_is_no_pass() {
    use crate::design_state::Verdict;
    let state = |v: Verdict, left, incomplete| DesignState::Calculated {
        verdict: std::sync::Arc::new(v),
        left,
        incomplete,
    };
    let pass = Verdict {
        cases: 3,
        largest: Some((0.871, "member L1".into(), "wind".into())),
        ..Default::default()
    };
    assert_eq!(
        state(pass.clone(), 0, 0).words(),
        "calculated: 87 %, passes"
    );
    assert_eq!(state(pass.clone(), 0, 0).tone(), Tone::Good);
    assert_eq!(state(pass.clone(), 1, 0).tone(), Tone::Open);
    assert_eq!(state(pass.clone(), 0, 1).tone(), Tone::Doubt);
    let mut doubt = pass.clone();
    doubt.unchecked.insert("member L2".into());
    assert_eq!(state(doubt, 0, 0).tone(), Tone::Doubt);
    let mut bad = pass.clone();
    bad.members_over.insert("L3".into());
    assert_eq!(state(bad.clone(), 0, 1).tone(), Tone::Bad);
    assert_eq!(state(bad, 0, 0).words(), "calculated: 1 member over 100 %");
    // Nothing checked is not a pass either.
    assert_eq!(state(Verdict::default(), 0, 0).tone(), Tone::Doubt);
}
