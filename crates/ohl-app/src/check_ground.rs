// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Which ground a clearance check measured to, in words (help review
//! 2026-12-06, question 12): every ground clearance result names its
//! ground — a terrain surface by name, a survey file, or the ground built
//! from the LiDAR ground classes ("LiDAR ground: lowest point per 1 m
//! cell") — and, for a ground built from LiDAR, says NOT ON THE SAFE SIDE
//! what it leaves out ([theory](docs/theory/terrain.md#the-lowest-point-of-each-cell)).

use crate::model::Model;

/// Every line naming the ground starts with this (the results show them
/// above the table, not folded).
pub const PREFIX: &str = "Ground";

/// The NOT ON THE SAFE SIDE note of a ground built from LiDAR, `cell` its
/// cell, m.
pub fn lidar_note(cell: f64) -> String {
    format!("{PREFIX} — {}", ohl_lidar::lowest_per_cell_note(cell))
}

fn num(v: f64) -> String {
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A ground in words, and its LiDAR cell when built from LiDAR.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    /// "terrain surface "TIN 2025"", "survey file ground.csv", "LiDAR
    /// ground: lowest point per 1 m cell (classes 2)", "none".
    pub words: String,
    /// The cell, m, when it is built from LiDAR (the lowest point per
    /// cell).
    pub lidar_cell: Option<f64>,
}

/// The cell of a stored surface built from LiDAR, from its source
/// ("LiDAR classes 2, 1 m cells, sides ≤ 50 m, near the line").
pub fn lidar_cell_of_source(source: &str) -> Option<f64> {
    ohl_lidar::cell_of_source(source)
}

/// The source of a ground built from LiDAR, as a stored surface keeps it
/// ([`lidar_cell_of_source`] reads it back).
pub fn lidar_source(classes: &[u8], cell: f64, max_edge: f64, near_line: bool) -> String {
    ohl_lidar::lowest_per_cell_source(classes, cell, max_edge, near_line)
}

/// A stored surface of the project in words.
fn surface(model: &Model, name: &str) -> Ground {
    let cell = crate::surfaces::source_of(model, name)
        .as_deref()
        .and_then(lidar_cell_of_source);
    Ground {
        words: match cell {
            Some(c) => format!(
                "terrain surface \"{name}\" (built from LiDAR: lowest point per {} m cell)",
                num(c)
            ),
            None => format!("terrain surface \"{name}\""),
        },
        lidar_cell: cell,
    }
}

/// What a result says where the surface of the checks could not be read
/// (2026-12-27: before, only the log did); none: it is there, or none is
/// set.
pub fn unread(model: &Model) -> Option<String> {
    let set = model.check_surface.as_ref()?;
    let (name, why) = model.check_ground_failed.as_ref()?;
    if name != set || model.check_ground.is_some() {
        return None;
    }
    let instead = if model.ground_for_checks().is_some() {
        "the ground shown is taken instead, and where it lies lower a wire too near the ground is \
         not found"
    } else {
        "there is no ground to check, so a wire too near the ground, or a tree that can fall onto \
         one, is not found"
    };
    Some(format!(
        "NOT ON THE SAFE SIDE: the terrain surface of the checks, \"{name}\", could not be read \
         ({why}): {instead}. Safe: run again once it reads (the project opened anew), or with \
         another surface for the checks (Project › Terrain)"
    ))
}

/// What is said where nobody chose the ground that is there, though the
/// project keeps surfaces to choose from (several on a computer that has not
/// opened it before, settings kept without a choice, the ground's surface
/// deleted): the ground shown is then the one made from the LiDAR points, or
/// none (2026-12-31: without a word). None: it is chosen ([`chosen`]), or
/// there is no choice.
pub fn not_chosen(model: &Model) -> Option<String> {
    if chosen(model) {
        return None;
    }
    ohl_session::surfaces::not_chosen_words(
        &crate::surfaces::names(model),
        "on this computer",
        model.ground.is_some(),
        "choose the ground in Project › Terrain › Terrain surfaces (TIN)…, column \"ground\" (for \
         you) or \"checks\" (for everybody's checks)",
    )
}

/// Whether the ground is one somebody chose, or one being read or made: a
/// surface, a survey file, or the LiDAR points' where it was chosen so.
pub fn chosen(model: &Model) -> bool {
    let of_points = model.surface_settings.lidar_chosen()
        && (model.ground_wait.is_some() || model.ground.is_some() && model.ground_from_lidar);
    !model.ground_source.is_empty() || model.surface_read.is_some() || of_points
}

/// How [`not_chosen`] begins.
const NOT_CHOSEN: &str = "NOT ON THE SAFE SIDE: no ground is chosen on this computer";

/// [`not_chosen`] in a few words, for a view.
pub const NOT_CHOSEN_SHORT: &str =
    "No ground is chosen: Project › Terrain › Terrain surfaces (TIN)…";

/// What a result on the checks' ground says of it: that it could not be read
/// ([`unread`]), or that nobody chose it ([`not_chosen`]).
pub fn warning(model: &Model) -> Option<String> {
    match &model.check_surface {
        Some(_) => unread(model),
        None => not_chosen(model),
    }
}

/// The ground the checks use ([`Model::ground_for_checks`]) in words.
pub fn of_checks(model: &Model) -> Ground {
    if let Some(words) = unread(model) {
        return Ground {
            words,
            lidar_cell: None,
        };
    }
    if let Some(n) = &model.check_surface {
        return surface(model, n);
    }
    if let Some(n) = model.ground_source.strip_prefix("surface ") {
        return surface(model, n);
    }
    if let Some(p) = model.ground_source.strip_prefix("survey file ") {
        let name = std::path::Path::new(p)
            .file_name()
            .map_or(p.to_owned(), |n| n.to_string_lossy().into_owned());
        return Ground {
            words: format!("survey file {name}"),
            lidar_cell: None,
        };
    }
    if model.ground.is_some() && model.ground_from_lidar {
        let cell = crate::surfaces::LidarBuild::default().cell;
        let classes = model.scheme.codes_with_role("ground");
        return Ground {
            words: format!(
                "LiDAR ground: lowest point per {} m cell (classes {}, within {} m of the spans)",
                num(cell),
                classes
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
                num(model.sources.corridor)
            ),
            lidar_cell: Some(cell),
        };
    }
    match &model.ground {
        Some(_) if !model.ground_source.is_empty() => Ground {
            words: model.ground_source.clone(),
            lidar_cell: None,
        },
        Some(_) => Ground {
            words: "the ground shown".into(),
            lidar_cell: None,
        },
        None => Ground {
            words: model
                .ground_waits()
                .unwrap_or_else(|| "none (no terrain surface chosen, no LiDAR ground)".into()),
            lidar_cell: None,
        },
    }
}

/// What the results on the grounds `on` (each the name of a surface; none:
/// the checks' ground) and, with `points`, on the LiDAR points leave out
/// where files of an import are lost and gone on without
/// ([`Model::points_missing`]), in the words of a list of what was not
/// checked: the files not in the cloud, and those that were not as one of
/// the surfaces was built. First that no points are read, where the project
/// has several clouds and none is chosen ([`crate::cloud_choice`]). Empty:
/// nothing.
pub fn missing<'a>(
    model: &Model,
    on: impl IntoIterator<Item = Option<&'a str>>,
    points: bool,
) -> Vec<String> {
    use ohl_pointcloud::importing::{built_without_words, without_words};
    let unchosen = crate::cloud_choice::words;
    missing_in(
        model,
        on,
        points,
        unchosen,
        without_words,
        built_without_words,
    )
}

/// [`missing`] in the words `unchosen` of the clouds of which none is
/// chosen, `of_points` of the files not in the cloud and `of_surface` of
/// those a surface was built without.
fn missing_in<'a>(
    model: &Model,
    on: impl IntoIterator<Item = Option<&'a str>>,
    points: bool,
    unchosen: impl Fn(&[String]) -> Option<String>,
    of_points: impl Fn(&[String]) -> Option<String>,
    of_surface: impl Fn(&str, &[String]) -> Option<String>,
) -> Vec<String> {
    use ohl_pointcloud::importing::names;
    let now = model.points_missing();
    let is_now = |f: &String| {
        now.iter()
            .any(|n| names(std::slice::from_ref(n)) == f.as_str())
    };
    let mut lidar = points;
    // (Of several clouds none is read, and there is no ground: it would be
    // made of the one chosen.)
    let mut none_read = points;
    let mut built = Vec::new();
    for own in on {
        let stored = own
            .or(model.check_surface.as_deref())
            .or_else(|| model.ground_source.strip_prefix("surface "));
        let Some(name) = stored else {
            lidar |= model.ground_from_lidar && model.ground_source.is_empty();
            none_read |= model.ground.is_none();
            continue;
        };
        let Some(source) = crate::surfaces::source_of(model, name) else {
            continue;
        };
        if lidar_cell_of_source(&source).is_none() {
            continue;
        }
        // (What is missing now was when it was built, or its place is gone
        // since: the surface has not got it either.)
        lidar = true;
        let mut then = ohl_lidar::without_of_source(&source);
        then.retain(|f| !is_now(f));
        built.extend(of_surface(name, &then));
    }
    built.dedup();
    let now = lidar.then(|| of_points(now)).flatten();
    let none = none_read
        .then(|| unchosen(model.clouds_unchosen()))
        .flatten();
    none.into_iter().chain(now).chain(built).collect()
}

/// [`missing`] as notes with a result.
pub fn missing_notes<'a>(
    model: &Model,
    on: impl IntoIterator<Item = Option<&'a str>>,
    points: bool,
) -> Vec<String> {
    let none = crate::cloud_choice::words(model.clouds_unchosen());
    let words = missing(model, on, points);
    let note = |w: &String| match none.as_ref() == Some(w) {
        true => crate::cloud_choice::note(model),
        false => Some(ohl_pointcloud::importing::as_note(w)),
    };
    words.iter().filter_map(note).collect()
}

/// [`missing_notes`] of what is drawn: on the ground shown and the checks'
/// and, with `points`, the LiDAR points; and that nobody chose that ground
/// ([`not_chosen`]).
pub fn missing_shown(model: &Model, points: bool) -> Vec<String> {
    let (on, from_points) = shown(model);
    let mut out: Vec<String> = not_chosen(model).into_iter().collect();
    out.extend(missing_notes(model, on, points || from_points));
    out
}

/// What the points and the grounds shown or checked with are without, of files
/// of an import gone on without: of [`missing_shown`], for the comparison of
/// two versions of the line, which are compared without them.
pub fn files_missing(model: &Model) -> Vec<String> {
    let mut out = missing_shown(model, true);
    out.retain(|n| ohl_pointcloud::importing::is_note(n));
    out
}

/// [`missing_shown`] in one short line, for the drawing itself.
pub fn missing_drawn(model: &Model, points: bool) -> Option<String> {
    use ohl_pointcloud::importing::{built_short_words, short_note, short_words};
    let (on, from_points) = shown(model);
    let points = points || from_points;
    let missing = short_note(&missing_in(
        model,
        on,
        points,
        crate::cloud_choice::short_words,
        short_words,
        built_short_words,
    ));
    let chosen = not_chosen(model).map(|_| NOT_CHOSEN.to_owned());
    (chosen.into_iter().chain(missing)).reduce(|a, b| format!("{a} — {b}"))
}

/// The grounds something is drawn on, and whether the one shown is made of
/// the LiDAR points themselves.
fn shown(model: &Model) -> (impl Iterator<Item = Option<&str>>, bool) {
    let shown = model.ground_source.strip_prefix("surface ");
    let from_points = model.ground_from_lidar && model.ground_source.is_empty();
    (std::iter::once(None).chain(shown.map(Some)), from_points)
}

/// The lines naming the ground of a check's ground rules — `rules`: each
/// rule's name and its own surface (none: the checks' ground) — and the
/// NOT ON THE SAFE SIDE note when one is built from LiDAR. Empty without
/// ground rules.
pub fn notes<'a>(
    model: &Model,
    rules: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut cells: Vec<f64> = Vec::new();
    let mut checks_said = false;
    let mut chosen = None;
    for (rule, own) in rules {
        let (g, line) = match own {
            Some(s) => {
                let g = surface(model, s);
                let line = format!("{PREFIX} of rule \"{rule}\": {}", g.words);
                (g, line)
            }
            None if checks_said => continue,
            None => {
                checks_said = true;
                let g = of_checks(model);
                let line = format!("{PREFIX}: {}", g.words);
                if model.check_surface.is_none() {
                    chosen = not_chosen(model).map(|n| format!("{PREFIX} — {n}"));
                }
                (g, line)
            }
        };
        if let Some(c) = g.lidar_cell
            && !cells.contains(&c)
        {
            cells.push(c);
        }
        if !out.contains(&line) {
            out.push(line);
        }
        out.extend(chosen.take());
    }
    // The ground built from the LiDAR ground classes: their withheld
    // points (O41) are not in it, said.
    if !cells.is_empty() {
        let ground = model.scheme.codes_with_role("ground");
        out.extend(crate::lidar_edit::withheld_note(
            &model.withheld_counts,
            |c| ground.contains(&c),
        ));
    }
    out.extend(cells.into_iter().map(lidar_note));
    out
}

/// What an engineering impact says of the ground its clearances are measured
/// to ([`notes`], [`missing_notes`]). It takes the LiDAR points as the ground
/// and nothing else: where there is none because neither a surface nor a
/// point cloud is chosen, that is said once, with the surface to choose.
pub fn of_impact(model: &Model) -> Vec<String> {
    let mut out = notes(model, [("", None)]);
    let mut more = missing_notes(model, [None], false);
    if model.check_surface.is_none() && not_chosen(model).is_some() {
        more.retain(|n| !crate::cloud_choice::is_note(n));
    }
    out.extend(more);
    out
}

/// Whether a line of a check's notes names its ground ([`notes`]), or the
/// files its points are without ([`missing_notes`]): shown
/// above the results, not only in the folded notes.
pub fn is_ground_line(note: &str) -> bool {
    note.starts_with(&format!("{PREFIX}:"))
        || note.starts_with(&format!("{PREFIX} of rule"))
        || note.starts_with(&format!("{PREFIX} — NOT ON THE SAFE SIDE"))
        || ohl_pointcloud::importing::is_note(note)
        || crate::cloud_choice::is_note(note)
}

/// Shows the lines of `notes` that name the ground, small; a NOT ON THE
/// SAFE SIDE note as its short line, in red (2026-12-29).
pub fn show(ui: &mut eframe::egui::Ui, notes: &[String]) {
    use eframe::egui;
    for (k, n) in notes.iter().filter(|n| is_ground_line(n)).enumerate() {
        match ohl_document::is_warning(n) {
            true => crate::check_help::told_here(ui, ("ground", k), n),
            false => {
                ui.label(egui::RichText::new(n.as_str()).small());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A surface of the checks that cannot be read is said with the results
    /// (2026-12-27: before, in the log only): by the line naming the
    /// ground, in the not-safe colour, and wherever the ground is named; no
    /// longer once another surface is set, or it is read.
    #[test]
    fn a_surface_not_read_is_said_with_the_result() {
        let mut m = crate::tests::synthetic();
        assert_eq!(unread(&m), None);
        m.check_surface = Some("TIN 2025".into());
        m.check_ground = None;
        m.ensure_check_ground();
        let said = unread(&m).expect("not in the project");
        assert!(said.starts_with("NOT ON THE SAFE SIDE"), "{said}");
        for words in ["\"TIN 2025\"", "could not be read", "is not found", "Safe:"] {
            assert!(said.contains(words), "{said}");
        }
        let lines = notes(&m, [("ground 7 m", None)]);
        assert_eq!(lines, [format!("Ground: {said}")]);
        assert!(is_ground_line(&lines[0]));
        assert_eq!(crate::reports::ground_words(&m), said);
        let field = crate::field_ground::source(&m, &Default::default());
        assert_eq!(field.read().unwrap().1, Some(said));
        // Read, or another one set.
        m.check_ground = m.ground.clone();
        assert!(m.check_ground.is_some());
        assert_eq!(unread(&m), None);
        m.check_ground = None;
        m.check_surface = Some("other".into());
        assert_eq!(unread(&m), None);
    }

    #[test]
    fn lidar_sources_read_back() {
        let s = lidar_source(&[2, 9], 1.0, 50.0, true);
        assert_eq!(
            s,
            "LiDAR classes 2, 9, 1 m cells, sides ≤ 50 m, near the line"
        );
        assert_eq!(lidar_cell_of_source(&s), Some(1.0));
        assert_eq!(
            lidar_cell_of_source(&lidar_source(&[2], 0.5, 50.0, false)),
            Some(0.5)
        );
        assert_eq!(lidar_cell_of_source("ground.xml (landxml)"), None);
        let n = lidar_note(1.0);
        assert!(is_ground_line(&n) && n.contains("each 1 m cell"), "{n}");
        assert!(
            n.contains("Left out") && n.contains("Why it can be unsafe") && n.contains("Safe:")
        );
        assert!(is_ground_line("Ground: terrain surface \"a\""));
        assert!(is_ground_line(
            "Ground of rule \"r\": terrain surface \"a\""
        ));
        assert!(!is_ground_line("Ground rule lowest 3.2 m"));
    }
}
