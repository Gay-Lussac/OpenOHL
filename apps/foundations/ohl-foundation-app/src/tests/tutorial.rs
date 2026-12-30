// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tutorial "A foundation from nothing" (docs/tutorial/foundation.md),
//! done as the page says it: the values typed are read from its tables, what
//! is clicked stands there in bold, and what it says the program shows (in
//! italics) is looked for on the screen. A change of the program that breaks
//! a step, or a number of the page that is not the program's, fails here.
//!
//! **The pictures, all in one run**: with `OHL_RENDER_PNG` set to a folder
//! (and a GPU) each of [`IMAGES`] is saved there as `tutorial-<name>.png`, for
//! docs/images/tutorial-foundation/ (made as `USER=tester`).
//!
//! What the harness cannot do is done by the function the window calls: the
//! file dialogs. The clicks on the ground go where this window has them.

use std::collections::BTreeSet;

use egui::{Key, Modifiers, vec2};
use ohl_foundation_ui::TYPE;

use super::tools::{button, click_at, draw, go, handle, key, metres};
use super::*;

/// The page's pictures, in their order.
const IMAGES: &[&str] = &[
    "open",
    "ground",
    "boreholes",
    "add",
    "drag",
    "bars",
    "answer",
    "notes",
    "piles",
    "piles-answer",
    "pairs",
    "tied",
];

fn docs() -> PathBuf {
    examples().join("../docs")
}

/// The page, and the window it is done in.
struct Tutorial {
    page: String,
    h: Harness<'static, FoundationsApp>,
}

impl Tutorial {
    /// The page's step `n`.
    fn step(&self, n: usize) -> &str {
        let from = self.page.find(&format!("\n## {n}. ")).expect("the step");
        let rest = &self.page[from + 4..];
        rest.find("\n## ").map_or(rest, |end| &rest[..end])
    }

    /// Step `n` says `words` (over the ends of its lines too).
    fn says(&self, n: usize, words: &str) {
        let all: Vec<&str> = self.step(n).split_whitespace().collect();
        assert!(
            all.join(" ").contains(words),
            "step {n} does not say {words:?}"
        );
    }

    /// The rows of the `k`-th table of step `n` without its head, the names
    /// without their stars.
    fn table(&self, n: usize, k: usize) -> Vec<Vec<String>> {
        let mut tables: Vec<Vec<Vec<String>>> = Vec::new();
        let mut inside = false;
        for l in self.step(n).lines().map(str::trim) {
            if !l.starts_with('|') {
                inside = false;
                continue;
            }
            if !inside {
                tables.push(Vec::new());
            }
            inside = true;
            let cells = l.trim_matches('|').split('|');
            let row = cells.map(|c| c.trim().replace("**", "")).collect();
            tables.last_mut().unwrap().push(row);
        }
        // (The head and the line under it.)
        tables.swap_remove(k).split_off(2)
    }

    /// Types column `column` of a table; `field`: the name of a row's field
    /// here, and which of those named so.
    fn fill(&mut self, n: usize, k: usize, column: usize, field: impl Fn(&str) -> (String, usize)) {
        for row in self.table(n, k) {
            let (name, nth) = field(&row[0]);
            match row[column].as_str() {
                "\u{2014}" => {}
                text if name == "Values from" => choose(&mut self.h, &name, text),
                text => typed(&mut self.h, &name, nth, text),
            }
        }
    }

    fn fill_first(&mut self, n: usize, k: usize) {
        self.fill(n, k, 1, |f| (f.to_owned(), 0));
    }

    /// Clicks `label`, which step `n` names in bold.
    fn press(&mut self, n: usize, label: &str) {
        self.says(n, &format!("**{label}**"));
        last(&self.h, label).scroll_to_me();
        self.h.run_steps(3);
        click(&mut self.h, label);
    }

    /// The button New… of the foundation (0) or the ground (1).
    fn new_one(&mut self, n: usize, nth: usize) {
        self.says(n, "**New\u{2026}**");
        new(&mut self.h, nth);
    }

    /// **Save**, its dialog answered with what it proposes: `file` beside the
    /// structure.
    fn save(&mut self, n: usize, file: &Path) {
        self.says(n, "**Save**");
        assert!(!is_disabled(&self.h, "Save"));
        assert!(!has(&self.h, "Still needed: "));
        self.h.state_mut().panel.save_page_as(file.to_path_buf());
        self.h.run_steps(4);
        assert!(file.is_file() && has(&self.h, "Saved: "));
    }

    /// What step `n` has in italics is on the screen.
    fn shows(&self, n: usize, words: &[&str]) {
        for w in words {
            self.says(n, &format!("*{w}*"));
            assert!(has(&self.h, w), "step {n}: the window does not say {w:?}");
        }
    }

    /// All that step `n` has in italics is on the screen.
    fn shows_all(&self, n: usize) {
        let text: Vec<&str> = self.step(n).split_whitespace().collect();
        let text = text.join(" ").replace("**", "");
        // (What stands between two stars, the pictures' words not.)
        let said: Vec<&str> = text.split('*').skip(1).step_by(2).collect();
        assert!(!said.is_empty());
        let boxes = boxes(&self.h);
        for w in said {
            let there = has(&self.h, w) || boxes.iter().any(|b| b == w);
            assert!(there, "step {n}: the window does not say {w:?}");
        }
    }

    /// The window as a picture, or its part from `left` on.
    fn shot(&mut self, name: &str, part: Option<egui::Rect>) {
        assert!(IMAGES.contains(&name), "{name}: in IMAGES");
        let name = format!("tutorial-{name}");
        screen_shot(&mut self.h, &name);
        let dir = ohl_core::env::var_os("OHL_RENDER_PNG").map(PathBuf::from);
        let (Some(part), Some(dir)) = (part, dir) else {
            return;
        };
        let file = dir.join(format!("{name}.png"));
        let mut all = image::open(&file).unwrap();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let [x, y, w, t] =
            [part.min.x, part.min.y, part.width(), part.height()].map(|v| v.max(0.0) as u32);
        all.crop(x, y, w, t).save(&file).unwrap();
    }
}

/// [`choose`] in the `nth` box named so.
fn choose_nth(h: &mut Harness<'static, FoundationsApp>, label: &str, nth: usize, entry: &str) {
    use egui::accesskit::Role;
    let find = |h: &Harness<'static, FoundationsApp>, f: &dyn Fn(egui_kittest::Node)| {
        let mut all = h.query_all_by_role_and_label(Role::ComboBox, label);
        f(all.nth(nth).unwrap());
    };
    find(h, &|n| n.scroll_to_me());
    h.run_steps(3);
    find(h, &|n| n.click());
    h.run_steps(3);
    last(h, entry).click();
    h.run_steps(3);
}

/// The panel at the left, and the 3D view.
fn left() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 54.0), egui::pos2(630.0, 900.0))
}

fn view() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(632.0, 54.0), egui::pos2(1500.0, 900.0))
}

#[test]
fn a_foundation_from_nothing() {
    if ohl_render::headless_device().is_err() {
        eprintln!("skipping: no GPU");
        return;
    }
    if !with_wind() {
        return;
    }
    let dir = folder("tutorial");
    // (The copy of the folder the page asks for has no foundation.)
    std::fs::remove_dir_all(dir.join("Foundations")).unwrap();
    let mut t = Tutorial {
        page: std::fs::read_to_string(docs().join("tutorial/foundation.md")).unwrap(),
        h: open(&dir.join("tutorial-pylon.ohls")),
    };

    t.says(1, "`tutorial-pylon.ohls`");
    until(&mut t.h, "the plugins asked", |h| {
        has(h, "Pick a foundation first")
    });
    t.shows_all(1);
    t.shot("open", None);

    // The ground.
    t.new_one(2, 1);
    assert!(has(&t.h, "Layer 1 of 1") && has(&t.h, "Still needed: "));
    t.fill_first(2, 0);
    // (The ground has a name too.)
    let of_layer = |f: &str| (f.to_owned(), usize::from(f == "Name"));
    t.fill(2, 1, 1, of_layer);
    t.press(2, "Add a layer");
    t.fill(2, 1, 2, of_layer);
    t.shows(2, &["Still needed: Down to (1)"]);
    t.shot("ground", Some(left()));

    // The boreholes: clicked, then typed over.
    t.press(3, "Set boreholes\u{2026}");
    for (k, at) in [(1, [780.0, 620.0]), (2, [930.0, 640.0])] {
        click_at(&mut t.h, at.into());
        t.fill(3, 0, k, |f| (format!("{f}, borehole {k}"), 0));
    }
    go(&mut t.h, egui::pos2(300.0, 700.0));
    t.shot("boreholes", Some(view()));
    t.press(3, "Apply");
    t.save(3, &dir.join("tutorial-ground.ohlgr"));

    // The pads.
    t.press(4, "Add a foundation\u{2026}");
    t.says(4, "**One footing for each foot** is picked already");
    t.fill_first(4, 0);
    t.shot("add", Some(view()));
    t.press(4, "Add");
    assert!(has(&t.h, "Still needed: Id, "));
    t.fill_first(4, 1);
    assert!(!has(&t.h, "Still needed: "));

    // Deeper, by a drag.
    let at = handle(&mut t.h, "Depth", false);
    draw(&mut t.h, at, vec2(0.0, 4.0));
    let mut by = 4.0;
    while (metres(&t.h, "Depth") - 2.5).abs() > 1e-9 {
        by += 0.5;
        assert!(by < 200.0, "{}", metres(&t.h, "Depth"));
        go(&mut t.h, at + vec2(0.0, by));
    }
    t.says(5, "**2.5 m**");
    t.shot("drag", None);
    button(&mut t.h, at + vec2(0.0, by), false);
    assert_eq!(says(&t.h, "Depth", 0), "2.5 m");

    // The bars.
    t.press(6, "Set bars\u{2026}");
    t.press(6, "Pad, below");
    t.fill_first(6, 0);
    t.press(6, "Across as along");
    t.press(6, "Chimney");
    t.fill_first(6, 1);
    t.shot("bars", Some(view()));
    t.press(6, "Apply");
    let pad = dir.join("tutorial-pad.ohlfo");
    t.save(6, &pad);

    // The answer.
    t.press(7, "Calculation");
    t.says(7, "**Run**");
    assert!(!t.h.state().panel.running() && t.h.state().panel.outcome().is_none());
    run(&mut t.h);
    t.shot("answer", None);
    t.shows_all(7);

    // One note settled.
    let counted = |t: &Tutorial| {
        let all = t.h.query_all_by_label_contains("The foundation (");
        let mut n = all.filter_map(|n| {
            use egui_kittest::kittest::NodeT;
            let label = n.accesskit_node().value()?;
            label.split_once(" (")?.1.strip_suffix(')')?.parse().ok()
        });
        n.next().unwrap_or(0_usize)
    };
    let before = counted(&t);
    let list = format!("The foundation ({before})");
    t.says(8, &format!("*{list}*"));
    click(&mut t.h, &format!("⏵ {list}"));
    let note = "No stresses: they need the modulus of elasticity of the steel";
    t.shows(8, &[note]);
    let line = {
        use egui_kittest::kittest::NodeT;
        let mut all = t.h.query_all_by_label_contains(note);
        all.next().unwrap().accesskit_node().value().unwrap()
    };
    click(&mut t.h, &line);
    assert!(has(&t.h, "no stresses: they need"));
    t.shot("notes", Some(left()));
    t.press(8, "Measures");
    let nth = |k: usize| move |f: &str| (f.to_owned(), k);
    t.fill(8, 0, 1, nth(0));
    t.fill(8, 0, 2, nth(1));
    // (The star of what is not saved: its page's.)
    t.press(8, "Calculation");
    t.shows(8, &["Out of date"]);
    run(&mut t.h);
    t.says(8, &format!("*The foundation ({})*", counted(&t)));
    assert!(counted(&t) < before);
    assert!(!has(&t.h, note) && !has(&t.h, "no stresses: they need"));
    click(&mut t.h, "* Measures");
    t.save(8, &pad);
    click(&mut t.h, "Calculation");

    // On micropiles, from a copy.
    let was = std::fs::read(&pad).unwrap();
    t.new_one(9, 0);
    t.press(9, "Start from a copy\u{2026}");
    t.press(9, "tutorial-pad");
    t.says(9, "`tutorial-piles`");
    typed(&mut t.h, "Id of the copy", 0, "tutorial-piles");
    t.press(9, "Copy");
    t.fill_first(9, 0);
    t.press(9, "Add micropiles\u{2026}");
    t.press(9, "In a ring");
    t.fill_first(9, 1);
    t.shot("piles", None);
    t.press(9, "Add");
    let piles = dir.join("tutorial-piles.ohlfo");
    t.save(9, &piles);
    t.press(9, "Calculation");
    run(&mut t.h);
    t.shows(
        9,
        &["Piles: axial force and bending together", "no resistance"],
    );
    // (The answer of another foundation begins at its top.)
    let head = last(&t.h, "Demand / resistance").rect();
    assert!(left().contains_rect(head), "{head:?}");
    t.press(9, "Measures");
    t.press(9, "Add: Casing");
    // (The pile has a length too.)
    t.fill(9, 2, 1, |f| (f.to_owned(), usize::from(f == "Length")));
    t.save(9, &piles);
    t.press(9, "Calculation");
    run(&mut t.h);
    t.shot("piles-answer", None);
    t.shows(
        9,
        &[
            "Pulled up: weight, and the piles or the ground they stand in",
            "0.63, 1 open",
            "Not on the safe side",
            "The foundation",
        ],
    );
    assert!(!has(&t.h, "no resistance"));
    assert_eq!(std::fs::read(&pad).unwrap(), was, "the pad stays");

    // Two by two, from another copy.
    t.new_one(10, 0);
    t.press(10, "Start from a copy\u{2026}");
    t.press(10, "tutorial-pad");
    t.says(10, "`tutorial-pairs`");
    typed(&mut t.h, "Id of the copy", 0, "tutorial-pairs");
    t.press(10, "Copy");
    let kind = "Feet tied two by two, along the line";
    t.says(10, &format!("**{TYPE}**: **{kind}**"));
    choose(&mut t.h, TYPE, kind);
    assert!(!has(&t.h, "Pad under each leg"));
    for row in t.table(10, 1) {
        // (The fill has a "Values from" too, below.)
        if row[0] == "Values from" {
            choose_nth(&mut t.h, &row[0], 0, &row[1]);
        } else {
            typed(&mut t.h, &row[0], 0, &row[1]);
        }
    }
    // (The beams, not the bars in them.)
    click(&mut t.h, "Steel inside");
    look_at_the_feet(&mut t.h, 3.2);
    t.shot("pairs", Some(view()));
    let pairs = dir.join("tutorial-pairs.ohlfo");
    t.save(10, &pairs);
    t.press(10, "Calculation");
    run(&mut t.h);
    t.shows(10, &["Tipping over of the single footing", "0.67"]);

    // All four, and back.
    t.press(10, "Measures");
    let kind = "All four feet tied";
    t.says(10, &format!("**{TYPE}**: **{kind}**"));
    choose(&mut t.h, TYPE, kind);
    t.fill_first(10, 2);
    look_at_the_feet(&mut t.h, 3.2);
    t.shot("tied", Some(view()));
    click(&mut t.h, "Steel inside");
    click(&mut t.h, "Calculation");
    run(&mut t.h);
    t.shows(10, &["0.84"]);
    click(&mut t.h, "* Measures");
    t.press(10, "Undo");
    t.press(10, "Undo");
    assert_eq!(metres(&t.h, "Width of a beam"), 2.6);
    assert_eq!(std::fs::read(&pad).unwrap(), was, "the pad stays");
    click(&mut t.h, "Calculation");

    // The choice.
    pick(&mut t.h, "tutorial-pairs", "tutorial-pad");
    assert!(has(&t.h, "Out of date"));
    run(&mut t.h);
    t.says(11, "**Report\u{2026}**");
    assert!(!is_disabled(&t.h, "Report\u{2026}"));
    t.press(11, "Use for this structure");
    assert!(!is_ticked(&t.h, "Confirmed for this structure"));
    key(&mut t.h, Modifiers::NONE, Key::Escape);
    let mut made: Vec<String> = (std::fs::read_dir(&dir).unwrap().flatten())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("tutorial-") && (n.ends_with("ohlfo") || n.ends_with("ohlgr")))
        .collect();
    made.sort();
    let four = [
        "tutorial-ground.ohlgr",
        "tutorial-pad.ohlfo",
        "tutorial-pairs.ohlfo",
        "tutorial-piles.ohlfo",
    ];
    assert_eq!(made, four);
}

/// Every picture the page shows is made here and is there, and every one made
/// is shown.
#[test]
fn every_picture_of_the_tutorial_is_made_here() {
    const FROM: &str = "images/tutorial-foundation/";
    let text = std::fs::read_to_string(docs().join("tutorial/foundation.md")).unwrap();
    let shown: BTreeSet<&str> = (text.split(FROM).skip(1))
        .map(|rest| rest.split_once(".png").expect("a .png").0)
        .collect();
    assert_eq!(shown, IMAGES.iter().copied().collect());
    let there: BTreeSet<String> = (std::fs::read_dir(docs().join(FROM)).unwrap().flatten())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(there, IMAGES.iter().map(|n| format!("{n}.png")).collect());
}
