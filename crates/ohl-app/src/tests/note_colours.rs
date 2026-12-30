// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A note NOT ON THE SAFE SIDE, NOT CHECKED or NOT ALL CHECKED has one
//! colour in every window: the red of the errors (2026-12-27; before,
//! orange in some windows, purple in others). Orange stays for what is only
//! a warning. Read from what is painted, not from the source: a window that
//! shows such a note another way fails here, whatever draws it.

use egui::Color32;
use ohl_ui::painted;

use super::*;

/// Whether `text` is a note: not a head line, which has its judgement's
/// colour and only counts the notes below it, nor a report's, which begins
/// with its judgement (one NOT ALL CHECKED is red as a note is).
fn is_note(text: &str) -> bool {
    use ohl_document::Judgement::{Holds, Over, ValuesOnly};
    let counted = format!("{} below", ohl_document::NOT_SAFE);
    let judged = [ValuesOnly, Holds, Over]
        .iter()
        .any(|j| text.starts_with(&format!("{}. ", j.words())));
    !judged && ohl_document::is_warning(&text.replace(&counted, ""))
}

/// Every frame the application draws in a test here is read: a note in
/// another colour than red fails the test that draws it.
pub(crate) fn watch(ctx: &egui::Context) {
    ctx.add_plugin(painted::Watch { is_note });
}

/// The notes of the last frame painted in another colour than red.
fn not_red<S>(h: &Harness<'_, S>) -> Vec<String> {
    let red = h.ctx.global_style().visuals.error_fg_color;
    let all = painted::texts(h.output().shapes.iter().map(|s| &s.shape));
    painted::not_red(all, red, is_note)
}

/// Every note painted now is red (`what`: the window, for the message).
pub(crate) fn assert_red(h: &Harness<'_, App>, what: &str) {
    let other = not_red(h);
    assert!(other.is_empty(), "{what}:\n{}", other.join("\n"));
}

/// Opens every note and heading in sight that is closed ("⏵ …"), as clicks
/// would, until all is open.
pub(crate) fn open_every_note(h: &mut Harness<'_, App>) {
    for _ in 0..50 {
        let Some(closed) = h.query_all_by_label_contains("⏵ ").next() else {
            return;
        };
        closed.click_accesskit();
        h.run_steps(2);
    }
    panic!("notes still closed after 50 clicks");
}

/// The notes not red on the page in sight and on `pages` below it.
fn pages(h: &mut Harness<'_, App>, title: &str, pages: usize, found: &mut Vec<String>) {
    let window = check_shots::window_rect(h, title);
    let at = egui::pos2(window.center().x, window.top() + 200.0);
    let mut take = |h: &Harness<'_, App>| {
        for n in not_red(h) {
            let n = format!("{title}: {n}");
            if !found.contains(&n) {
                found.push(n);
            }
        }
    };
    take(h);
    for _ in 0..pages {
        check_shots::wheel(h, at, -500.0);
        take(h);
    }
    check_shots::wheel(h, at, 5000.0);
}

/// The window `title`, opened: its Setup page by page, then its results
/// after Run (`done`) or on their tab. The notes not red.
fn through(
    h: &mut Harness<'_, App>,
    title: &str,
    done: Option<fn(&mut crate::app::Ready) -> bool>,
    found: &mut Vec<String>,
) {
    if let Some(m) = h.query_by_label_contains("  Model") {
        m.click_accesskit();
        h.run_steps(4);
    }
    pages(h, title, 5, found);
    match done {
        Some(done) => {
            run_in(h, title).click_accesskit();
            analysis_windows::until(h, done);
        }
        None => {
            let tab = (h.query_all_by_label_contains("Results"))
                .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
            if let Some(tab) = tab {
                tab.click();
            }
            h.run_steps(4);
        }
    }
    pages(h, title, 2, found);
}

/// Every check window, its Setup and its results.
#[test]
fn the_notes_of_the_check_windows_are_red() {
    let mut found = Vec::new();
    for shot in check_shots::SHOTS {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1300.0, 980.0))
            .build_eframe(|_| App::with_model(check_shots::model_of(shot.name), None));
        analysis_windows::settle(&mut h);
        if matches!(shot.name, "distance-between-conductors" | "unequal-wind")
            && !check_shots::check_distance_plugin(&mut h)
        {
            continue;
        }
        (shot.open)(h.state_mut().ready().unwrap());
        h.run_steps(6);
        through(&mut h, shot.title, shot.done, &mut found);
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The analysis windows, each on the project that gives it results.
#[test]
fn the_notes_of_the_analysis_windows_are_red() {
    let mut found = Vec::new();
    for shot in analysis_windows::SHOTS {
        let model = (shot.project)(&format!("note-colours-{}", shot.name));
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 1000.0))
            .build_eframe(|_| App::with_model(model, None));
        analysis_windows::settle(&mut h);
        (shot.open)(&mut h);
        h.run_steps(8);
        if tool_shots::window_rect(&h, shot.title).is_none() {
            eprintln!("{}: not opened", shot.name);
            continue;
        }
        through(&mut h, shot.title, shot.done, &mut found);
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The test sees a note in another colour, and takes neither a head line
/// that counts the notes nor a plain warning for one.
#[test]
fn a_note_in_another_colour_is_found() {
    let shown = |text: &'static str, colour: fn(&egui::Visuals) -> Color32| {
        let mut h = Harness::builder().build_ui(move |ui| {
            let c = colour(ui.visuals());
            crate::check_ui::warnings_in_sight(ui, &["only a warning".to_owned()]);
            ui.colored_label(c, text);
        });
        h.run();
        assert!(painted::texts(h.output().shapes.iter().map(|s| &s.shape)).len() >= 2);
        not_red(&h).len()
    };
    let note = "S1: NOT ON THE SAFE SIDE: the jumpers are left out";
    assert_eq!(shown(note, |v| v.warn_fg_color), 1);
    assert_eq!(shown(note, |_| Color32::from_rgb(215, 110, 200)), 1);
    assert_eq!(shown(note, |v| v.error_fg_color), 0);
    let head = "✔ 3 met; 2 not on the safe side: see below";
    assert_eq!(shown(head, |_| Color32::LIGHT_GREEN), 0);
    assert_eq!(
        shown("NOT ALL CHECKED: see the note", |v| v.warn_fg_color),
        1
    );
}

/// The head line of a report has the colour of its judgement: one not all
/// checked is red, as the same words are in a check's window.
#[test]
fn the_head_line_of_a_report_not_all_checked_is_red() {
    use ohl_document::Judgement;
    for (j, red) in [
        (Judgement::ValuesOnly, false),
        (Judgement::NotAllChecked, true),
        (Judgement::Holds, false),
        (Judgement::Over, true),
    ] {
        let mut h = Harness::builder().build_ui(move |ui| {
            crate::check_ui::judged(ui, j, "2 not on the safe side: see below")
        });
        h.run();
        let error = h.ctx.global_style().visuals.error_fg_color;
        let all = painted::texts(h.output().shapes.iter().map(|s| &s.shape));
        assert!(!all.is_empty());
        assert_eq!(all.iter().all(|(_, c)| *c == error), red, "{all:?}");
        assert_eq!(not_red(&h), Vec::<String>::new());
    }
}
