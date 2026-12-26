// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the structures stand on ([`ohl_line::Structure::foundation`];
//! decided 2026-12-23): the project's foundations and grounds found by the
//! ids the structures name, how far a ground was taken from the structure,
//! whether it is confirmed there; the structure window's part and the
//! Structures table's columns of it; what OHL-Structure is handed.
//!
//! Links only: nothing is calculated here, and no result of the line reads
//! them.

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui;
use ohl_foundation_model::choice::{Choice, StandsOn};
use ohl_foundation_model::foundation::{FOUNDATION_FILE_EXTENSION, FoundationType};
use ohl_foundation_model::ground::{GROUND_FILE_EXTENSION, GroundProfile};
use ohl_foundation_model::library::{Named, the_one};
use ohl_foundation_model::parts::{self, List, PARTS_FILE_EXTENSION, PARTS_FOLDER};
use ohl_line::{GroundConfirmed, Structure, StructureFoundation};
use ohl_structure_loads::{PlacedFoundation, PlacedSurface, PlacedTerrain};

use crate::editors::StructureForm;
use crate::model::{FOUNDATION_PARTS, FOUNDATIONS, GROUNDS, Model};

/// How far, m, a structure may stand from where its ground was confirmed for
/// it and still have it confirmed. Measured level: the height of its base
/// says nothing of which ground it is on. One metre, because the same
/// structure read from another survey, or put back on its alignment point,
/// lands centimetres to decimetres beside where it was, and a foundation is
/// metres wide, so it is on the same ground; a structure really moved goes
/// further, and is then to be confirmed again.
pub const CONFIRMED_WITHIN: f64 = 1.0;

/// Whether a structure's ground is confirmed for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Confirmed {
    /// It has no ground.
    NoGround,
    /// No, or another ground was.
    No,
    /// Yes, where it stands.
    Here,
    /// For the same ground, but that far from here, m.
    Elsewhere(f64),
}

/// Whether the ground of `f` is confirmed for a structure standing at `at`.
pub fn confirmed(f: &StructureFoundation, at: [f64; 3]) -> Confirmed {
    if f.ground.is_none() {
        return Confirmed::NoGround;
    }
    let Some(was) = f.confirmed_at() else {
        return Confirmed::No;
    };
    let d = (was[0] - at[0]).hypot(was[1] - at[1]);
    if d <= CONFIRMED_WITHIN {
        Confirmed::Here
    } else {
        Confirmed::Elsewhere(d)
    }
}

impl Confirmed {
    /// In words (empty: no ground).
    fn words(self) -> String {
        match self {
            Self::NoGround => String::new(),
            Self::No => "not confirmed".into(),
            Self::Here => "confirmed".into(),
            Self::Elsewhere(d) => format!("not confirmed here, but {d:.1} m away"),
        }
    }
}

/// A file of the project: its name, what it says it is, its values (why not,
/// when it does not read).
type Read<T> = (String, Named, Result<T, String>);

/// The project's foundations and grounds.
#[derive(Debug, Default)]
pub struct Library {
    foundations: Vec<Read<FoundationType>>,
    grounds: Vec<Read<GroundProfile>>,
}

impl Library {
    /// Those of the project's files (a line file: beside its structure
    /// types).
    pub fn of(model: &Model) -> Self {
        Self::read(&Self::texts(model))
    }

    /// Its files as they are: the foundations', the grounds', then the
    /// libraries' the foundations name entries of, by name.
    pub fn texts(model: &Model) -> [Vec<(String, String)>; 3] {
        let files = |kind: &str, dir: PathBuf, extension: &str| match model.session() {
            Some(s) => s.library_files(kind).unwrap_or_default(),
            None => (ohl_core::files::files_with_extension(&dir, extension).into_iter())
                .filter_map(|f| {
                    let name = f.file_name()?.to_string_lossy().into_owned();
                    Some((name, std::fs::read_to_string(&f).ok()?))
                })
                .collect(),
        };
        let beside = crate::model::structures_dir(&model.sources);
        let foundations = files(
            FOUNDATIONS,
            beside.join("Foundations"),
            FOUNDATION_FILE_EXTENSION,
        );
        // (Only libraries some foundation names an entry of.)
        let named: Vec<List> = (foundations.iter())
            .flat_map(|(_, t)| parts::named(t))
            .collect();
        let mut library = Vec::new();
        if named.iter().any(|l| List::OWN.contains(l)) {
            let dir = beside.join(PARTS_FOLDER);
            library.extend(files(FOUNDATION_PARTS, dir, PARTS_FILE_EXTENSION));
        }
        if named.contains(&List::Bolt) {
            let dir = beside.join(ohl_structures::bolts::BOLTS_FOLDER);
            let extension = ohl_structures::bolts::BOLT_FILE_EXTENSION;
            library.extend(files("bolts", dir, extension));
        }
        if named.contains(&List::Material) {
            let extension = ohl_sections::SECTION_FILE_EXTENSION;
            library.extend(files("sections", model.sections_folder(), extension));
        }
        let grounds = files(GROUNDS, beside.join("Grounds"), GROUND_FILE_EXTENSION);
        [foundations, grounds, library]
    }

    /// What `texts` say. A file that says no id is left out: nothing can name
    /// it.
    pub fn read([foundations, grounds, library]: &[Vec<(String, String)>; 3]) -> Self {
        fn all<T>(
            texts: &[(String, String)],
            parse: impl Fn(&str) -> Result<T, String>,
        ) -> Vec<Read<T>> {
            (texts.iter())
                .filter_map(|(f, text)| Some((f.clone(), Named::read(text)?, parse(text))))
                .collect()
        }
        let library = library.iter().map(|(f, t)| (f.clone(), Ok(t.clone())));
        let parts = ohl_foundation_link::library::read_texts(library);
        Self {
            foundations: all(foundations, |t| FoundationType::parse_with(t, &parts)),
            grounds: all(grounds, GroundProfile::parse),
        }
    }

    /// The foundation with the id `id`, or why none is taken.
    pub fn foundation(&self, id: &str) -> Result<&FoundationType, String> {
        one(&self.foundations, "foundation", id)
    }

    /// The ground with the id `id`, or why none is taken.
    pub fn ground(&self, id: &str) -> Result<&GroundProfile, String> {
        one(&self.grounds, "ground", id)
    }

    /// The Structures table's words on what `s` stands on: what is wrong
    /// first, then how far the ground was taken and whether it is confirmed.
    pub fn words(&self, s: &Structure, crs: Option<&str>) -> String {
        let Some(f) = s.foundation.as_deref() else {
            return String::new();
        };
        let mut out = Vec::new();
        match f.foundation_type.as_deref().map(|id| self.foundation(id)) {
            Some(Err(e)) => out.push(e),
            Some(Ok(f)) => out.extend(entries_to_confirm(f)),
            None => {}
        }
        if let Some(id) = f.ground.as_deref() {
            match self.ground(id) {
                Ok(g) => out.push(distance(g, s.position, crs)),
                Err(e) => out.push(e),
            }
            out.push(confirmed(f, s.position).words());
        }
        out.join("; ")
    }
}

/// The entries of the library `f` takes values from that are invented or that
/// nobody has confirmed, in words.
pub fn entries_to_confirm(f: &FoundationType) -> Option<String> {
    let all: Vec<String> = (f.entries_to_confirm().iter())
        .map(|(entry, o)| format!("{entry} ({})", o.words()))
        .collect();
    (!all.is_empty()).then(|| format!("values nobody has confirmed: {}", all.join("; ")))
}

/// The one of `all` with the id `id`, or why none is taken.
fn one<'a, T>(all: &'a [Read<T>], what: &str, id: &str) -> Result<&'a T, String> {
    let files = all.iter().map(|(f, n, t)| (f.as_str(), n, t));
    let t = the_one(files, id).map_err(|e| e.words(what, id))?;
    (t.as_ref()).map_err(|e| format!("{what} {id} does not read: {e}"))
}

/// How far from `at` the ground was taken, in words.
fn distance(g: &GroundProfile, at: [f64; 3], crs: Option<&str>) -> String {
    match g.distance_to(at, crs) {
        Ok(d) => format!("ground taken {d:.1} m away"),
        Err(e) => format!("distance {e}"),
    }
}

/// The line's coordinate system as its grounds are compared with it (none:
/// not said).
pub fn crs_of(line: &ohl_line::Line) -> Option<&str> {
    Some(line.crs.trim()).filter(|c| !c.is_empty())
}

/// What OHL-Structure is told each structure stands on, by structure id.
pub fn placed(model: &Model) -> HashMap<String, PlacedFoundation> {
    let line = &model.line;
    (line.structures.iter())
        .map(|s| (s.id.clone(), placed_one(s, crs_of(line))))
        .collect()
}

/// The same of `s` alone, without what [`see_terrain`] sees: that is looked at
/// for the structures handed over only.
pub fn placed_one(s: &Structure, crs: Option<&str>) -> PlacedFoundation {
    let f = stands_on(s);
    PlacedFoundation {
        foundation_type: f.foundation,
        ground: f.ground,
        confirmed: f.confirmed,
        at: s.position,
        crs: crs.map(str::to_owned),
        right_deg: Some(s.orientation_deg),
        surface: None,
        terrain: None,
    }
}

/// Puts what `terrain` is where `s` stands into `f`: how it falls there, and
/// its heights round it.
pub fn see_terrain(f: &mut PlacedFoundation, terrain: &ohl_terrain::Terrain, s: &Structure) {
    f.surface = surface(terrain, s);
    f.terrain = round(terrain, s);
}

/// How far round a structure's middle the terrain is looked at, m: about
/// where the feet of a lattice tower stand.
const ROUND: [f64; 2] = [2.5, 5.0];

/// How `terrain` falls where `s` stands, in the structure's own directions;
/// none: it does not go all round it. (In a ground made in pieces those there
/// are made: for a structure handed over, on its thread.)
pub fn surface(terrain: &ohl_terrain::Terrain, s: &Structure) -> Option<PlacedSurface> {
    let mut points = Vec::with_capacity(17);
    let mut look = |right: f64, ahead: f64| {
        let [x, y, _] =
            ohl_line::links::from_structure_axes(s.orientation_deg, [right, ahead, 0.0]);
        let z = terrain.height(s.position[0] + x, s.position[1] + y)?;
        points.push([right, ahead, z - s.position[2]]);
        Some(())
    };
    look(0.0, 0.0)?;
    for r in ROUND {
        for k in 0..8 {
            let (sin, cos) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
            look(r * sin, r * cos)?;
        }
    }
    let up = points[0][2];
    PlacedSurface::through(&points).map(|p| PlacedSurface { up, ..p })
}

/// The net of heights round a structure handed over: a point every metre, 80 m
/// to each side. The ground a foundation needs beside it goes 20 m to 60 m as
/// a rule, and the terrain's own points lie half a metre to two apart.
const NET: (f64, usize) = (1.0, 80);

/// The heights of `terrain` round `s`, in the structure's own directions and
/// above its place in the line; none: there is none where it stands.
///
/// Expected cost: some 10 ms for a terrain with points every metre.
pub fn round(terrain: &ohl_terrain::Terrain, s: &Structure) -> Option<PlacedTerrain> {
    let [x, y, z] = s.position;
    terrain.height(x, y)?;
    let (step, half) = NET;
    let side = 2 * half + 1;
    #[allow(clippy::cast_precision_loss)]
    let reach = half as f64;
    // For each point of the net the longest side of the triangle it lies in.
    // (A triangle can come more than once, the long ones most often.)
    let mut apart = vec![0.0_f64; side * side];
    let mut seen = std::collections::HashSet::new();
    let (sin, cos) = s.orientation_deg.to_radians().sin_cos();
    let far = step * reach * std::f64::consts::SQRT_2;
    terrain.triangles_near_indexed(x, y, far, |k, c| {
        if !seen.insert(k) {
            return;
        }
        let long = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let longest = long(c[0], c[1]).max(long(c[1], c[2])).max(long(c[2], c[0]));
        // In steps from the net's corner, right and ahead.
        let c = c.map(|p| {
            let [e, n] = [p[0] - x, p[1] - y];
            [e * cos + n * sin, n * cos - e * sin].map(|v| v / step + reach)
        });
        for [i, j] in points_in(c, side) {
            let a = &mut apart[j * side + i];
            *a = a.max(longest);
        }
    });
    Some(PlacedTerrain::new(step, half, &apart, |[right, ahead]| {
        let [a, b, _] =
            ohl_line::links::from_structure_axes(s.orientation_deg, [right, ahead, 0.0]);
        Some(terrain.height(x + a, y + b)? - z)
    }))
}

/// The whole points from 0 to below `side` each way in the triangle `c`, those
/// on its edges too.
fn points_in(c: [[f64; 2]; 3], side: usize) -> impl Iterator<Item = [usize; 2]> {
    let range = move |k: usize| {
        let of = c.map(|p| p[k]);
        let low = of.into_iter().fold(f64::MAX, f64::min) - 1e-9;
        let high = of.into_iter().fold(f64::MIN, f64::max) + 1e-9;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = low.ceil().max(0.0) as usize..(high.floor() + 1.0).max(0.0) as usize;
        whole.start..whole.end.min(side)
    };
    let cross = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    let turn = cross(c[0], c[1], c[2]).signum();
    range(1)
        .flat_map(move |j| range(0).map(move |i| [i, j]))
        .filter(move |[i, j]| {
            #[allow(clippy::cast_precision_loss)]
            let p = [*i as f64, *j as f64];
            (0..3).all(|k| turn * cross(c[k], c[(k + 1) % 3], p) >= -1e-9)
        })
}

/// What `s` stands on, as OHL-Foundations and OHL-Structure are told.
pub fn stands_on(s: &Structure) -> StandsOn {
    let f = s.foundation.as_deref().cloned().unwrap_or_default();
    StandsOn {
        confirmed: confirmed(&f, s.position) == Confirmed::Here,
        foundation: f.foundation_type,
        ground: f.ground,
    }
}

/// The edit a choice of OHL-Foundations comes to.
pub struct Taken {
    /// In words, for Undo.
    pub what: String,
    /// The command.
    pub command: ohl_session::Command,
    /// What the structure stands on after it.
    pub stands_on: StructureFoundation,
}

/// What the line says structure `c` is for stands on, where that is newer
/// than the choice: neither what was chosen, nor what the line said then, nor
/// what it took from there last (`last`).
pub fn newer(model: &Model, c: &Choice, last: Option<&StandsOn>) -> Option<StandsOn> {
    let now = stands_on(model.line.structure(&c.structure)?);
    (now != c.stands_on && now != c.instead_of && Some(&now) != last).then_some(now)
}

/// The edit that makes structure `id` stand on what was chosen for it in
/// OHL-Foundations (none: it does already). **The line stays the truth:**
/// where it says neither what it said when the choice was made nor what it
/// took from there last (`last`), nothing is changed, and why is said.
pub fn take(
    model: &Model,
    id: &str,
    c: &Choice,
    last: Option<&StandsOn>,
) -> Result<Option<Taken>, String> {
    let s =
        (model.line.structure(id)).ok_or_else(|| format!("{id} is not in the line any more"))?;
    let now = stands_on(s);
    if c.structure != id {
        return Err(format!("The choice is for {:?}, not for {id}", c.structure));
    }
    if now == c.stands_on {
        return Ok(None);
    }
    if let Some(now) = newer(model, c, last) {
        return Err(format!(
            "OHL-Foundations chose for {id}: {}.\n\nThe line says something else by now: {}. (When \
             it was chosen: {}.)\n\nThe line stays as it is. To have the other one, use it again in \
             OHL-Foundations, which shows what the line says now, or pick it in the structure's \
             window here.",
            c.stands_on.words(),
            now.words(),
            c.instead_of.words()
        ));
    }
    model
        .can_edit()
        .map_err(|e| format!("{}: {e}", c.stands_on.words()))?;
    let mut form = StructureForm::of(model, id).ok_or_else(|| format!("{id} cannot be edited"))?;
    let mut f = with_ids(
        &form.foundation,
        c.stands_on.foundation.clone(),
        c.stands_on.ground.clone(),
    );
    f.confirmed = (f.ground.clone())
        .filter(|_| c.stands_on.confirmed)
        .map(|ground| GroundConfirmed {
            ground,
            at: c.at.unwrap_or(s.position),
        });
    form.foundation = f.clone();
    let (_, command) = form.command(model.stored_line())?;
    Ok(Some(Taken {
        what: format!("What {id} stands on (OHL-Foundations)"),
        command,
        stands_on: f,
    }))
}

/// The Structures table's words for every structure that stands on
/// something, by structure id (the files read once; none at all where no
/// structure names one).
pub fn table_words(line: &ohl_line::Line, model: &Model) -> HashMap<String, String> {
    if !line.structures.iter().any(Structure::has_foundation) {
        return HashMap::new();
    }
    let library = Library::of(model);
    (line.structures.iter())
        .filter(|s| s.has_foundation())
        .map(|s| (s.id.clone(), library.words(s, crs_of(line))))
        .collect()
}

/// `f` with the foundation and the ground of these ids (empty: none); a
/// confirmation goes when the ground is another one.
pub fn with_ids(
    f: &StructureFoundation,
    foundation: Option<String>,
    ground: Option<String>,
) -> StructureFoundation {
    StructureFoundation {
        confirmed: (f.confirmed.clone()).filter(|c| ground.as_ref() == Some(&c.ground)),
        foundation_type: foundation,
        ground,
    }
}

const HELP: &str = "Which foundation this structure stands on and which ground is there: files of \
     the project, made in OHL-Foundations (Open in OHL-Foundations\u{2026}), which \
     calculates them. Nothing of the line is calculated from them, so no result gets out of date.";

const NONE_YET: &str = "The project has no foundations and no grounds yet: make them in \
     OHL-Foundations; saved there, they are kept in the project.";

/// The structure window's part: the foundation, the ground, confirmed or
/// not.
pub fn form_ui(ui: &mut egui::Ui, f: &mut StructureForm, model: &Model) {
    let now = &f.foundation;
    let said: Vec<&str> = [&now.foundation_type, &now.ground]
        .into_iter()
        .filter_map(|x| x.as_deref())
        .collect();
    let title = match said.is_empty() {
        true => "Foundation and ground: none".to_owned(),
        false => format!("Foundation and ground: {}", said.join(" on ")),
    };
    egui::CollapsingHeader::new(title)
        .id_salt("structure-stands-on")
        .show(ui, |ui| {
            ui.label(egui::RichText::new(HELP).small().weak());
            let library = crate::object_list::kept_for(
                ui.ctx(),
                egui::Id::new("structure-stands-on-files"),
                model,
                &model.revisions.libraries,
                || Library::of(model),
            );
            if library.foundations.is_empty() && library.grounds.is_empty() {
                ui.label(egui::RichText::new(NONE_YET).small());
            }
            fields(ui, f, &library, crs_of(&model.line));
        });
}

fn fields(ui: &mut egui::Ui, f: &mut StructureForm, library: &Library, crs: Option<&str>) {
    let at = f.position;
    let title = |n: &Named| match n.name.is_empty() {
        true => n.id.clone(),
        false => format!("{} \u{2014} {}", n.id, n.name),
    };
    let foundations: Vec<(String, String)> = (library.foundations.iter())
        .map(|(_, n, _)| (n.id.clone(), title(n)))
        .collect();
    // (The nearest first, those whose distance is not known last.)
    let mut grounds: Vec<(f64, String, String)> = (library.grounds.iter())
        .map(|(_, n, g)| {
            let d = (g.as_ref().ok()).and_then(|g| g.distance_to(at, crs).ok());
            let away = d.map_or("distance not known".into(), |d| format!("{d:.1} m away"));
            let words = format!("{}, {away}", title(n));
            (d.unwrap_or(f64::INFINITY), n.id.clone(), words)
        })
        .collect();
    grounds.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let grounds: Vec<(String, String)> = grounds.into_iter().map(|(_, id, t)| (id, t)).collect();
    let mut problems = Vec::new();
    egui::Grid::new("structure-stands-on")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("foundation");
            let mut foundation = f.foundation.foundation_type.clone();
            pick(ui, "structure-foundation", &mut foundation, &foundations);
            ui.end_row();
            ui.label("ground");
            let mut ground = f.foundation.ground.clone();
            pick(ui, "structure-ground", &mut ground, &grounds);
            ui.end_row();
            match foundation.as_deref().map(|id| library.foundation(id)) {
                Some(Err(e)) => problems.push(e),
                Some(Ok(f)) => problems.extend(entries_to_confirm(f)),
                None => {}
            }
            f.foundation = with_ids(&f.foundation, foundation, ground);
            let Some(id) = f.foundation.ground.clone() else {
                return;
            };
            ui.label("");
            match library.ground(&id) {
                Err(e) => {
                    problems.push(e);
                    ui.weak("nothing to confirm");
                }
                Ok(g) => {
                    ui.vertical(|ui| {
                        ui.weak(distance(g, at, crs));
                        let state = confirmed(&f.foundation, at);
                        let mut on = state == Confirmed::Here;
                        if ui
                            .checkbox(&mut on, "confirmed for this structure")
                            .on_hover_text(
                                "You looked at it: this ground is the one under this structure. \
                                 It holds for this ground where the structure stands now: \
                                 another ground, a copy elsewhere or a structure moved by more \
                                 than 1 m is not confirmed",
                            )
                            .changed()
                        {
                            f.foundation.confirmed =
                                on.then_some(GroundConfirmed { ground: id, at });
                        }
                        if let Confirmed::Elsewhere(d) = state {
                            let text = format!("It was confirmed {d:.1} m from here: look again.");
                            ui.colored_label(ui.visuals().warn_fg_color, text);
                        }
                    });
                }
            }
            ui.end_row();
        });
    for p in problems {
        ui.colored_label(ui.visuals().warn_fg_color, egui::RichText::new(p).small());
    }
}

/// A box to pick one of `files` (id, words) or none.
fn pick(ui: &mut egui::Ui, salt: &str, id: &mut Option<String>, files: &[(String, String)]) {
    egui::ComboBox::from_id_salt(salt)
        .selected_text(id.as_deref().unwrap_or("(none)"))
        .width(200.0)
        .truncate()
        .show_ui(ui, |ui| {
            ui.selectable_value(id, None, "(none)");
            for (of, words) in files {
                ui.selectable_value(id, Some(of.clone()), words);
            }
        });
}
