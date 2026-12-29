// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Which sections a construction output takes: those strung over a range
//! of structures ([`sections_between`]) and the sections of one pull
//! ([`pull_chain`], [`pull_ahead`]).

use std::collections::{BTreeSet, HashMap};

use ohl_line::Line;

/// The sections of `line` with a span between two structures of the run
/// from structure `from` to structure `to` (both included) along an
/// alignment holding both, in the line's order. Refused when no
/// alignment's run holds both.
pub fn sections_between(line: &Line, from: &str, to: &str) -> Result<Vec<String>, String> {
    let views = line.alignment_views();
    let range = views.iter().find_map(|v| {
        let run: Vec<&String> = v.run().collect();
        let a = run.iter().position(|s| *s == from)?;
        let b = run.iter().position(|s| *s == to)?;
        let (a, b) = (a.min(b), a.max(b));
        Some(
            run[a..=b]
                .iter()
                .map(|s| s.as_str())
                .collect::<BTreeSet<&str>>(),
        )
    });
    let Some(range) = range else {
        return Err(format!(
            "no alignment runs through both {from} and {to} (structures on one alignment, \
             in its run)"
        ));
    };
    Ok(line
        .sections
        .iter()
        .filter(|s| {
            s.points.windows(2).any(|w| {
                range.contains(w[0].structure.as_str()) && range.contains(w[1].structure.as_str())
            })
        })
        .map(|s| s.id.clone())
        .collect())
}

/// The wire each section is strung with, as its route's library set reads
/// it ([`Line::route_wires`]), by the section's id: made once for a reader of
/// many sections ([`Line::section_wire`] passes over the whole line for each).
pub fn wires_of(line: &Line) -> HashMap<&str, String> {
    let mut out = HashMap::with_capacity(line.sections.len());
    for (s, wire) in line.sections.iter().zip(line.route_wires().sections) {
        // (The first of an id, as a search finds it.)
        out.entry(s.id.as_str()).or_insert(wire);
    }
    out
}

/// The section continuing a pull ahead of section `id`: of the same
/// conductor path and the same wire, its first point at the structure of
/// `id`'s last point (the wire runs on through the blocks there). None at
/// the pull's end; refused when several could.
pub fn pull_ahead(line: &Line, id: &str) -> Result<Option<String>, String> {
    pull_ahead_in(line, id, &path_of(line), &wires_of(line))
}

/// Each section's conductor path (its index in
/// [`ohl_line::electrical::conductor_paths`]).
fn path_of(line: &Line) -> HashMap<String, usize> {
    // With the line's lookups (the same answers, found faster).
    ohl_line::lookups::indexed(line, None, || ohl_line::electrical::conductor_paths(line))
        .into_iter()
        .enumerate()
        .flat_map(|(k, ids)| ids.into_iter().map(move |id| (id, k)))
        .collect()
}

fn pull_ahead_in(
    line: &Line,
    id: &str,
    paths: &HashMap<String, usize>,
    wires: &HashMap<&str, String>,
) -> Result<Option<String>, String> {
    let section = line
        .sections
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("no section {id}"))?;
    let Some(end) = section.points.last() else {
        return Ok(None);
    };
    let wire = wires.get(id);
    let path = paths.get(id);
    let next: Vec<&ohl_line::Section> = line
        .sections
        .iter()
        .filter(|s| s.id != id)
        .filter(|s| {
            s.points
                .first()
                .is_some_and(|p| p.structure == end.structure)
        })
        .filter(|s| paths.get(&s.id) == path)
        .filter(|s| wires.get(s.id.as_str()) == wire)
        .collect();
    match next.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one.id.clone())),
        many => Err(format!(
            "at structure {} the pull could go on into {} sections ({}): pick the last \
             section before it",
            end.structure,
            many.len(),
            many.iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The sections of one pull from section `first` to section `last` (both
/// included), following [`pull_ahead`]. Refused when `last` is not
/// reached.
pub fn pull_chain(line: &Line, first: &str, last: &str) -> Result<Vec<String>, String> {
    let (paths, wires) = (path_of(line), wires_of(line));
    let mut chain = vec![first.to_owned()];
    if !line.sections.iter().any(|s| s.id == first) {
        return Err(format!("no section {first}"));
    }
    while chain.last().is_some_and(|c| c != last) {
        let here = chain.last().expect("one at least").clone();
        match pull_ahead_in(line, &here, &paths, &wires)? {
            Some(next) if !chain.contains(&next) => chain.push(next),
            _ => {
                return Err(format!(
                    "section {last} is not ahead of {first} in one pull (the pull ends after \
                     {here})"
                ));
            }
        }
    }
    Ok(chain)
}

/// Every section ahead of `first` in its pull, `first` included, as far
/// as the pull goes (at most `most`); where it could go on into several
/// sections it stops and says why.
pub fn pull_sections(line: &Line, first: &str, most: usize) -> (Vec<String>, Option<String>) {
    let (paths, wires) = (path_of(line), wires_of(line));
    let mut chain = vec![first.to_owned()];
    while chain.len() < most {
        let here = chain.last().expect("one at least").clone();
        match pull_ahead_in(line, &here, &paths, &wires) {
            Ok(Some(next)) if !chain.contains(&next) => chain.push(next),
            Ok(_) => return (chain, None),
            Err(e) => return (chain, Some(e)),
        }
    }
    (chain, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small synthetic country: sections joined at strain towers.
    fn country() -> Line {
        ohl_synth::country(&ohl_synth::Settings {
            pylons: 60,
            section_spans: 4.0,
            ..Default::default()
        })
        .unwrap()
        .line
    }

    #[test]
    fn a_pull_runs_through_consecutive_sections_of_one_wire() {
        let line = country();
        // A section with one ahead of it.
        let (first, next) = line
            .sections
            .iter()
            .find_map(|s| {
                pull_ahead(&line, &s.id)
                    .ok()
                    .flatten()
                    .map(|n| (s.id.clone(), n))
            })
            .expect("a pull of two sections");
        let a = line.sections.iter().find(|s| s.id == first).unwrap();
        let b = line.sections.iter().find(|s| s.id == next).unwrap();
        assert_eq!(
            a.points.last().unwrap().structure,
            b.points[0].structure,
            "joined at one structure"
        );
        let wires = wires_of(&line);
        assert_eq!(wires[a.id.as_str()], wires[b.id.as_str()]);
        assert_eq!(
            pull_chain(&line, &first, &next).unwrap(),
            vec![first.clone(), next.clone()]
        );
        assert_eq!(
            pull_chain(&line, &first, &first).unwrap(),
            vec![first.clone()]
        );
        // Backwards is not one pull.
        assert!(pull_chain(&line, &next, &first).is_err());
        let (all, _) = pull_sections(&line, &first, 1000);
        assert!(all.len() >= 2 && all[..2] == [first, next]);
    }

    #[test]
    fn a_range_of_structures_takes_the_sections_strung_over_it() {
        let (line, _) = crate::tests::example();
        // T1 to T3: S1 and S2 (both T1..T5), and S3 has no span in it.
        assert_eq!(
            sections_between(&line, "T1", "T3").unwrap(),
            vec!["S1".to_owned(), "S2".to_owned()]
        );
        assert_eq!(
            sections_between(&line, "T3", "T1").unwrap(),
            vec!["S1".to_owned(), "S2".to_owned()]
        );
        assert!(sections_between(&line, "T1", "nowhere").is_err());
    }
}
