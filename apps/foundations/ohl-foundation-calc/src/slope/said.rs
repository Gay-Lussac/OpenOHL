// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The slope as a whole in the report: the lowest F of each foot, and the
//! worst body drawn, so that a reader sees what slides.

use ohl_document::{Column, Document, Table};
use ohl_foundation_model::loads::SupportLoads;

use super::{Body, Slope};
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
            vec![of, format!("{:.3}", body.factor), under, body.words()],
            body.factor < 1.0,
        );
    };
    if let Some(b) = &s.by_itself.body {
        let of = "the slope by itself, 1 m wide".to_owned();
        row(of, b, "no foundation, no loads".into());
    }
    for f in &s.feet {
        if let Some((case, b)) = f.lowest() {
            let under = case.map_or("without the structure's loads".into(), |c| {
                loads.cases[c].title()
            });
            row(format!("foot {}", f.foot), b, under);
        }
    }
    doc.table(t);
    if let Some((foot, _, b)) = s.lowest() {
        let corners: Vec<String> = (b.base.iter())
            .map(|p| format!("{:.2}, {:.2}", p[0], p[1]))
            .collect();
        doc.figure(
            picture(b),
            format!(
                "The body with the lowest F{}, foot {}: its slices, the surface, the undersides \
                 of the layers (thin) and the water (dashed). Its base goes through (m along the \
                 way it slides, m up): {}.",
                if s.stopped.is_some() { " so far" } else { "" },
                s.feet[foot].foot,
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
        "<text x=\"4\" y=\"12\">F = {:.2}, {}</text></svg>",
        b.factor,
        escaped(&match &b.feet[..] {
            [] => "no foot on it".to_owned(),
            all => format!("on it: {}", all.join(", ")),
        })
    )
}
