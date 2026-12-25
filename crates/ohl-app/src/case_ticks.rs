// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The weather cases ticked or chosen in the views and the check windows
//! stay the same cases when the project's list changes. They are kept as
//! places in the model's list; a case removed, added before them or moved
//! (in the table, by another user, another project line) made another one
//! ticked (code review 2026-12-24). They are followed by name here, for
//! every window at once.

use ohl_weather::WeatherCase;

use crate::app::Ready;

/// Where each case of `old` is in `new`, by its name; none: gone. A case
/// with the same weather under a name not known before, in a list as long as
/// before and at the same place, is that case renamed: another weather there
/// is another case, which nobody chose.
fn moved(old: &[WeatherCase], new: &[WeatherCase]) -> Vec<Option<usize>> {
    let renamed = |k: usize| {
        let (o, n) = (&old[k], new.get(k)?);
        let as_before = WeatherCase {
            name: o.name.clone(),
            description: o.description.clone(),
            tags: o.tags.clone(),
            ..n.clone()
        };
        (old.len() == new.len() && !old.iter().any(|c| c.name == n.name) && as_before == *o)
            .then_some(k)
    };
    (old.iter().enumerate())
        .map(|(k, o)| {
            new.iter()
                .position(|n| n.name == o.name)
                .or_else(|| renamed(k))
        })
        .collect()
}

/// What is ticked or chosen follows its cases, when the list changed since
/// the last call (each frame, before any window, and after a library was
/// saved). A case that is gone is unticked, or the first one chosen in its
/// place, and that is said.
pub fn follow(r: &mut Ready) {
    let same = r.model.cases.len() == r.cases_followed.len()
        && (r.model.cases.iter().zip(&r.cases_followed)).all(|(c, n)| c.case == *n);
    if same {
        return;
    }
    let new = r.model.cases.iter().map(|c| c.case.clone()).collect();
    let old = std::mem::replace(&mut r.cases_followed, new);
    if old.is_empty() {
        return;
    }
    let to = moved(&old, &r.cases_followed);
    // (Each section's own case is none of the list's: it stays.)
    let own = crate::own_case::OWN_CASE;
    let at = |k: usize| (k == own).then_some(own).or_else(|| *to.get(k)?);
    let mut gone: Vec<(&str, usize)> = Vec::new();
    {
        let mut one = |what: &'static str, k: &mut usize, said: bool| {
            if let Some(n) = at(*k) {
                *k = n;
            } else {
                if said && *k < old.len() {
                    gone.push((what, *k));
                }
                *k = 0;
            }
        };
        one("the case shown", &mut r.case, true);
        // (Windows not open: only what they start with.)
        one("Thermal rating", &mut r.thermal.base_case, r.thermal.open);
        one("Galloping", &mut r.galloping.case, r.galloping.open);
        let w = &mut r.line_parameters;
        one("Line parameters", &mut w.case, w.open);
        let w = &mut r.building_fields;
        one("Fields at buildings", &mut w.case, w.open);
        let w = &mut r.magnetic_field.common;
        one("Magnetic field", &mut w.case, w.open);
        let w = &mut r.electric_field.common;
        one("Electric field", &mut w.case, w.open);
        let w = &mut r.reports;
        one("Reports", &mut w.case, w.open);
        if let Some(w) = &mut r.station {
            one("the structure being placed", &mut w.case, false);
        }
    }
    {
        let mut many = |what: &'static str, cases: Vec<usize>| -> Vec<usize> {
            for &k in &cases {
                if at(k).is_none() && k < old.len() {
                    gone.push((what, k));
                }
            }
            cases.into_iter().filter_map(at).collect()
        };
        let take = std::mem::take::<Vec<usize>>;
        r.vegetation.cases = many("Vegetation", take(&mut r.vegetation.cases));
        r.safety_volume.cases = many("Safety volumes", take(&mut r.safety_volume.cases));
        if let Some(c) = r.reports.solves.cases.take() {
            r.reports.solves.cases = Some(many("Reports", c));
        }
        for w in [&mut r.phase_distance, &mut r.unequal_wind] {
            let cases = std::mem::take(&mut w.cases).into_iter().collect();
            w.cases = many("Distance between conductors", cases)
                .into_iter()
                .collect();
        }
    }
    r.model.shown_cases = (r.model.shown_cases.iter())
        .filter_map(|&k| at(k))
        .collect();
    r.model.selection_case = r.model.selection_case.and_then(at);
    r.reports.wire_case = r.reports.wire_case.and_then(at);
    if let Some(c) = &mut r.model.result_case {
        c.case = c.case.and_then(at);
    }
    let mut said: Vec<String> = Vec::new();
    for (what, k) in gone {
        let text = format!("\"{}\" in {what}", old[k].name);
        if !said.contains(&text) {
            said.push(text);
        }
    }
    if !said.is_empty() {
        let text = format!(
            "weather cases that are no longer in the project were chosen: {}. They are unticked; \
             where one case is needed, the first one is taken",
            said.join(", ")
        );
        log::info!("{text}");
        r.status = Some(match r.status.take() {
            Some((m, error)) => (format!("{m}\n{text}"), error),
            None => (text, false),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_is_followed_by_its_name() {
        let list = |l: &[(&str, f64)]| -> Vec<WeatherCase> {
            let of = |(n, t): &(&str, f64)| {
                WeatherCase::still(n, ohl_core::units::Temperature::from_celsius(*t))
            };
            l.iter().map(of).collect()
        };
        let old = list(&[("cool", 15.0), ("wind", 5.0), ("hot", 80.0), ("ice", -5.0)]);
        let to = |new: &[(&str, f64)]| moved(&old, &list(new));
        let all = [Some(0), None, Some(1), Some(2)];
        assert_eq!(to(&[("cool", 15.0), ("hot", 80.0), ("ice", -5.0)]), all);
        let turned = [Some(3), Some(2), Some(1), Some(0)];
        let back = [("ice", -5.0), ("hot", 80.0), ("wind", 5.0), ("cool", 15.0)];
        assert_eq!(to(&back), turned);
        // Its conditions changed under its name: the same case.
        // Renamed in its place: too. Another weather under another name is
        // another case.
        let mut new = [
            ("cool", 16.0),
            ("high wind", 5.0),
            ("hot", 80.0),
            ("ice", -5.0),
        ];
        assert_eq!(to(&new), [Some(0), Some(1), Some(2), Some(3)]);
        new[1].1 = 6.0;
        assert_eq!(to(&new), [Some(0), None, Some(2), Some(3)]);
        assert_eq!(
            to(&[("cool", 15.0), ("new", 0.0)]),
            [Some(0), None, None, None]
        );
    }
}
