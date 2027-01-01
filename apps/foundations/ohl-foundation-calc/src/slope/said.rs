// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The slope as a whole in the report: the lowest F with each foot on the
//! body and beside it, and the worst body drawn, so that a reader sees what
//! slides.

use ohl_document::limit::shown_least;
use ohl_document::{Column, Document, Table};
use ohl_foundation_model::loads::SupportLoads;

use super::{Body, Slope, Under};
use crate::report::escaped;

/// Its section; `loads`: those it was calculated with.
pub(crate) fn section(doc: &mut Document, s: &Slope, loads: &SupportLoads) {
    doc.h2("The slope as a whole");
    doc.para(format!("{}.", s.in_short(loads)));
    if !s.missing.is_empty() {
        return;
    }
    let so_far = match s.stopped {
        Some(_) => "Lowest F found so far, not finished",
        None => "Lowest F",
    };
    let mut t = Table::new(vec![
        Column::text("Of"),
        Column::num(so_far),
        Column::text("Under"),
        Column::text("The body"),
    ]);
    let mut row = |of: String, body: &Body, under: String| {
        t.row_flagged(
            vec![of, shown_least(body.factor, 1.0, 3), under, body.shape()],
            body.factor < 1.0,
        );
    };
    for f in &s.feet {
        if let Some((under, b)) = f.lowest_on() {
            row(b.place(), b, under.words(loads));
        }
        if let Some(b) = f.beside.body.as_ref().filter(|_| f.beside.open.is_none()) {
            row(b.place(), b, Under::Nothing.words(loads));
        }
    }
    if let Some(b) = &s.by_itself.body {
        let of = "the slope by itself, wherever it is worst, 1 m wide".to_owned();
        row(of, b, "no foundation, no loads".into());
    }
    doc.table(t);
    if let Some((_, _, b)) = s.lowest() {
        let corners: Vec<String> = (b.base.iter())
            .map(|p| format!("{:.2}, {:.2}", p[0], p[1]))
            .collect();
        doc.figure(
            picture(b),
            format!(
                "The body with the lowest F{}, {}: its slices, the surface, the undersides \
                 of the layers (thin) and the water (dashed). Its base goes through (m along the \
                 way it slides, m up): {}.",
                if s.stopped.is_some() { " so far" } else { "" },
                b.place(),
                corners.join("; ")
            ),
        );
    }
    doc.list(s.notes.clone());
}

/// The body in the ground round it, to scale, sliding to the right.
fn picture(b: &Body) -> String {
    const WIDE: f64 = 700.0;
    let d = &b.drawn;
    let all = || d.surface.iter().chain(&d.slices);
    let [left, right] =
        [f64::min, f64::max].map(|f| all().map(|p| p[0]).reduce(f).unwrap_or_default());
    let high = all().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    let low = all().map(|p| p[1]).fold(f64::INFINITY, f64::min) - 0.1 * (right - left);
    let scale = WIDE / (right - left).max(1e-9);
    let x = |v: f64| (v - left) * scale;
    let y = |v: f64| (high - v) * scale + 20.0;
    let tall = y(low) + 6.0;
    let line = |points: &[[f64; 2]], style: &str| {
        let at: Vec<String> = (points.iter())
            .map(|p| format!("{:.1},{:.1}", x(p[0]), y(p[1]).min(tall)))
            .collect();
        format!(
            "<polyline points=\"{}\" fill=\"none\" {style}/>",
            at.join(" ")
        )
    };
    let mut out = format!(
        "<svg viewBox=\"0 0 {WIDE:.0} {tall:.0}\" width=\"100%\" style=\"max-width:760px\" \
         font-family=\"sans-serif\" font-size=\"11\">"
    );
    for u in &d.under {
        out += &line(u, "stroke=\"#999\" stroke-width=\"1\"");
    }
    if !d.water.is_empty() {
        out += &line(
            &d.water,
            "stroke=\"#1f5fa8\" stroke-width=\"1.5\" stroke-dasharray=\"6 4\"",
        );
    }
    for p in &d.slices {
        let top = super::on(&d.surface, p[0]);
        out += &line(
            &[*p, [p[0], top]],
            "stroke=\"#b04a00\" stroke-width=\"0.7\"",
        );
    }
    out += &line(&d.slices, "stroke=\"#b04a00\" stroke-width=\"2.5\"");
    out += &line(&d.surface, "stroke=\"#222\" stroke-width=\"1.5\"");
    for (_, [from, to, base]) in &d.feet {
        out += &format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#888\" \
             fill-opacity=\"0.6\" stroke=\"#222\"/>",
            x(*from),
            y(super::on(&d.surface, 0.5 * (from + to)).max(*base)),
            (to - from) * scale,
            ((super::on(&d.surface, 0.5 * (from + to)) - base) * scale).max(1.0),
        );
    }
    out + &format!(
        "<text x=\"4\" y=\"12\">F = {}, {}</text></svg>",
        super::f_of(b.factor),
        escaped(&b.place())
    )
}
