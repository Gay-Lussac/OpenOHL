// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **ice on an insulator** in a weather case, and the wind on that ice
//! (2026-12-26; approved 2026-12-13, roadmap O40).
//!
//! The insulator is taken as a cylinder of its **ice diameter** \\( D \\),
//! the diameter over its sheds, and its length \\( L \\), with the case's
//! ice, thickness \\( t \\), all round it and on its two ends
//! ([`iced`]):
//!
//! \\[ G_i = \rho g \, \frac{\pi}{4} (D + 2t)^2 (L + 2t), \qquad
//!     A_i = \max(A_w, D L) \, \frac{(D + 2t)(L + 2t)}{D L}. \\]
//!
//! Conservative, all three on purpose:
//!
//! - the gaps between the sheds are **full of ice**, and the insulator's own
//!   body is not taken out of it;
//! - a case that gives a **load per metre of wire** \\( w \\) has another
//!   thickness on every wire; here the thickest any wire can have,
//!   \\( t = \sqrt{w / (\pi \rho g)} \\), that of a wire of no diameter;
//! - the wind meets the whole iced side, and a wind area \\( A_w \\) given
//!   larger than \\( D L \\) (a drag factor in it) keeps its excess.
//!
//! That is the heavy side, so not the safe one where the wires pull a post
//! **up**: the ratings then also take less of that ice, and the structure
//! loads say it (`PostLoad::own_with_less_ice`, `ohl-loads` `post_ice`).
//!
//! No value of a standard is in here: the ice is the weather case's.
//!
//! Taken by the **fixed post insulators** ([`crate::post::own_load`]).
//! [`iced`] knows nothing of posts, so that strings can take it later. A
//! hinged post and a string have no ice of their own yet.

use ohl_weather::WeatherCase;

use crate::{InsulatorString, Line, Structure};

/// What the ice makes of an insulator ([`iced`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Iced {
    /// The weight of the ice, N (the insulator's own not in it).
    pub weight: f64,
    /// The area the wind blows on with the ice, m², in place of the bare
    /// one.
    pub wind_area: f64,
}

/// The ice of weather case `case` on an insulator of length `length` and
/// ice diameter `diameter` (over its sheds), m, whose bare wind area is
/// `wind_area`, m² (see the module's text). None: no ice in the case, or no
/// cylinder (a length or a diameter of 0).
pub fn iced(length: f64, diameter: f64, wind_area: f64, case: &WeatherCase) -> Option<Iced> {
    use std::f64::consts::FRAC_PI_4;
    let (l, d) = (length, diameter);
    if !(l > 0.0 && d > 0.0) {
        return None;
    }
    // A thickness as it is; a load per metre as thick as on a wire of no
    // diameter, the most that load can be.
    let (t, density) = case.radial_ice(ohl_core::units::Length::ZERO)?;
    let (wide, long) = (d + 2.0 * t.si(), l + 2.0 * t.si());
    let volume = FRAC_PI_4 * wide * wide * long;
    Some(Iced {
        weight: volume * density.si() * ohl_core::units::STANDARD_GRAVITY,
        wind_area: wind_area.max(d * l) * (wide * long) / (d * l),
    })
}

/// The ice on post `post` of `structure`, `length` m long, in weather case
/// `case`: the case's times the structure's local ice factor
/// ([`Line::ice_factor_at_structure`]) and, where a load case gives the
/// spans there more than the case's ([`crate::Section::case_spans`]), times
/// the largest of those. Conservative: less ice on a span takes none off the
/// post. None: no ice in the case, or no ice diameter given
/// ([`not_counted_note`]).
pub fn on_post(
    line: &Line,
    structure: &Structure,
    post: &InsulatorString,
    length: f64,
    case: &WeatherCase,
) -> Option<Iced> {
    let diameter = post.ice_diameter.filter(|_| post.post && !post.hinged)?;
    if !case.has_ice() {
        return None;
    }
    let factor =
        line.ice_factor_at_structure(&structure.id) * case_factor(line, &structure.id, |c| c.ice);
    iced(
        length,
        diameter,
        post.wind_area,
        &case.with_ice_factor(factor),
    )
}

/// The largest factor a load case puts on the ice or the wind (`of`) of a
/// span next to `structure`, in every section through it, not below 1.
pub(crate) fn case_factor(line: &Line, structure: &str, of: fn(&crate::CaseSpan) -> f64) -> f64 {
    let mut factor: f64 = 1.0;
    for s in line.sections_through(structure) {
        for (k, _) in (s.points.iter().enumerate()).filter(|(_, p)| p.structure == structure) {
            for span in [k.checked_sub(1), Some(k)].into_iter().flatten() {
                factor = factor.max(s.case_span(span).map_or(1.0, of));
            }
        }
    }
    factor
}

/// The post insulators of `line` whose own ice is not counted, in a case
/// with ice, in words: the fixed ones without an ice diameter and the hinged
/// ones, on the structures `takes` holds for. Empty: every post has its ice.
pub fn not_counted_notes(line: &Line, takes: impl Fn(&str) -> bool) -> Vec<String> {
    let of = |wanted: fn(&InsulatorString) -> bool| -> Vec<(&str, &str)> {
        (line.structures.iter())
            .filter(|s| takes(&s.id))
            .flat_map(|s| s.strings.iter().map(move |x| (s, x)))
            .filter(|(_, x)| x.post && wanted(x))
            .map(|(s, x)| (s.id.as_str(), x.label.as_str()))
            .collect()
    };
    let hinged = of(|x| x.hinged);
    let hinged = (!hinged.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE in the cases with ice: the ice on the hinged post insulators \
             themselves and the wind on it are left out (the wires' ice is in), so a post, its \
             braces and the structure can carry more than computed. Give the post a weight and a \
             wind area with its ice in them (they then count in every case): {}",
            named(&hinged)
        )
    });
    not_counted_note(&of(|x| !x.hinged && x.ice_diameter.is_none()))
        .into_iter()
        .chain(hinged)
        .collect()
}

/// What to say of the fixed posts `posts` (structure, label) without an ice
/// diameter in a case with ice (none: no such post).
pub fn not_counted_note(posts: &[(&str, &str)]) -> Option<String> {
    (!posts.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE in the cases with ice: the ice on these fixed post insulators \
             themselves and the wind on it are left out (the wires' ice is in), so a post and the \
             structure at its base can carry more weight and more moment than computed. Give \
             their ice diameter, the diameter over the sheds in the data sheet (at the post or at \
             its insulator assembly): {}",
            named(posts)
        )
    })
}

/// The first ten of `posts` by name, and how many more.
fn named(posts: &[(&str, &str)]) -> String {
    let mut names: Vec<String> = (posts.iter().take(10))
        .map(|(structure, post)| format!("{post} on {structure}"))
        .collect();
    if posts.len() > names.len() {
        names.push(format!("and {} more", posts.len() - names.len()));
    }
    names.join(", ")
}

#[cfg(test)]
#[path = "insulator_ice_tests.rs"]
mod tests;
