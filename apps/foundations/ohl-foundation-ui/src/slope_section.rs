// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The body of ground that slides first, in the Section: its slices and base
//! in the ground cut along the way it slides, with the water, the layers and
//! the feet on it, so that a user sees what slides.

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Shape as Paint, Stroke, pos2, vec2};
use ohl_foundation_calc::feet::Places;
use ohl_foundation_calc::slope::{Body, Slope, Under};
use ohl_foundation_model::ground::height_on;
use ohl_foundation_model::loads::SupportLoads;

use crate::ground_drawing::step;

/// The choice in the Section, and why it is closed.
pub(crate) const CHOICE: &str = "The worst body of the slope";
pub(crate) const NOT_THERE: &str = "Run the foundation with \"The slope as a whole\" ticked first";

/// Whose body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Of {
    /// The one with the lowest F of all that count.
    #[default]
    Worst,
    /// The worst with a foot on it.
    On(usize),
    /// The worst beside a foot.
    Beside(usize),
    /// The slope's by itself.
    Itself,
}

/// What the Section shows of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Pick {
    pub shown: bool,
    of: Of,
}

/// The choice whose body, and the body.
pub(crate) fn ui(ui: &mut egui::Ui, pick: &mut Pick, s: &Slope, loads: &SupportLoads) {
    let places = Places::of(&loads.feet);
    let foot = |k: usize| (s.feet.get(k)).map_or(String::new(), |f| places.named(&f.foot));
    let name = |of: Of| match of {
        Of::Worst => "The lowest F of all that count".to_owned(),
        Of::On(k) => format!("Foot {} on it", foot(k)),
        Of::Beside(k) => format!("Beside foot {}", foot(k)),
        Of::Itself => "The slope by itself, wherever it is worst".into(),
    };
    egui::ComboBox::from_id_salt("foundation-slope-body")
        .selected_text(name(pick.of))
        .width(260.0)
        .show_ui(ui, |ui| {
            let feet = (0..s.feet.len()).flat_map(|k| [Of::On(k), Of::Beside(k)]);
            for of in std::iter::once(Of::Worst).chain(feet).chain([Of::Itself]) {
                ui.selectable_value(&mut pick.of, of, name(of));
            }
        });
    let found: Option<(Under, &Body)> = match pick.of {
        Of::Worst => s.lowest().map(|(_, u, b)| (u, b)),
        Of::On(k) => s.feet.get(k).and_then(|f| f.lowest_on()),
        Of::Beside(k) => (s.feet.get(k))
            .filter(|f| f.beside.open.is_none())
            .and_then(|f| Some((Under::Nothing, f.beside.body.as_ref()?))),
        Of::Itself => s.by_itself.body.as_ref().map(|b| (Under::Nothing, b)),
    };
    let Some((under, body)) = found else {
        ui.weak("Nothing pushes a body to slide there, or there is no answer.");
        return;
    };
    let so_far = match s.stopped {
        Some(_) => "NOT ON THE SAFE SIDE, the search is not finished; the lowest found so far: ",
        None => "",
    };
    let words = format!("{so_far}{}", places.said(&sentence(body, under, loads)));
    let text = egui::RichText::new(&words).strong();
    let text = match body.factor < 1.0 || s.stopped.is_some() {
        true => text.color(crate::notes::colour(ui, &words)),
        false => text,
    };
    ui.add(egui::Label::new(text).wrap());
    draw(ui, body, &words, loads);
}

/// F and the body in one sentence.
fn sentence(b: &Body, under: Under, loads: &SupportLoads) -> String {
    let which = match under {
        Under::Nothing if b.near.is_none() => "of the slope by itself".to_owned(),
        Under::Nothing => b.place(),
        _ => format!("{}, {}", b.place(), under.words(loads)),
    };
    let shape = b.shape();
    format!(
        "F = {} for the worst body {which}: {shape}.",
        ohl_foundation_calc::slope::f_of(b.factor)
    )
}

/// Draws `b` to scale, sliding to the right.
#[allow(clippy::cast_possible_truncation)]
fn draw(ui: &mut egui::Ui, b: &Body, words: &str, loads: &SupportLoads) {
    const LEFT: f32 = 48.0;
    const LOW: f32 = 34.0;
    let d = &b.drawn;
    let size = ui.available_size().max(vec2(420.0, 240.0));
    let (r, p) = ui.allocate_painter(size, egui::Sense::hover());
    let area = r.rect.shrink(4.0);
    let dark = ui.visuals().dark_mode;
    let ink = ui.visuals().text_color();
    let faint = ink.gamma_multiply(0.45);
    let [water, slides] = if dark {
        [
            Color32::from_rgb(90, 170, 255),
            Color32::from_rgb(255, 160, 80),
        ]
    } else {
        [Color32::from_rgb(0, 90, 190), Color32::from_rgb(176, 74, 0)]
    };
    let small = FontId::proportional(12.0);

    let all = || d.surface.iter().chain(&d.slices);
    let least = |k: usize| all().map(|v| v[k]).fold(f64::INFINITY, f64::min);
    let most = |k: usize| all().map(|v| v[k]).fold(f64::NEG_INFINITY, f64::max);
    let [left, right, bottom, top] = [least(0), most(0), least(1), most(1)];
    if !(right > left && bottom.is_finite()) {
        return;
    }
    let below = 0.15 * (top - bottom).max(1.0);
    let (low, high) = (bottom - below, top + 0.6 * below);
    let scale = ((area.width() - LEFT) / (right - left) as f32)
        .min((area.height() - LOW) / (high - low) as f32);
    let zero = pos2(area.left() + LEFT, area.top());
    let to = |v: [f64; 2]| -> Pos2 {
        pos2(
            zero.x + (v[0] - left) as f32 * scale,
            zero.y + (high - v[1]) as f32 * scale,
        )
    };
    let end = to([right, low]);
    let ground = egui::Rect::from_two_pos(zero, end);
    let q = p.with_clip_rect(ground);
    let line = |points: &[[f64; 2]]| points.iter().map(|v| to(*v)).collect::<Vec<_>>();

    for w in d.slices.windows(2) {
        let up = |v: [f64; 2]| [v[0], height_on(&d.surface, v[0])];
        let quad = vec![to(w[0]), to(w[1]), to(up(w[1])), to(up(w[0]))];
        let fill = slides.gamma_multiply(0.22);
        q.add(Paint::convex_polygon(quad, fill, Stroke::new(0.8, slides)));
    }
    for u in &d.under {
        q.add(Paint::line(line(u), Stroke::new(1.0, faint)));
    }
    if d.water.len() > 1 {
        let stroke = Stroke::new(1.5, water);
        q.extend(Paint::dashed_line(&line(&d.water), stroke, 7.0, 5.0));
    }
    for (k, [from, until, base]) in &d.feet {
        let above = height_on(&d.surface, 0.5 * (from + until)).max(base + 0.1);
        let rect = egui::Rect::from_two_pos(to([*from, *base]), to([*until, above]));
        q.rect_filled(rect, 0.0, faint);
        q.rect_stroke(rect, 0.0, Stroke::new(1.2, ink), egui::StrokeKind::Middle);
        if let Some(f) = loads.feet.get(*k) {
            let at = rect.center_top() - vec2(0.0, 3.0);
            q.text(at, Align2::CENTER_BOTTOM, &f.id, small.clone(), ink);
        }
    }
    q.add(Paint::line(line(&d.surface), Stroke::new(2.0, ink)));
    q.add(Paint::line(line(&d.slices), Stroke::new(2.5, slides)));
    if let Some(c) = b.crack {
        let crack = [[c, height_on(&d.surface, c)], [c, height_on(&d.slices, c)]];
        q.add(Paint::line(line(&crack), Stroke::new(3.0, water)));
        let at = to(crack[0]) + vec2(4.0, -4.0);
        q.text(
            at,
            Align2::LEFT_BOTTOM,
            "crack, full of water",
            small.clone(),
            water,
        );
    }
    // The way it slides.
    if let [.., a, z] = d.slices[..] {
        let way = (to(z) - to(a)).normalized() * 34.0;
        q.arrow(to(z), way, Stroke::new(2.0, slides));
    }

    // How far and how high, m.
    let gap = step(scale);
    let ticks = |from: f64, until: f64| {
        let first = (from / gap).ceil() as i64;
        (first..=(until / gap).floor() as i64).map(move |k| k as f64 * gap)
    };
    let said = |v: f64| match gap < 1.0 {
        true => format!("{v:.1}"),
        false => format!("{v:.0}"),
    };
    for v in ticks(left, right) {
        let x = to([v, low]).x;
        let stroke = Stroke::new(1.0, ink);
        p.line_segment([pos2(x, end.y), pos2(x, end.y + 5.0)], stroke);
        let at = pos2(x, end.y + 6.0);
        p.text(at, Align2::CENTER_TOP, said(v), small.clone(), ink);
    }
    for v in ticks(low, high) {
        let y = to([left, v]).y;
        let stroke = Stroke::new(1.0, ink);
        p.line_segment([pos2(zero.x - 5.0, y), pos2(zero.x, y)], stroke);
        let at = pos2(zero.x - 7.0, y);
        p.text(
            at,
            Align2::RIGHT_CENTER,
            format!("{} m", said(v)),
            small.clone(),
            ink,
        );
    }
    let note = "m along the way it slides, and up from the surface in the structure's middle; \
                water broken, undersides of the layers thin";
    let at = pos2(zero.x, end.y + 20.0);
    p.text(
        at,
        Align2::LEFT_TOP,
        note,
        FontId::proportional(11.0),
        faint,
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, words));
}
