// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A structure without a type in the pylon editor: its points, wire
//! points, strings and stick drawing written as a structure type in its
//! own axes (a document only this editor holds), edited with the same
//! tools as a type, and put back on the structure on Apply — one command.
//! **Make it a type** saves the document as a structure type of the
//! project and gives the structure that type; **Make it a structure file
//! and edit it** does the same and opens the new file in the structure
//! application (a structure without a file has nothing to open there).

use std::collections::BTreeMap;
use std::path::Path;

use eframe::egui;
use eframe::egui_wgpu;
use ohl_line::{InsulatorString, Line, Structure, StructurePoint, WirePoint};
use ohl_session::{Command, Kind};
use ohl_structures::structures::{self, PlacedPoint, PlacedString, PlacedWire, to_local};
use ohl_structures::{Along, InsulatorLibrary, InsulatorLimits, LibraryItem, StringShape};
use ohl_structures::{ShapeKind, StructureType};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};

/// A structure without a type, being edited.
pub struct PlacedEditor {
    /// The structure.
    pub id: String,
    /// Its points, wire points, strings and sticks as a structure type, in
    /// its axes.
    pub doc: DocumentMut,
    /// The text when opened (or last applied).
    saved: String,
    /// The editor.
    pub workspace: crate::type_workspace::Workspace,
    /// Its strings' axial stiffness (a type has none), by label, with the
    /// library label each had: another entry gives its own.
    stiffness: BTreeMap<String, (Option<String>, f64)>,
    /// What the last action did (or why not: `true`).
    pub message: Option<(String, bool)>,
    /// Make it a type: the id being typed.
    pub type_id: Option<String>,
    /// The type made is opened in the structure application.
    pub then_edit: bool,
    /// The version of the line it last looked at ([`PlacedEditor::follow`]).
    seen: Option<u64>,
}

/// The button making a structure without a type a structure file, opened
/// in the structure application.
pub const MAKE_FILE_AND_EDIT: &str = "Make it a structure file and edit it…";

/// What the editor asks of the application.
pub enum PlacedAction {
    /// Put the document on the structure.
    Apply,
    /// Save the document as structure type `id` and give the structure
    /// that type; `edit`: then open it in the structure application.
    MakeType {
        /// The new type's id.
        id: String,
        /// Opened in the structure application.
        edit: bool,
    },
}

/// A position as written in the document: to the millimetre where it is
/// on one, else exactly (2026-11-18: written to the millimetre, every
/// Apply moved the points and wire points off one by up to half a
/// millimetre, and a string turned by its angles did not read them back).
fn point(p: [f64; 3]) -> Item {
    crate::placed_strings::exact(p)
}

/// An id a structure type may have (letters, digits, - _ .).
pub fn type_id(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// A string's own shape as a `[[string.shape]]` table.
fn shape_table(shape: &StringShape) -> Table {
    // The sizes its kind does not take are 0, and are not written.
    let StringShape {
        name,
        kind,
        state,
        at,
        diameter,
        end_diameter,
        length,
        width,
        depth,
        tube,
        offset: [across, along],
        shared,
    } = shape.clone().sizes_of_its_kind();
    let mut t = Table::new();
    t.insert("name", toml_edit::value(name));
    t.insert("kind", toml_edit::value(kind.as_str()));
    t.insert("state", toml_edit::value(state.as_str()));
    match at {
        Along::Fraction(x) => t.insert("at_fraction", toml_edit::value(x)),
        Along::Metres(m) => t.insert("at", toml_edit::value(format!("{m} m"))),
    };
    for (key, v) in [
        ("diameter", diameter),
        ("end_diameter", end_diameter),
        ("length", length),
        ("width", width),
        ("depth", depth),
        ("tube", tube),
        ("offset_across", across),
        ("offset_along", along),
    ] {
        // A cone's point: a diameter of 0, written.
        if v != 0.0 || (key == "diameter" && kind == ShapeKind::Cone) {
            t.insert(key, toml_edit::value(format!("{v} m")));
        }
    }
    if shared {
        t.insert("shared", toml_edit::value(true));
    }
    t
}

/// The oldest file version that holds what `strings` give (an older program
/// reads the rest).
fn version(strings: &[InsulatorString]) -> u32 {
    let any = |f: fn(&InsulatorString) -> bool| strings.iter().any(f);
    [
        // A fixed post's deflection (2026-12-28).
        (
            any(|x| x.deflection.is_some()),
            structures::DEFLECTION_VERSION,
        ),
        // A fixed post's ice diameter (2026-12-26).
        (
            any(|x| x.ice_diameter.is_some()),
            structures::ICE_DIAMETER_VERSION,
        ),
        // What the ratings are (2026-12-08).
        (any(|x| x.ratings.is_some()), structures::RATINGS_VERSION),
        // A hinge friction (2026-11-15).
        (
            any(|x| x.hinge_friction_nm.is_some()),
            structures::HINGE_FRICTION_VERSION,
        ),
        (any(posted), structures::POST_VERSION),
        // Its own shapes (2026-10-25).
        (any(|x| !x.shapes.is_empty()), SHAPES_VERSION),
        (any(|x| !x.limits().is_empty()), 4),
    ]
    .into_iter()
    .find_map(|(given, v)| given.then_some(v))
    .unwrap_or(2)
}

/// The structure file version of a string's own shapes (`[[string.shape]]`,
/// 2026-10-25).
const SHAPES_VERSION: u32 = 7;

/// `v` in words, where there are any, as `key` of `t`.
fn text(t: &mut Table, key: &str, v: &str) {
    if !v.trim().is_empty() {
        t.insert(key, toml_edit::value(v.trim()));
    }
}

/// Whether the file must say that `x` is a post: it does itself, or it has a
/// field only a post has (one by its library entry).
fn posted(x: &InsulatorString) -> bool {
    x.post
        || x.hinged
        || x.hinge_friction_nm.is_some()
        || x.cantilever_load.is_some()
        || x.ice_diameter.is_some()
        || x.deflection.is_some()
        || x.exit_angle_deg.is_some()
        || x.exit_direction_deg.is_some()
}

/// A string as a `[[string]]` table.
fn string_table(x: &InsulatorString) -> Table {
    let InsulatorString {
        description,
        label,
        top,
        wire,
        insulator,
        weight,
        wind_area,
        compression,
        strain,
        max_load,
        max_swing_deg,
        max_swing_across_deg,
        max_swing_along_deg,
        shapes,
        // In `posted`.
        post: _,
        hinged,
        hinge_friction_nm,
        cantilever_load,
        ice_diameter,
        deflection,
        exit_angle_deg,
        exit_direction_deg,
        ratings,
        // From where its wire point is.
        length: _,
        angle_deg: _,
        direction_deg: _,
        // A type's string has none: kept beside the document.
        stiffness: _,
    } = x;
    let posted = posted(x);
    let mut t = Table::new();
    t.insert("label", toml_edit::value(label.clone()));
    t.insert("top", toml_edit::value(top.clone()));
    t.insert("wire", toml_edit::value(wire.clone()));
    if let Some(i) = insulator {
        t.insert("insulator", toml_edit::value(i.clone()));
    }
    // None of its own: its entry's.
    if *weight != 0.0 || insulator.is_none() {
        t.insert("weight", toml_edit::value(format!("{weight} N")));
    }
    if *wind_area > 0.0 {
        t.insert("wind_area", toml_edit::value(format!("{wind_area} m²")));
    }
    if let Some(c) = compression {
        t.insert("compression", toml_edit::value(format!("{c} N")));
    }
    if *strain && !posted {
        t.insert("strain", toml_edit::value(true));
    }
    if let Some(l) = max_load {
        t.insert("max_load", toml_edit::value(format!("{l} N")));
    }
    if let Some(k) = ratings {
        t.insert("ratings", toml_edit::value(k.as_str()));
    }
    let mut angle = |k: &str, a: &Option<f64>| {
        if let Some(a) = a {
            t.insert(k, toml_edit::value(format!("{a} deg")));
        }
    };
    angle("max_swing", max_swing_deg);
    angle("max_swing_across", max_swing_across_deg);
    angle("max_swing_along", max_swing_along_deg);
    // A post insulator (2026-11-15): its fields, as the line has them
    // (before, the editor dropped them: Apply made a post a string). One by
    // its library entry only has them too.
    if posted {
        angle("exit_angle", exit_angle_deg);
        angle("exit_direction", exit_direction_deg);
        t.insert("post", toml_edit::value(true));
        if *hinged {
            t.insert("hinged", toml_edit::value(true));
            if let Some(f) = hinge_friction_nm {
                t.insert("hinge_friction_nm", toml_edit::value(*f));
            }
        }
        if let Some(c) = cantilever_load {
            t.insert("cantilever_load", toml_edit::value(format!("{c} N")));
        }
        if let Some(d) = ice_diameter {
            t.insert("ice_diameter", toml_edit::value(format!("{d} m")));
        }
        if let Some(d) = deflection {
            let mut bent = toml_edit::InlineTable::new();
            bent.insert("by", format!("{} m", d.by).into());
            bent.insert("under", format!("{} N", d.under).into());
            t.insert("deflection", toml_edit::value(bent));
        }
    }
    text(&mut t, "description", description);
    if !shapes.is_empty() {
        let tables = shapes.iter().map(shape_table).collect();
        t.insert("shape", Item::ArrayOfTables(tables));
    }
    t
}

/// Structure `s` (its own items) as a structure type in its axes. As the
/// line stores it, not as resolved: what a library entry gives a string is
/// not its own ([`crate::app::Ready::placed_line`]).
///
/// Every field of a structure, a point, a wire point and a string is named,
/// without `..`: a new one does not build before somebody says how the window
/// keeps it. The way back is [`PlacedEditor::structure`].
pub fn as_type(s: &Structure) -> DocumentMut {
    let Structure {
        id,
        position,
        orientation_deg,
        // In the document.
        points: own_points,
        strings: own_strings,
        wires: own_wires,
        members,
        // A type's (this one has none), or not of the window: kept as
        // stored.
        structure_type: _,
        extension: _,
        legs: _,
        description: _,
        height_adjust: _,
        omit: _,
        omit_sets: _,
        routes: _,
        weather_groups: _,
        soil_resistivity_ohm_m: _,
        earthing_resistance_ohm: _,
        local: _,
        load_cases: _,
        no_load_cases: _,
        foot_movements: _,
        foundation: _,
        fields: _,
    } = s;
    let local = |p: [f64; 3]| to_local(*position, *orientation_deg, p);
    let mut doc = DocumentMut::new();
    doc.insert("format", toml_edit::value("ohl-structure"));
    let version = i64::from(version(own_strings));
    doc.insert("version", toml_edit::value(version));
    doc.insert("id", toml_edit::value(type_id(id)));
    doc.insert("name", toml_edit::value(format!("structure {id}")));
    doc.insert("kind", toml_edit::value("other"));
    let mut points = ArrayOfTables::new();
    for p in own_points {
        let StructurePoint {
            description,
            label,
            position,
            // Of a typed structure only.
            joint: _,
            offset: _,
            unlinked: _,
        } = p;
        let mut t = Table::new();
        t.insert("label", toml_edit::value(label.clone()));
        t.insert("point", point(local(*position)));
        text(&mut t, "description", description);
        points.push(t);
    }
    let mut wires = ArrayOfTables::new();
    for w in own_wires {
        let WirePoint {
            description,
            label,
            position,
            set,
            weight,
        } = w;
        let mut t = Table::new();
        t.insert("label", toml_edit::value(label.clone()));
        if let Some(set) = set {
            t.insert("set", toml_edit::value(i64::from(*set)));
        }
        t.insert("point", point(local(*position)));
        if *weight > 0.0 {
            t.insert("weight", toml_edit::value(format!("{weight} N")));
        }
        text(&mut t, "description", description);
        wires.push(t);
    }
    let mut strings = ArrayOfTables::new();
    for x in own_strings {
        strings.push(string_table(x));
    }
    let mut body = ArrayOfTables::new();
    for m in members {
        // Exactly, as the points (to the millimetre before: every Apply
        // moved the lines drawn by up to half a millimetre).
        let a: Array = m
            .iter()
            .filter_map(|p| point(local(*p)).into_value().ok())
            .collect();
        let mut t = Table::new();
        t.insert("points", Item::Value(Value::Array(a)));
        body.push(t);
    }
    for (k, a) in [
        ("point", points),
        ("wire", wires),
        ("string", strings),
        ("body", body),
    ] {
        if !a.is_empty() {
            doc.insert(k, Item::ArrayOfTables(a));
        }
    }
    doc
}

/// The strings' own axial stiffness: which entry they had, N.
fn own_stiffness(s: &Structure) -> BTreeMap<String, (Option<String>, f64)> {
    (s.strings.iter())
        .filter_map(|x| Some((x.label.clone(), (x.insulator.clone(), x.stiffness?))))
        .collect()
}

impl PlacedEditor {
    /// Structure `id` of `line`, the line as stored (one without a type).
    pub fn open(line: &Line, id: &str) -> Result<Self, String> {
        let s = line
            .structure(id)
            .ok_or_else(|| format!("no structure {id}"))?;
        if s.structure_type.is_some() {
            return Err(format!(
                "{id} has a type: edit the type (Strings and points…)"
            ));
        }
        let (doc, stiffness) = (as_type(s), own_stiffness(s));
        let mut workspace = crate::type_workspace::Workspace::default();
        workspace.on = true;
        // Its own button: a file first (Make it a structure file and edit it).
        workspace.app_button = false;
        workspace.ahead = line.display.ahead_deg;
        // Its strings from their library entries, set by their angles
        // (decided 2026-11-18).
        workspace.library_strings = Some(s.orientation_deg);
        Ok(Self {
            id: id.to_owned(),
            saved: doc.to_string(),
            doc,
            workspace,
            stiffness,
            message: None,
            type_id: None,
            then_edit: false,
            seen: None,
        })
    }

    /// Structure `s` as the line has it.
    pub fn show(&mut self, s: &Structure) {
        (self.doc, self.stiffness) = (as_type(s), own_stiffness(s));
        self.workspace.redraw();
    }

    /// Changes not applied.
    pub fn dirty(&self) -> bool {
        self.doc.to_string() != self.saved
    }

    /// The type the document reads as (or why not).
    fn read(&self) -> Result<StructureType, String> {
        StructureType::parse(Path::new("structure.ohls"), &self.doc.to_string())
            .map_err(|e| e.to_string())
    }

    /// The structure as stored, with the document's points, wire points,
    /// strings and sticks. What the document leaves as it was stays as
    /// stored, to the last digit; a value a string takes from its library
    /// entry is not written into it.
    pub fn structure(
        &self,
        stored: &Line,
        insulators: &InsulatorLibrary,
    ) -> Result<Structure, String> {
        let t = self.read()?;
        let mut s = stored
            .structure(&self.id)
            .ok_or_else(|| format!("no structure {}", self.id))?
            .clone();
        let placed = t.place_strings(s.position, s.orientation_deg, None, insulators)?;
        // As stored, read the same way (one that cannot be read, mended in
        // the document: everything is taken from there).
        let was = StructureType::parse(Path::new("structure.ohls"), &as_type(&s).to_string()).ok();
        let (was_points, was_wires, was_strings) = was.as_ref().map_or_else(
            || (&[][..], &[][..], &[][..]),
            |w| (&w.points[..], &w.wires[..], &w.strings[..]),
        );
        // Where the points and wire points stand that did not move.
        let still: std::collections::HashSet<&str> = (t.points.iter())
            .filter(|p| {
                was_points
                    .iter()
                    .any(|q| q.label == p.label && q.point == p.point)
            })
            .map(|p| p.label.as_str())
            .chain(
                (t.wires.iter())
                    .filter(|w| {
                        was_wires
                            .iter()
                            .any(|v| v.label == w.label && v.point == w.point)
                    })
                    .map(|w| w.label.as_str()),
            )
            .collect();
        let points = std::mem::take(&mut s.points);
        let wires = std::mem::take(&mut s.wires);
        let strings = std::mem::take(&mut s.strings);
        // Every field named here too, both ways ([`as_type`]).
        s.points = placed
            .points
            .into_iter()
            .zip(&t.points)
            .map(|(p, now)| {
                if was_points.contains(now)
                    && let Some(p) = points.iter().find(|q| q.label == p.label)
                {
                    return p.clone();
                }
                let PlacedPoint {
                    label,
                    description,
                    position,
                } = p;
                StructurePoint {
                    description,
                    label,
                    position,
                    joint: None,
                    offset: [0.0; 3],
                    unlinked: false,
                }
            })
            .collect();
        s.wires = placed
            .wires
            .into_iter()
            .zip(&t.wires)
            .map(|(w, now)| {
                if was_wires.contains(now)
                    && let Some(w) = wires.iter().find(|v| v.label == w.label)
                {
                    return w.clone();
                }
                let PlacedWire {
                    label,
                    description,
                    position,
                    set,
                    weight,
                } = w;
                WirePoint {
                    description,
                    label,
                    position,
                    set,
                    weight,
                }
            })
            .collect();
        s.strings = placed
            .strings
            .into_iter()
            .zip(&t.strings)
            .map(|(x, now)| {
                let before = strings.iter().find(|y| y.label == x.label);
                let placed = still.contains(x.top.as_str()) && still.contains(x.wire.as_str());
                if let Some(y) = before
                    && placed
                    && was_strings.contains(now)
                {
                    return y.clone();
                }
                let mut x = self.string(x);
                // Its entry gives the weight.
                if now.weight.is_none() {
                    x.weight = 0.0;
                }
                x.strain = now.strain;
                // Its length to the last digit where it hangs as it did.
                if let Some(y) = before
                    && placed
                    && (&y.top, &y.wire) == (&x.top, &x.wire)
                {
                    (x.length, x.angle_deg, x.direction_deg) =
                        (y.length, y.angle_deg, y.direction_deg);
                }
                x
            })
            .collect();
        s.members = if t.members.is_empty() && was.as_ref().is_some_and(|w| w.body == t.body) {
            s.members
        } else if t.members.is_empty() && t.body.is_empty() {
            Default::default()
        } else {
            t.place_stick(s.position, s.orientation_deg, None)?
        };
        Ok(s)
    }

    /// A string of the document as the structure's own.
    fn string(&self, x: PlacedString) -> InsulatorString {
        let PlacedString {
            label,
            description,
            top,
            wire,
            insulator,
            weight,
            compression,
            wind_area,
            // Its library entry's: taken from there when the line is
            // resolved.
            stiffness: _,
            strain,
            limits:
                InsulatorLimits {
                    max_load,
                    max_swing_deg,
                    max_swing_across_deg,
                    max_swing_along_deg,
                },
            shapes,
            post,
            hinged,
            cantilever_load,
            exit_angle_deg,
            exit_direction_deg,
            hinge_friction_nm,
            ratings,
            ice_diameter,
            deflection,
        } = x;
        let stiffness = self
            .stiffness
            .get(&label)
            .filter(|(entry, _)| *entry == insulator)
            .map(|(_, ea)| *ea);
        InsulatorString {
            description,
            label,
            top,
            wire,
            // From its wire point as placed here.
            length: 0.0,
            angle_deg: 0.0,
            direction_deg: 0.0,
            weight,
            insulator,
            wind_area,
            stiffness,
            compression,
            strain,
            max_load,
            max_swing_deg,
            max_swing_across_deg,
            max_swing_along_deg,
            shapes,
            post,
            hinged,
            hinge_friction_nm,
            cantilever_load,
            exit_angle_deg,
            exit_direction_deg,
            ratings,
            ice_diameter,
            deflection,
        }
    }

    /// The command putting the document on the structure.
    pub fn command(
        &self,
        stored: &Line,
        insulators: &InsulatorLibrary,
    ) -> Result<(String, Command), String> {
        let s = self.structure(stored, insulators)?;
        let put = Command::Put {
            kind: Kind::Structure,
            id: self.id.clone(),
            value: serde_json::to_value(&s).map_err(|e| e.to_string())?,
            ord: None,
        };
        // Sets renumbered (on the same wire point): the sections and jumpers
        // strung there follow, in the same command (swaps too).
        let before = stored.structure(&self.id);
        let renumbered: std::collections::BTreeMap<u32, u32> = before
            .map(|b| {
                b.wires
                    .iter()
                    .filter_map(|w| {
                        let old = w.set?;
                        let new = s.wire(&w.label)?.set?;
                        (old != new).then_some((old, new))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if renumbered.is_empty() {
            return Ok((
                format!("changed the strings and points of {}", self.id),
                put,
            ));
        }
        let remap = |p: &mut ohl_line::SectionPoint| -> bool {
            match renumbered.get(&p.set) {
                Some(&new) if p.structure == self.id => {
                    p.set = new;
                    true
                }
                _ => false,
            }
        };
        let mut commands = vec![put];
        for sec in &stored.sections {
            let mut sec = sec.clone();
            let mut moved = false;
            for p in &mut sec.points {
                moved |= remap(p);
            }
            if moved {
                commands.push(Command::Put {
                    kind: Kind::Section,
                    id: sec.id.clone(),
                    value: serde_json::to_value(&sec).map_err(|e| e.to_string())?,
                    ord: None,
                });
            }
        }
        for j in &stored.jumpers {
            let mut j = j.clone();
            let a = j.from.point_mut().is_some_and(remap);
            let b = j.to.point_mut().is_some_and(remap);
            if a || b {
                commands.push(Command::Put {
                    kind: Kind::Jumper,
                    id: j.id.clone(),
                    value: serde_json::to_value(&j).map_err(|e| e.to_string())?,
                    ord: None,
                });
            }
        }
        let list: Vec<String> = renumbered.iter().map(|(a, b)| format!("{a}➡{b}")).collect();
        Ok((
            format!(
                "changed the strings and points of {}; sets {} (their wires follow)",
                self.id,
                list.join(", ")
            ),
            Command::Batch { commands },
        ))
    }

    /// The document as structure type `id` (its text).
    pub fn type_text(&self, id: &str) -> String {
        let mut doc = self.doc.clone();
        doc.insert("id", toml_edit::value(id));
        doc.insert("name", toml_edit::value(id));
        doc.insert(
            "source",
            toml_edit::value(format!("made from structure {}", self.id)),
        );
        doc.to_string()
    }

    /// What **Make it a type** cannot take along: a string's own axial
    /// stiffness, which a structure type has no place for; per string what it
    /// is and what the line is calculated with instead. None: nothing is
    /// lost.
    pub fn stiffness_lost(&self, insulators: &InsulatorLibrary) -> Option<String> {
        let t = self.read().ok()?;
        let lost: Vec<String> = t
            .strings
            .iter()
            .filter_map(|x| {
                let (entry, own) = self.stiffness.get(&x.label)?;
                if *entry != x.insulator {
                    return None;
                }
                let of = x.insulator.as_deref().and_then(|i| insulators.get(i));
                let (then, whose) = match of {
                    Some(a) => (a.axial_stiffness.si(), format!("library entry {}'s", a.id)),
                    None => (
                        ohl_line::solve::DEFAULT_INSULATOR_STIFFNESS,
                        "the default".to_owned(),
                    ),
                };
                ((own - then).abs() >= 1.0)
                    .then(|| format!("{}: {own:.3e} N, then {then:.3e} N ({whose})", x.label))
            })
            .collect();
        (!lost.is_empty()).then(|| {
            format!(
                "A structure type does not hold a string's own axial stiffness (EA). Lost with the \
                 type: {}. The line is then calculated with the other value. To keep it: an \
                 insulator assembly of the library with this stiffness, chosen for the string \
                 first",
                lost.join("; ")
            )
        })
    }

    /// **Make it a structure file and edit it**: the type id asked for
    /// (the structure's own, made fit), then the type saved, used and
    /// opened in the structure application.
    pub fn ask_file_and_edit(&mut self) {
        self.type_id = Some(type_id(&self.id));
        self.then_edit = true;
        self.message = Some((
            format!(
                "structure {} has no structure file: give the new structure type an id, then Save, \
                 use and edit",
                self.id
            ),
            false,
        ));
    }

    /// Applied: the text kept as the one to compare with.
    pub fn applied(&mut self) {
        self.saved = self.doc.to_string();
    }

    /// The line at `version` (it changed: an Apply, an undo or redo,
    /// another edit of the structure): without changes of its own the
    /// editor shows the structure as it is in the line now (2026-11-18:
    /// after an undo it kept showing the change undone, so a later Apply
    /// put it back); with changes not applied, it keeps them and says the
    /// structure changed under them (Apply puts its version, Revert takes
    /// the line's).
    pub fn follow(&mut self, line: &Line, version: u64) {
        if self.seen == Some(version) {
            return;
        }
        self.seen = Some(version);
        let Some(s) = line.structure(&self.id) else {
            return;
        };
        let now = as_type(s);
        let text = now.to_string();
        if text == self.saved {
            return;
        }
        if self.dirty() {
            self.saved = text;
            self.message = Some((
                format!(
                    "structure {} changed in the line since this window's changes began (an \
                     undo, a redo or another edit): Apply puts this window's version over it, \
                     Revert takes the line's",
                    self.id
                ),
                true,
            ));
        } else {
            self.show(s);
            self.saved = text;
        }
    }

    /// The editor: Apply, Revert, Make it a type…; then the pylon
    /// workspace on the document.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        rs: Option<&egui_wgpu::RenderState>,
        insulators: &InsulatorLibrary,
        line: &Line,
    ) -> Option<PlacedAction> {
        let mut out = None;
        let readable = self.read();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Structure {}", self.id));
            ui.label(
                egui::RichText::new("its own points, wire points and strings, in its axes").weak(),
            );
            ui.separator();
            let dirty = self.dirty();
            if ui
                .add_enabled(dirty && readable.is_ok(), egui::Button::new("Apply"))
                .on_hover_text("Put them on the structure (one command, one undo)")
                .clicked()
            {
                out = Some(PlacedAction::Apply);
            }
            if ui
                .add_enabled(dirty, egui::Button::new("Revert"))
                .on_hover_text("Back to the structure as it is")
                .clicked()
                && let Some(s) = line.structure(&self.id)
            {
                self.show(s);
            }
            if dirty {
                ui.colored_label(ui.visuals().warn_fg_color, "* not applied");
            }
            ui.separator();
            if ui
                .button("Make it a type…")
                .on_hover_text(
                    "Save it as a structure type of the project, and give the structure that \
                     type (its points and strings then come from the type)",
                )
                .clicked()
            {
                self.type_id = Some(type_id(&self.id));
                self.then_edit = false;
            }
            if ui
                .button(MAKE_FILE_AND_EDIT)
                .on_hover_text(
                    "It has no structure file, so OHL-Structure has nothing to open: save \
                     it as a structure type of the project (the structure takes that type) \
                     and open that file in OHL-Structure",
                )
                .clicked()
            {
                self.ask_file_and_edit();
            }
        });
        if let Some(id) = &mut self.type_id {
            let mut cancel = false;
            ui.horizontal(|ui| {
                ui.label("type id");
                ui.add(egui::TextEdit::singleline(id).desired_width(160.0));
                let label = if self.then_edit {
                    "Save, use and edit"
                } else {
                    "Save and use"
                };
                if ui
                    .add_enabled(
                        readable.is_ok() && !id.trim().is_empty(),
                        egui::Button::new(label),
                    )
                    .clicked()
                {
                    out = Some(PlacedAction::MakeType {
                        id: type_id(id),
                        edit: self.then_edit,
                    });
                }
                cancel = ui.button("Cancel").clicked();
            });
            if cancel {
                self.type_id = None;
            } else if let Some(lost) = self.stiffness_lost(insulators) {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    egui::RichText::new(lost).small(),
                );
            }
        }
        if let Err(e) = &readable {
            crate::menu::error_label(ui, egui::RichText::new(e).small());
        }
        if let Some((m, error)) = &self.message {
            let t = egui::RichText::new(m).small();
            if *error {
                crate::menu::error_label(ui, t);
            } else {
                ui.colored_label(crate::menu::ok_color(ui), t);
            }
        }
        ui.separator();
        self.workspace.ahead = line.display.ahead_deg;
        let note = format!(
            "structure {} of the line (Apply puts the changes on it)",
            self.id
        );
        self.workspace.ui(ui, &mut self.doc, rs, insulators, &note);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A structure without a type holding an upright fixed post (rated,
    /// its clamp's exit angles given) and a hinged post with its brace:
    /// its editor's document is a structure type of version 13 with every
    /// post field, and put back on the structure the posts are as they
    /// were (2026-11-15; before, the editor dropped the post fields).
    #[test]
    fn the_structure_editor_keeps_posts() {
        let line = Line::from_json(
            r#"{
  "format": "ohl-line", "version": 17, "name": "posts", "crs": "local",
  "structures": [
    {"id": "T1", "position": [100, 50, 0], "orientation_deg": 30,
     "points": [{"label": "A1", "position": [100, 50, 28.4]},
                {"label": "A2", "position": [100, 50, 26]},
                {"label": "A3", "position": [100, 50, 27.5]}],
     "strings": [{"label": "P1", "top": "A1", "wire": "W1", "length": 1.6,
                  "angle_deg": 180.0, "weight": 450.0, "post": true,
                  "cantilever_load": 8000.0, "exit_angle_deg": -15.0,
                  "exit_direction_deg": 90.0},
                 {"label": "P2", "top": "A2", "wire": "W2", "length": 1.5,
                  "angle_deg": 90.0, "post": true, "hinged": true, "compression": 20000.0},
                 {"label": "B2", "top": "A3", "wire": "W2", "length": 2.1213}],
     "wires": [{"label": "W1", "position": [100, 50, 30], "set": 1},
               {"label": "W2", "position": [100, 51.5, 26], "set": 2}]}
  ],
  "sections": []
}"#,
        )
        .unwrap();
        line.validate().unwrap();
        let p = PlacedEditor::open(&line, "T1").unwrap();
        let text = p.doc.to_string();
        assert!(text.contains("version = 13"), "{text}");
        let t = p.read().unwrap();
        assert!(t.strings[0].post && !t.strings[0].hinged);
        assert!(t.strings[1].post && t.strings[1].hinged && !t.strings[2].post);
        let s = p.structure(&line, &InsulatorLibrary::default()).unwrap();
        let before = &line.structure("T1").unwrap().strings;
        for (a, b) in before.iter().zip(&s.strings) {
            assert_eq!(
                (a.post, a.hinged, a.cantilever_load, a.compression),
                (b.post, b.hinged, b.cantilever_load, b.compression),
                "{}",
                a.label
            );
            for (x, y) in [
                (a.exit_angle_deg, b.exit_angle_deg),
                (a.exit_direction_deg, b.exit_direction_deg),
            ] {
                assert_eq!(x.is_some(), y.is_some(), "{}", a.label);
                assert!((x.unwrap_or(0.0) - y.unwrap_or(0.0)).abs() < 1e-9);
            }
        }
        let mut back = line.clone();
        back.structures[0] = s;
        back.place_strings().unwrap();
        back.validate().unwrap();

        // The fixed post's ice diameter (2026-12-26): kept, in a document of
        // version 43; without it the document stays version 13 (above).
        let mut iced = line.clone();
        iced.structures[0].strings[0].ice_diameter = Some(0.22);
        // Its deflection (2026-12-28), to the bit, in one of version 45.
        let mut bent = iced.clone();
        let given = Some(ohl_structures::insulators::PostDeflection {
            by: 0.1 * 0.3,
            under: 5000.1,
        });
        bent.structures[0].strings[0].deflection = given;
        let p = PlacedEditor::open(&bent, "T1").unwrap();
        assert!(p.doc.to_string().contains("version = 45"), "{}", p.doc);
        let s = p.structure(&bent, &InsulatorLibrary::default()).unwrap();
        assert_eq!(s.strings[0].deflection, given);
        let p = PlacedEditor::open(&iced, "T1").unwrap();
        let text = p.doc.to_string();
        assert!(text.contains("version = 43"), "{text}");
        let s = p.structure(&iced, &InsulatorLibrary::default()).unwrap();
        assert_eq!(s.strings[0].ice_diameter, Some(0.22));
        assert_eq!(s.strings[1].ice_diameter, None);
    }

    /// A structure without a type whose every field is given, written out as
    /// a type and read back: nothing of it lost. Its strings' shapes were
    /// until 2026-12-27, one of each kind here. Every value INVENTED.
    #[test]
    fn the_structure_editor_loses_no_field() {
        use ohl_structures::{ElectricalState, RatingKind};
        let shape = |name: &str, kind, state| StringShape::new(name, kind, state);
        let shapes = vec![
            StringShape {
                at: Along::Metres(0.35),
                offset: [0.125, -0.2],
                shared: true,
                ..shape("horn \"A\"", ShapeKind::Sphere, ElectricalState::Grounded)
            },
            shape("rod", ShapeKind::Cylinder, ElectricalState::Insulated),
            StringShape {
                at: Along::Fraction(1.0),
                width: 0.61,
                ..shape("yoke", ShapeKind::Box, ElectricalState::Electrified)
            },
            StringShape {
                diameter: 0.0,
                end_diameter: 0.17,
                ..shape("cone", ShapeKind::Cone, ElectricalState::Grounded)
            },
            shape("ring", ShapeKind::Torus, ElectricalState::Electrified),
        ];
        let position = [100.0, 50.0, 7.0];
        let at = |p| structures::to_global(position, 33.3, p);
        let point = |label: &str, p| StructurePoint {
            description: format!("point {label}"),
            ..StructurePoint::at(label, at(p))
        };
        let wire = |label: &str, p, set| WirePoint {
            description: format!("wire point {label}"),
            label: label.into(),
            position: at(p),
            set,
            weight: 120.5,
        };
        let string = |label: &str, top: &str, wire: &str| InsulatorString {
            description: format!("string {label}"),
            label: label.into(),
            top: top.into(),
            wire: wire.into(),
            weight: 450.25,
            wind_area: 0.31,
            stiffness: Some(2.5e7),
            max_load: Some(120_000.0),
            max_swing_deg: Some(61.0),
            max_swing_across_deg: Some(52.0),
            max_swing_along_deg: Some(43.0),
            ratings: Some(RatingKind::DesignValue),
            ..Default::default()
        };
        let mut line = Line::from_json(
            r#"{"format": "ohl-line", "version": 17, "name": "x", "crs": "local",
                "structures": [{"id": "T1", "position": [0, 0, 0]}], "sections": []}"#,
        )
        .unwrap();
        let mut s = Structure {
            position,
            orientation_deg: 33.3,
            description: "a structure".into(),
            points: vec![
                point("A1", [0.1234567, 0.0, 28.4]),
                point("A2", [0.0, 0.0, 26.0]),
                point("A3", [0.0, 0.0, 27.5]),
            ],
            wires: vec![
                wire("W1", [0.1234567, 0.0, 24.9], Some(1)),
                wire("W2", [1.5, 0.0, 26.0], Some(2)),
                wire("W3", [0.0, 3.1, 27.4], None),
                wire("W4", [0.0, 0.0, 30.0], Some(4)),
            ],
            strings: vec![
                InsulatorString {
                    insulator: Some("a-string".into()),
                    shapes,
                    ..string("S1", "A1", "W1")
                },
                InsulatorString {
                    post: true,
                    hinged: true,
                    hinge_friction_nm: Some(85.0),
                    compression: Some(20_000.0),
                    ..string("P2", "A2", "W2")
                },
                string("B2", "A3", "W2"),
                InsulatorString {
                    strain: true,
                    ..string("D3", "A3", "W3")
                },
                InsulatorString {
                    post: true,
                    cantilever_load: Some(8_000.0),
                    ice_diameter: Some(0.22),
                    deflection: Some(ohl_structures::insulators::PostDeflection {
                        by: 0.025,
                        under: 5000.0,
                    }),
                    exit_angle_deg: Some(-15.0),
                    exit_direction_deg: Some(90.0),
                    ..string("P4", "A3", "W4")
                },
            ],
            routes: vec!["R1".into()],
            soil_resistivity_ohm_m: Some(150.0),
            earthing_resistance_ohm: Some(9.0),
            ..line.structures[0].clone()
        };
        s.members = [vec![[0.0; 3], [0.0, 0.0, 29.87654321]]]
            .iter()
            .map(|m| m.iter().map(|p| at(*p)).collect::<Vec<_>>())
            .collect();
        s.take_string_geometry();
        line.structures[0] = s.clone();
        let mut library = InsulatorLibrary::default();
        let file = Path::new("a-string.ohli");
        let entry = "format = \"ohl-insulator\"\nversion = 1\nid = \"a-string\"\n\
                     name = \"INVENTED\"\nkind = \"suspension\"\nlength = \"3.5 m\"\n\
                     weight = \"777 N\"\naxial_stiffness = \"3e7 N\"\nwind_area = \"0.5 m²\"\n";
        let entry = ohl_structures::InsulatorAssembly::parse(file, entry).unwrap();
        library.insert(file, entry).unwrap();

        let p = PlacedEditor::open(&line, "T1").unwrap();
        // Put on a structure that has nothing yet: all of it from the
        // document (what is unchanged stays as stored).
        let mut bare = line.clone();
        let b = &mut bare.structures[0];
        (b.points, b.wires, b.strings) = Default::default();
        b.members = Default::default();
        let mut back = p.structure(&bare, &library).unwrap();
        back.take_string_geometry();
        assert_eq!(back.strings[0].shapes, s.strings[0].shapes);
        let (a, b) = (
            serde_json::to_value(&s).unwrap(),
            serde_json::to_value(&back).unwrap(),
        );
        same("", &a, &b);

        // Shapes alone: a document of version 7; on Make it a type they are
        // the type's strings'.
        let mut plain = line.clone();
        for x in &mut plain.structures[0].strings {
            *x = InsulatorString {
                shapes: x.shapes.clone(),
                ..InsulatorString {
                    label: x.label.clone(),
                    top: x.top.clone(),
                    wire: x.wire.clone(),
                    ..Default::default()
                }
            };
        }
        let p = PlacedEditor::open(&plain, "T1").unwrap();
        assert!(p.doc.to_string().contains("version = 7"), "{}", p.doc);
        let t = StructureType::parse(Path::new("new.ohls"), &p.type_text("new")).unwrap();
        assert_eq!(t.strings[0].shapes, s.strings[0].shapes);
    }

    /// The library of two invented entries: `a-string` and `a-post`.
    fn two_entries() -> InsulatorLibrary {
        let mut library = InsulatorLibrary::default();
        for (id, kind, more) in [
            ("a-string", "suspension", ""),
            ("a-post", "post", "cantilever_load = \"9 kN\"\n"),
        ] {
            let version = if kind == "post" { 6 } else { 1 };
            let file = format!("{id}.ohli");
            let text = format!(
                "format = \"ohl-insulator\"\nversion = {version}\nid = \"{id}\"\n\
                 name = \"INVENTED\"\nkind = \"{kind}\"\nlength = \"3.5 m\"\n\
                 weight = \"777 N\"\naxial_stiffness = \"3e7 N\"\nwind_area = \"0.5 m²\"\n{more}"
            );
            let entry = ohl_structures::InsulatorAssembly::parse(Path::new(&file), &text).unwrap();
            library.insert(Path::new(&file), entry).unwrap();
        }
        library
    }

    /// A structure without a type: S1 on `a-string`, P2 a post by its entry
    /// `a-post` with an exit angle of its own, S3 without an entry. S1 and
    /// S3 with a stiffness of their own.
    fn on_entries() -> Line {
        let mut line = Line::from_json(
            r#"{"format": "ohl-line", "version": 17, "name": "x", "crs": "local",
                "structures": [{"id": "T1", "position": [100.1, 50.2, 7.3],
                    "orientation_deg": 33.3}], "sections": []}"#,
        )
        .unwrap();
        let s = &mut line.structures[0];
        for (k, (label, up)) in [("S1", -3.5), ("P2", 3.5), ("S3", -2.0)].iter().enumerate() {
            let y = 50.2 + 1.7 * k as f64;
            let (top, wire) = (format!("A{k}"), format!("W{k}"));
            s.points.push(StructurePoint::at(&top, [100.1, y, 30.3]));
            s.wires.push(WirePoint {
                description: String::new(),
                label: wire.clone(),
                position: [100.1, y, 30.3 + up],
                set: Some(k as u32 + 1),
                weight: 0.0,
            });
            s.strings.push(InsulatorString {
                label: (*label).into(),
                top,
                wire,
                ..Default::default()
            });
        }
        s.strings[0].insulator = Some("a-string".into());
        s.strings[0].stiffness = Some(2.0e7);
        s.strings[1].insulator = Some("a-post".into());
        s.strings[1].exit_angle_deg = Some(-12.0);
        s.strings[2].weight = 450.0;
        s.strings[2].stiffness = Some(4.0e7);
        s.take_string_geometry();
        line
    }

    /// Opened and applied without a change, the structure is the one stored,
    /// to the last digit; what its strings take from the library is not in
    /// the document. A string changed: that alone, still without the
    /// entry's values.
    #[test]
    fn nothing_of_a_library_entry_is_written_into_a_string() {
        let (line, library) = (on_entries(), two_entries());
        let mut p = PlacedEditor::open(&line, "T1").unwrap();
        let text = p.doc.to_string();
        assert!(!text.contains("777") && !text.contains("9000"), "{text}");
        let stored = &line.structures[0];
        assert_eq!(&p.structure(&line, &library).unwrap(), stored);

        // A description each: the string's own fields and that.
        let mut wanted = stored.clone();
        for (k, t) in (p.doc["string"].as_array_of_tables_mut().unwrap())
            .iter_mut()
            .enumerate()
        {
            t.insert("description", toml_edit::value("changed"));
            wanted.strings[k].description = "changed".into();
        }
        // The file must say that P2 is a post, for its exit angle.
        wanted.strings[1].post = true;
        let (a, b) = (
            serde_json::to_value(&wanted).unwrap(),
            serde_json::to_value(p.structure(&line, &library).unwrap()).unwrap(),
        );
        same("", &a, &b);
    }

    /// Make it a type says which strings' own stiffness is lost, what is
    /// taken instead and what keeps it; nothing where the entry gives the
    /// same.
    #[test]
    fn make_it_a_type_says_the_stiffness_it_loses() {
        let (mut line, library) = (on_entries(), two_entries());
        let p = PlacedEditor::open(&line, "T1").unwrap();
        let said = p.stiffness_lost(&library).unwrap();
        for part in [
            "S1: 2.000e7 N, then 3.000e7 N (library entry a-string's)",
            "S3: 4.000e7 N, then 5.000e7 N (the default)",
            "To keep it: an insulator assembly of the library with this stiffness",
        ] {
            assert!(said.contains(part), "{said}");
        }
        assert!(!said.contains("P2"), "{said}");
        // Its type has no stiffness: what the text says is so.
        assert!(!p.type_text("new").contains("e7"), "{}", p.type_text("new"));
        line.structures[0].strings[0].stiffness = Some(3.0e7);
        line.structures[0].strings[2].stiffness = None;
        let p = PlacedEditor::open(&line, "T1").unwrap();
        assert_eq!(p.stiffness_lost(&library), None);
    }

    /// The same JSON at `path`, its numbers to 1e-9.
    fn same(path: &str, a: &serde_json::Value, b: &serde_json::Value) {
        use serde_json::Value as V;
        match (a, b) {
            (V::Object(x), V::Object(y)) => {
                let keys = |m: &serde_json::Map<String, V>| m.keys().cloned().collect::<Vec<_>>();
                assert_eq!(keys(x), keys(y), "{path}");
                for (k, v) in x {
                    same(&format!("{path}.{k}"), v, &y[k]);
                }
            }
            (V::Array(x), V::Array(y)) => {
                assert_eq!(x.len(), y.len(), "{path}");
                for (k, (v, w)) in x.iter().zip(y).enumerate() {
                    same(&format!("{path}[{k}]"), v, w);
                }
            }
            (V::Number(x), V::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                assert!((x - y).abs() < 1e-9 * x.abs().max(1.0), "{path}: {x} {y}");
            }
            _ => assert_eq!(a, b, "{path}"),
        }
    }
}
