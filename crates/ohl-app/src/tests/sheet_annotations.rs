// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Annotations drawn by hand on the sheets (roadmap O26 item 1), in the
//! application: placed with the Sheet preview window's tools, each one
//! command of the project (undone as any edit), the preview drawn again
//! with them.

use super::ground_windows::harness;
use super::*;

use ohl_drawing::annotation::Shape;

/// Runs `h` until `done` or 180 s.
pub(crate) fn until(
    h: &mut egui_kittest::Harness<'_, App>,
    done: impl Fn(&mut crate::app::Ready) -> bool,
) {
    h.run_steps(4);
    let t0 = std::time::Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        assert!(t0.elapsed().as_secs() < 180, "not done in 180 s");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(4);
}

/// The Sheet preview window open on sheet 1, drawn with the project's
/// annotations as they are now.
pub(crate) fn preview(h: &mut egui_kittest::Harness<'_, App>) {
    {
        let r = h.state_mut().ready().unwrap();
        if r.drawings.window.is_none() {
            r.drawings.open();
        }
        r.drawings.window.as_mut().unwrap().sheet_preview = Some(1);
    }
    until(h, |r| {
        let stamp = crate::sheet_annotate::stamp(&r.model);
        !r.drawings.sheet_drawing() && r.drawings.sheet_place().is_some_and(|(_, s)| s == stamp)
    });
}

/// Places the shape at the points given in mm on sheet 1's paper, as
/// clicks of its tool do, and performs what it asks (a text's or an
/// arrow's window filled with `text`).
pub(crate) fn put_shape(
    h: &mut egui_kittest::Harness<'_, App>,
    shape: Shape,
    at: &[[f64; 2]],
    text: &str,
) {
    let r = h.state_mut().ready().unwrap();
    let (place, _) = r.drawings.sheet_place().unwrap();
    let a = &mut r.drawings.annotate;
    a.tool = Some(shape);
    for mm in at {
        a.place_point(shape, &place, *mm, "tester", &String::new);
    }
    a.fill_window(text, "tester", &String::new);
    h.run_steps(4);
}

/// A line and a text placed: one command each, kept with the project as
/// sheet annotations (not measurements), the preview drawn again with
/// them; undone one by one.
#[test]
fn annotations_placed_on_the_preview_are_kept_and_undone() {
    let mut h = harness(synthetic_project("sheet-annotations"));
    preview(&mut h);
    let (place, _) = h
        .state_mut()
        .ready()
        .unwrap()
        .drawings
        .sheet_place()
        .unwrap();
    let p = place.profile.0.rect;
    put_shape(
        &mut h,
        Shape::Line,
        &[[p[0] + 20.0, p[1] + 10.0], [p[0] + 60.0, p[1] + 30.0]],
        "",
    );
    put_shape(&mut h, Shape::Text, &[[20.0, 20.0]], "Check the crossing");
    let r = h.state_mut().ready().unwrap();
    let s = r.model.session().unwrap();
    let kept = s.sheet_annotations();
    assert_eq!(kept.len(), 2);
    assert!(s.annotations().is_empty());
    assert_eq!(kept[0].anchors[0].place(), "profile");
    assert_eq!(kept[1].text, "Check the crossing");
    assert_eq!(kept[1].author, "tester");
    // The preview drawn again with them.
    preview(&mut h);
    // Undone one by one.
    let r = h.state_mut().ready().unwrap();
    r.model.undo().unwrap();
    assert_eq!(r.model.session().unwrap().sheet_annotations().len(), 1);
    r.model.undo().unwrap();
    assert!(r.model.session().unwrap().sheet_annotations().is_empty());
}
