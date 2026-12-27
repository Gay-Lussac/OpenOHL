// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What OHL-Design says of a section's bimetallic model (roadmap O22
//! item 1): the Sections table's **bimetallic** cell, the section window
//! and a span's Properties. The words are the command line's
//! ([`ohl_cables::BimetallicUse::note`], [`ohl_line::bimetallic::past_knee_flag`]),
//! never a second wording: the models with smaller hot sags (a
//! compression limit, a bird cage, a gap type) are NOT ON THE SAFE SIDE
//! for the sag, and the default (compression without limit) is NOT ON THE
//! SAFE SIDE for the tension of a weather case past the knee point.

use eframe::egui;
use ohl_cables::BimetallicUse;

use crate::model::Model;

/// The bimetallic model wire type `cable` is computed with in the line of
/// `model` (its own, else the line's: [`ohl_cables::BimetallicModel::apply`]);
/// none: no core, or not in the wire library.
pub fn model_of(model: &Model, cable: &str) -> Option<BimetallicUse> {
    let c = model.library.get(cable)?;
    model.line.bimetallic.apply(c).bimetallic_model()
}

/// The flags of section `id`'s spans past the knee point in the cases it
/// is drawn in under `case`, each "case: span k: outer strands …" (as
/// solved; a case not solved says nothing). Found by a search of each
/// case's shapes: for a hover or a window, not for every row.
pub fn past_knee(model: &Model, case: usize, id: &str) -> Vec<String> {
    let mut out = Vec::new();
    for k in model.section_cases(id, case) {
        let Some(shape) = model
            .solved(k)
            .and_then(|s| s.shapes.iter().find(|x| x.section == id))
        else {
            continue;
        };
        out.extend(
            shape
                .flags
                .iter()
                .filter(|f| is_past_knee(f))
                .map(|f| format!("{}: {f}", model.case_name(k))),
        );
    }
    out
}

/// Whether a solved section's flag is one of a span past the knee point
/// ([`ohl_line::bimetallic::past_knee_flag`]).
pub fn is_past_knee(flag: &str) -> bool {
    flag.split_once(": ").is_some_and(|(span, rest)| {
        span.starts_with("span ") && rest.starts_with(ohl_line::bimetallic::PAST_KNEE)
    })
}

/// The Sections table's cell: the model's short name
/// ([`BimetallicUse::label`]), "— NOT ON THE SAFE SIDE" after a model
/// with smaller hot sags, "past the knee — tension NOT ON THE SAFE SIDE"
/// after the default when a span of a case drawn is past the knee point
/// (`past_knee`); empty without a core.
pub fn cell(model: Option<BimetallicUse>, past_knee: bool) -> String {
    match model {
        None => String::new(),
        Some(m) if !m.is_safe_for_sag() => format!("{} — NOT ON THE SAFE SIDE", m.label()),
        Some(m) if past_knee => format!(
            "{}, past the knee — tension NOT ON THE SAFE SIDE",
            m.label()
        ),
        Some(m) => format!("{} (default)", m.label()),
    }
}

/// The whole text of section `id` (wire type `cable`): its model's note
/// as the command line prints it, then the spans past the knee point in
/// the cases drawn under `case`. None without a core.
pub fn hover(model: &Model, case: usize, id: &str, cable: &str) -> Option<String> {
    let m = model_of(model, cable)?;
    let mut text = m.note(cable, &format!("section {id}"));
    let knee = past_knee(model, case, id);
    if !knee.is_empty() {
        text.push_str("\n\nPast the knee point in the cases drawn:\n");
        text.push_str(&knee.join("\n"));
    }
    Some(text)
}

/// Whether the cell or line is drawn in red, NOT ON THE SAFE SIDE: a
/// model with smaller hot sags, or the default past the knee point.
pub fn warns(model: Option<BimetallicUse>, past_knee: bool) -> bool {
    model.is_some_and(|m| !m.is_safe_for_sag() || past_knee)
}

/// A window's line **bimetallic model** for section `id` strung with
/// `cable` (none: a new section): the cell's words, in red when
/// [`warns`], the whole note on hover. Nothing without a core.
pub fn line_ui(ui: &mut egui::Ui, model: &Model, case: usize, id: Option<&str>, cable: &str) {
    let Some(m) = model_of(model, cable) else {
        return;
    };
    let knee = id.map_or_else(Vec::new, |id| past_knee(model, case, id));
    let text = cell(Some(m), !knee.is_empty());
    let mut hover = m.note(
        cable,
        &id.map_or_else(String::new, |id| format!("section {id}")),
    );
    if !knee.is_empty() {
        hover.push_str("\n\nPast the knee point in the cases drawn:\n");
        hover.push_str(&knee.join("\n"));
    }
    let mut t = egui::RichText::new(text);
    if warns(Some(m), !knee.is_empty()) {
        t = t.color(ui.visuals().error_fg_color);
    }
    ui.add(egui::Label::new(t).wrap()).on_hover_text(hover);
}

/// The cell, the warning and the flags.
#[cfg(test)]
mod tests {
    use super::*;

    /// The cell: the default says so; a limit, a bird cage and a gap type
    /// are not on the safe side; the default past the knee is not on the
    /// safe side for the tension; nothing without a core.
    #[test]
    fn the_cell_says_the_model_and_what_is_not_on_the_safe_side() {
        let limited = BimetallicUse::Limited(ohl_core::units::Stress::from_megapascals(20.0));
        assert_eq!(cell(None, true), "");
        assert_eq!(
            cell(Some(BimetallicUse::Unlimited), false),
            "compression (default)"
        );
        assert_eq!(
            cell(Some(BimetallicUse::Unlimited), true),
            "compression, past the knee — tension NOT ON THE SAFE SIDE"
        );
        assert_eq!(
            cell(Some(BimetallicUse::BirdCage), false),
            "bird cage — NOT ON THE SAFE SIDE"
        );
        assert_eq!(
            cell(Some(limited), false),
            "limited 20 MPa — NOT ON THE SAFE SIDE"
        );
        assert_eq!(
            cell(Some(BimetallicUse::Gap), true),
            "gap type — NOT ON THE SAFE SIDE"
        );
        assert!(!warns(Some(BimetallicUse::Unlimited), false));
        assert!(warns(Some(BimetallicUse::Unlimited), true));
        assert!(warns(Some(BimetallicUse::BirdCage), false));
        assert!(!warns(None, true));
        let flag =
            ohl_line::bimetallic::past_knee_flag(2, ohl_cables::mechanics::OuterState::Slack)
                .unwrap();
        assert!(is_past_knee(&flag));
        assert!(!is_past_knee("span 3: string beyond its compression"));
    }
}
