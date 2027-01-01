// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Replace structure (structure building decision 8, §1.6): a placed
//! structure is replaced by another structure type of the library, at the
//! same place and orientation, keeping its id
//! ([`ohl_session::Command::ReplaceStructure`]).
//!
//! The Replace structure tool (click a structure), the structure's
//! Properties (Replace…) and the Structures table (right-click a row's ⤴)
//! open the structure picker ([`crate::structure_picker::Picker`]). Once
//! a type is chosen:
//!
//! - every old set something ends at is on the new type, and nothing else
//!   is dropped: the structure is replaced at once and the status line
//!   says how many wires were rewired;
//! - else the mapping window: the old wire points (set, label, side,
//!   height, what ends there) on the left, a choice of the new type's
//!   sets on the right (proposed: the same set, else the same side in the
//!   same height order; "none": removed), and under them everything that
//!   would be removed, in a scroll box, drawn red in the 3D view while the
//!   window is open. Replace applies it as one undoable change; Cancel,
//!   Escape or closing the window leave things as they were.
//!
//! The extension is kept when the new type has one of the same name, else
//! the structure is placed without one (and the window or the status line
//! says so).
//!
//! **Attachment points** (2026-10-21): the old structure's attachment
//! points are matched to the new type's joints
//! ([`ohl_line::links::match_points`]): a joint at a point's very position
//! is taken at once (exact); otherwise the nearest attach joint is offered,
//! the remaining distance kept as the point's offset (its moment arm
//! shown), and the user chooses per point in the window's **Attachment
//! points** list — that offer, another attach joint (the offset kept), the
//! new type's own point of the same label, or removal with what hangs from
//! it. Nothing is dropped silently: Replace waits until every point has a
//! choice, and the removals are listed.

use std::collections::BTreeMap;

use eframe::egui;
use ohl_line::links::{PointChoice, PointMatch, match_points, with_points};
use ohl_line::{Line, Structure};
use ohl_session::replace::{NewWire, PointMove, SetMove};
use ohl_session::{Command, Impact};

use crate::model::Model;
use crate::structure_picker::{Outcome, Picker};

/// A wire point with a set, as the window shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct WireRow {
    /// Set.
    pub set: u32,
    /// Label.
    pub label: String,
    /// Left, right or middle, looking ahead along the line.
    pub side: Side,
    /// Height above the structure's position, m.
    pub height: f64,
    /// What ends there (sections, jumpers), in words.
    pub ends: String,
}

/// Which side of the structure a wire point is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    /// Left of the line, looking ahead.
    Left,
    /// On the axis (within 5 cm).
    Middle,
    /// Right of the line.
    Right,
}

impl Side {
    /// In words: left, middle or right.
    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Middle => "middle",
            Side::Right => "right",
        }
    }
}

/// The wire points with a set of `s` (resolved), with their sides and
/// heights; `ends`: what ends at each set.
fn wire_rows(s: &Structure, ends: &dyn Fn(u32) -> String) -> Vec<WireRow> {
    let ([c, n], _) = ohl_line::links::axes(s.orientation_deg);
    let mut rows: Vec<WireRow> = s
        .wires
        .iter()
        .filter_map(|w| {
            let set = w.set?;
            let x = (w.position[0] - s.position[0]) * c + (w.position[1] - s.position[1]) * n;
            let side = if x > 0.05 {
                Side::Right
            } else if x < -0.05 {
                Side::Left
            } else {
                Side::Middle
            };
            Some(WireRow {
                set,
                label: w.label.clone(),
                side,
                height: w.position[2] - s.position[2],
                ends: ends(set),
            })
        })
        .collect();
    rows.sort_by_key(|r| r.set);
    rows
}

/// The proposal for old sets `used`: the same set when the new type has
/// it, else the new set on the same side in the same height order (from
/// the top) among those still free; else none.
pub fn propose(old: &[WireRow], new: &[WireRow], used: &[u32]) -> BTreeMap<u32, Option<u32>> {
    let mut out: BTreeMap<u32, Option<u32>> = BTreeMap::new();
    let has = |set: u32| new.iter().any(|w| w.set == set);
    for &set in used {
        out.insert(set, has(set).then_some(set));
    }
    for side in [Side::Left, Side::Middle, Side::Right] {
        let by_height = |rows: Vec<&WireRow>| {
            let mut rows = rows;
            rows.sort_by(|a, b| b.height.total_cmp(&a.height));
            rows.into_iter().map(|r| r.set).collect::<Vec<u32>>()
        };
        let open = by_height(
            old.iter()
                .filter(|w| w.side == side && out.get(&w.set) == Some(&None))
                .collect(),
        );
        let free = by_height(
            new.iter()
                .filter(|w| w.side == side && !out.values().any(|v| *v == Some(w.set)))
                .collect(),
        );
        for (o, n) in open.into_iter().zip(free) {
            out.insert(o, Some(n));
        }
    }
    out
}

/// An old attachment point in the window: where it is, what hangs from
/// it, how it matches the new type's joints and what becomes of it.
#[derive(Debug, Clone, PartialEq)]
pub struct PointRow {
    /// Its label.
    pub label: String,
    /// Left, right or middle.
    pub side: Side,
    /// Height above the structure's position, m.
    pub height: f64,
    /// The strings hanging from it, in words.
    pub strings: String,
    /// How it matches the new type's joints.
    pub matched: PointMatch,
    /// The new type's own point of this label: its joint and offset.
    pub by_type: Option<(String, [f64; 3])>,
    /// Every attach joint of the new type: id and the offset the point
    /// would keep there (structure axes, m).
    pub joints: Vec<(String, [f64; 3])>,
}

impl PointRow {
    /// A choice in words, for the list.
    pub fn choice_text(&self, c: Option<&PointChoice>) -> String {
        match c {
            None => "choose…".to_owned(),
            Some(PointChoice::Remove) => "remove (with what hangs only from it)".to_owned(),
            Some(PointChoice::Link { joint, offset }) => {
                let exact =
                    self.matched.exact.as_deref() == Some(joint.as_str()) && *offset == [0.0; 3];
                let typed = self
                    .by_type
                    .as_ref()
                    .is_some_and(|(j, o)| j == joint && o == offset);
                if exact {
                    format!("joint {joint} (exact)")
                } else if typed {
                    format!("as the new type has it (joint {joint})")
                } else {
                    format!("joint {joint}: {}", crate::link_tool::offset_words(*offset))
                }
            }
        }
    }

    /// The choices offered: exact, the nearest attach joint, the new
    /// type's own point, every attach joint (the offset kept), removal
    /// (not for a label the new type has: its point stays).
    pub fn choices(&self) -> Vec<PointChoice> {
        let mut out: Vec<PointChoice> = Vec::new();
        let mut add = |c: PointChoice| {
            if !out.contains(&c) {
                out.push(c);
            }
        };
        if let Some(c) = self.matched.proposal() {
            add(c);
        }
        if let Some(c) = self.matched.offer() {
            add(c);
        }
        if let Some((j, o)) = &self.by_type {
            add(PointChoice::Link {
                joint: j.clone(),
                offset: *o,
            });
        }
        for (j, o) in &self.joints {
            add(PointChoice::Link {
                joint: j.clone(),
                offset: *o,
            });
        }
        if self.by_type.is_none() {
            add(PointChoice::Remove);
        }
        out
    }
}

/// The mapping window's state.
pub struct Mapping {
    /// The structure replaced.
    pub id: String,
    /// The new structure as stored (its type and extension).
    pub structure: Structure,
    /// Its wire points as placed.
    pub wires: Vec<NewWire>,
    /// The old structure's wire points something ends at.
    pub old: Vec<WireRow>,
    /// The new structure's wire points with a set.
    pub new: Vec<WireRow>,
    /// Old set → new set (none: removed).
    pub choice: BTreeMap<u32, Option<u32>>,
    /// About the extension, when it was not kept.
    pub note: Option<String>,
    /// What is removed with the choice (or why it is refused), worked out
    /// again when the choice changes.
    pub impact: Result<Impact, String>,
    /// The choice `impact` is for.
    impact_of: (BTreeMap<u32, Option<u32>>, Vec<Option<PointChoice>>),
    /// The old structure's attachment points matched to the new type's
    /// joints.
    pub points: Vec<PointRow>,
    /// What becomes of each (in the order of [`Mapping::points`]; none:
    /// not chosen yet — Replace waits).
    pub point_choice: Vec<Option<PointChoice>>,
    /// The old structure as resolved and as stored (its own items).
    old_resolved: Structure,
    old_stored: Structure,
    /// The new type (its joints).
    new_type: ohl_structures::StructureType,
}

impl Mapping {
    /// Every attachment point has a choice.
    pub fn points_chosen(&self) -> bool {
        self.point_choice.iter().all(Option::is_some)
    }

    /// The new structure with the points chosen, and the points' moves
    /// (those the new type does not carry by itself; removals).
    pub fn built(&self) -> Result<(Structure, Vec<PointMove>), String> {
        let choices: Vec<(String, PointChoice)> = self
            .points
            .iter()
            .zip(&self.point_choice)
            .filter_map(|(r, c)| Some((r.label.clone(), c.clone()?)))
            .collect();
        let (structure, _) = with_points(
            &self.new_type,
            &self.structure,
            &self.old_resolved,
            &self.old_stored,
            &choices,
        )?;
        let moves = choices
            .iter()
            .filter_map(|(label, c)| match c {
                PointChoice::Remove => Some(PointMove {
                    label: label.clone(),
                    joint: None,
                    offset: [0.0; 3],
                }),
                PointChoice::Link { joint, offset } => {
                    let by_type = self
                        .new_type
                        .point_link(label)
                        .is_some_and(|(j, o)| j == joint && o == *offset);
                    (!by_type).then(|| PointMove {
                        label: label.clone(),
                        joint: Some(joint.clone()),
                        offset: *offset,
                    })
                }
            })
            .collect();
        Ok((structure, moves))
    }

    /// The command for the choice (confirmed: the window lists what goes).
    pub fn command(&self) -> Command {
        let (structure, points) = self
            .built()
            .unwrap_or_else(|_| (self.structure.clone(), Vec::new()));
        Command::ReplaceStructure {
            id: self.id.clone(),
            structure: Box::new(structure),
            wires: self.wires.clone(),
            sets: self.moves(),
            points,
            confirm: true,
        }
    }

    fn moves(&self) -> Vec<SetMove> {
        self.choice
            .iter()
            .map(|(&from, &to)| SetMove { from, to })
            .collect()
    }

    /// Works out what is removed again (when the choice changed).
    fn refresh(&mut self, model: &Model) {
        let key = (self.choice.clone(), self.point_choice.clone());
        if self.impact_of == key {
            return;
        }
        self.impact_of = key;
        self.impact = match (model.session(), self.built()) {
            (Some(s), Ok((structure, points))) => s
                .replacement(&self.id, &structure, &self.wires, &self.moves(), &points)
                .map(|p| p.impact)
                .map_err(|e| e.to_string()),
            (None, _) => Err("not editable".into()),
            (_, Err(e)) => Err(e),
        };
    }
}

/// Where the replacement of a structure is.
pub enum Stage {
    /// Choosing the new type.
    Pick(Box<Picker>),
    /// Saying which old wire point goes where.
    Map(Box<Mapping>),
}

/// A replacement under way.
pub struct Replace {
    /// The structure replaced.
    pub id: String,
    /// Its stage.
    pub stage: Stage,
}

/// What a frame of the replacement asks the application to do.
pub enum Step {
    /// Nothing yet.
    Wait,
    /// Closed without a change.
    Cancel,
    /// Apply this command (said in words).
    Apply(String, Command),
    /// Could not go on (said in the status line).
    Fail(String),
}

impl Replace {
    /// Starts replacing structure `id`: the picker with its type and
    /// extension.
    pub fn start(model: &Model, id: &str) -> Result<Replace, String> {
        model.can_edit()?;
        let s = model
            .stored_line()
            .and_then(|l| l.structure(id))
            .ok_or_else(|| format!("no structure {id}"))?;
        if model.types.as_ref().is_none_or(|(t, _)| t.is_empty()) {
            return Err(
                "Replace structure: no structure type in the library (make a structure type first)"
                    .into(),
            );
        }
        Ok(Replace {
            id: id.to_owned(),
            stage: Stage::Pick(Box::new(
                Picker::new(
                    format!("Replace structure {id} — the new structure type"),
                    s.structure_type.as_deref(),
                    s.extension.as_deref(),
                    true,
                    false,
                )
                .in_set(model.library_set(id, &[])),
            )),
        })
    }

    /// The type chosen: the replacement at once when every set matches and
    /// nothing goes, else the mapping window.
    pub fn chosen(
        &mut self,
        model: &Model,
        structure_type: String,
        extension: Option<String>,
    ) -> Step {
        match self.plan(model, structure_type, extension) {
            Ok(m) => {
                let m = *m;
                let every_set = m.choice.iter().all(|(from, to)| *to == Some(*from));
                // Every attachment point exactly on a joint of the new type.
                let every_point = m.points_chosen()
                    && m.points
                        .iter()
                        .zip(&m.point_choice)
                        .all(|(r, c)| c.is_some() && r.matched.proposal().as_ref() == c.as_ref());
                match &m.impact {
                    Ok(i) if every_set && every_point && !i.has_dependents() => {
                        let what = rewired_words(&m, model);
                        Step::Apply(what, m.command())
                    }
                    _ => {
                        self.stage = Stage::Map(Box::new(m));
                        Step::Wait
                    }
                }
            }
            Err(e) => Step::Fail(e),
        }
    }

    /// The new structure placed, its wire points, the proposal.
    fn plan(
        &self,
        model: &Model,
        structure_type: String,
        extension: Option<String>,
    ) -> Result<Box<Mapping>, String> {
        let id = &self.id;
        let stored = model
            .stored_line()
            .ok_or_else(|| "the model cannot be edited".to_owned())?;
        let old_stored = stored
            .structure(id)
            .ok_or_else(|| format!("no structure {id}"))?;
        let mut new = old_stored.clone();
        new.structure_type = Some(structure_type.clone());
        new.extension = extension.clone();
        new.points.clear();
        new.strings.clear();
        new.wires.clear();
        new.omit.clear();
        new.omit_sets.clear();
        new.members.clear();
        // The legs chosen one by one were the old type's (decided
        // 2026-12-13): the new one stands on its legs as its extension makes
        // them, said.
        new.legs.clear();
        let legs_note = (!old_stored.legs.is_empty()).then(|| {
            format!(
                "Its legs chosen one by one ({}) are not taken over: choose them again for \
                 type {structure_type} (Staking table, Extensions; or Properties).",
                ohl_construction::legs::legs_words(&old_stored.legs)
            )
        });
        let note = match (&old_stored.extension, &extension) {
            (Some(e), None) => Some(format!(
                "Type {structure_type} has no extension \"{e}\": placed without one."
            )),
            _ => None,
        };
        let note = match (note, legs_note) {
            (Some(a), Some(b)) => Some(format!("{a} {b}")),
            (a, b) => a.or(b),
        };
        let placed = placed(model, stored, &new)?;
        let wires: Vec<NewWire> = placed
            .wires
            .iter()
            .map(|w| NewWire {
                label: w.label.clone(),
                set: w.set,
            })
            .collect();
        let session = model
            .session()
            .ok_or_else(|| "the model cannot be edited".to_owned())?;
        // What the new structure gives without a choice: the sets used.
        let plain = session
            .replacement(id, &new, &wires, &[], &[])
            .map_err(|e| e.to_string())?;
        let used: Vec<u32> = plain.moves.iter().map(|(s, _)| *s).collect();
        let line = &model.line;
        let ends = |set: u32| {
            let p = ohl_line::SectionPoint::new(id.clone(), set);
            let mut out: Vec<String> = line
                .sections
                .iter()
                .filter(|s| s.points.contains(&p))
                .map(|s| s.id.clone())
                .collect();
            out.extend(
                line.jumpers
                    .iter()
                    .filter(|j| j.is_at(&p))
                    .map(|j| format!("jumper {}", j.id)),
            );
            if line.circuit_starts.contains(&p) {
                out.push("conductor path start".into());
            }
            out.join(", ")
        };
        let old_resolved = line
            .structure(id)
            .ok_or_else(|| format!("no structure {id}"))?;
        let old: Vec<WireRow> = wire_rows(old_resolved, &ends)
            .into_iter()
            .filter(|w| used.contains(&w.set))
            .collect();
        let new_rows = wire_rows(&placed, &|_| String::new());
        let choice = propose(&old, &new_rows, &used);
        // The old attachment points matched to the new type's joints.
        let new_type = model
            .types
            .as_ref()
            .and_then(|(t, _)| {
                t.get(model.type_in_set(model.library_set(id, &[]), &structure_type))
            })
            .ok_or_else(|| format!("type {structure_type} not in the library"))?
            .clone();
        let points = point_rows(&new_type, &new, old_resolved);
        let point_choice = points.iter().map(|r| r.matched.proposal()).collect();
        let mut m = Mapping {
            id: id.clone(),
            structure: new,
            wires,
            old,
            new: new_rows,
            choice,
            note,
            impact: Err(String::new()),
            impact_of: (BTreeMap::new(), Vec::new()),
            points,
            point_choice,
            old_resolved: old_resolved.clone(),
            old_stored: old_stored.clone(),
            new_type,
        };
        // Worked out for the choice (refresh skips an equal choice).
        m.impact_of.0.insert(u32::MAX, None);
        m.refresh(model);
        Ok(Box::new(m))
    }
}

/// The attachment points of `old` (as resolved) matched to the joints of
/// type `t` placed as `new` says: side, height, strings hanging, the
/// match, the type's own point of the label, every attach joint with the
/// offset the point would keep there.
pub fn point_rows(
    t: &ohl_structures::StructureType,
    new: &Structure,
    old: &Structure,
) -> Vec<PointRow> {
    let ([c, n], _) = ohl_line::links::axes(old.orientation_deg);
    let attach: Vec<(String, [f64; 3])> = ohl_line::links::placed_joints(t, new)
        .into_iter()
        .filter(|j| j.joint.kind == Some(ohl_structures::JointKind::Attach))
        .map(|j| (j.joint.id, j.position))
        .collect();
    match_points(t, new, &old.points)
        .into_iter()
        .zip(&old.points)
        .map(|(m, p)| {
            let x = (p.position[0] - old.position[0]) * c + (p.position[1] - old.position[1]) * n;
            let side = if x > 0.05 {
                Side::Right
            } else if x < -0.05 {
                Side::Left
            } else {
                Side::Middle
            };
            let strings: Vec<&str> = old
                .strings
                .iter()
                .filter(|s| s.top == p.label)
                .map(|s| s.label.as_str())
                .collect();
            PointRow {
                label: p.label.clone(),
                side,
                height: p.position[2] - old.position[2],
                strings: strings.join(", "),
                by_type: t.point_link(&p.label).map(|(j, o)| (j.to_owned(), o)),
                joints: attach
                    .iter()
                    .map(|(j, at)| {
                        (
                            j.clone(),
                            crate::link_tool::offset(new.orientation_deg, *at, p.position),
                        )
                    })
                    .collect(),
                matched: m,
            }
        })
        .collect()
}

/// "replaced T3 by type-02: rewired N wires".
fn rewired_words(m: &Mapping, model: &Model) -> String {
    let line = &model.line;
    let at = |p: &ohl_line::SectionPoint| {
        p.structure == m.id && matches!(m.choice.get(&p.set), Some(Some(_)))
    };
    // Those removed are not rewired.
    let (sections, jumpers) = match &m.impact {
        Ok(i) => (&i.sections[..], &i.jumpers[..]),
        Err(_) => (&[][..], &[][..]),
    };
    let n = line
        .sections
        .iter()
        .filter(|s| !sections.contains(&s.id))
        .map(|s| s.points.iter().filter(|p| at(p)).count())
        .sum::<usize>()
        + line
            .jumpers
            .iter()
            .filter(|j| !jumpers.contains(&j.id))
            .map(|j| j.points().filter(|p| at(p)).count())
            .sum::<usize>();
    let mut what = format!(
        "replaced {} by {}: rewired {n} wire{}",
        m.id,
        m.structure.structure_type.as_deref().unwrap_or("no type"),
        if n == 1 { "" } else { "s" }
    );
    if let Some(note) = &m.note {
        what.push_str(&format!(" ({note})"));
    }
    what
}

/// Structure `new` placed from the library (a line of the stored one
/// without its wires: nothing ends at its sets yet).
fn placed(model: &Model, stored: &Line, new: &Structure) -> Result<Structure, String> {
    let (types, insulators) = model
        .types
        .as_ref()
        .ok_or_else(|| "no structure library".to_owned())?;
    let mut l = stored.clone();
    l.sections.clear();
    l.jumpers.clear();
    l.spacers.clear();
    l.circuit_starts.clear();
    l.structures.retain(|s| s.id == new.id);
    l.structures[0] = new.clone();
    l.alignment_points.iter_mut().for_each(|p| {
        if p.structure.as_deref() != Some(new.id.as_str()) {
            p.structure = None;
        }
    });
    let r = l
        .resolve(types, insulators)
        .map_err(|e| format!("{}: {e}", new.id))?;
    r.structure(&new.id)
        .cloned()
        .ok_or_else(|| format!("no structure {}", new.id))
}

/// Polylines (in the case shown) of the sections and jumpers `impact`
/// removes, to draw red in the 3D view.
pub fn removed_lines(model: &Model, case: usize, impact: &Impact) -> Vec<Vec<[f64; 3]>> {
    let mut out = Vec::new();
    let Some(solved) = model.cases.get(case) else {
        return out;
    };
    for sh in solved
        .shapes
        .iter()
        .filter(|x| impact.sections.contains(&x.section))
    {
        out.extend(sh.spans.iter().map(|sp| sp.points.clone()));
    }
    // Those not calculated (not worked on): where they are drawn.
    let drawn = model.not_calculated();
    for id in impact.sections.iter().filter(|s| !solved.holds(s)) {
        out.extend(
            drawn
                .get(id)
                .into_iter()
                .flat_map(|d| d.spans.iter().cloned()),
        );
    }
    for j in solved
        .jumpers
        .iter()
        .filter(|x| impact.jumpers.contains(&x.jumper))
    {
        let (_, lines) = crate::scene::jumper_lines(&model.line, j, &solved.bundles);
        out.extend(lines);
    }
    out
}

/// The mapping window; what it asks for.
pub fn mapping_window(ctx: &egui::Context, m: &mut Mapping, model: &Model) -> Step {
    m.refresh(model);
    let mut step = Step::Wait;
    let mut open = true;
    let title = format!(
        "Replace structure {} by {}",
        m.id,
        m.structure.structure_type.as_deref().unwrap_or("no type")
    );
    let window = crate::menu::window(title.clone())
        .id(egui::Id::new(("replace-structure", m.id.clone())))
        .collapsible(false)
        .resizable(false)
        .default_width(620.0)
        // Near the top: all of it on the screen, its buttons and its × in
        // reach (its lists scroll in boxes of fixed height).
        .default_pos(ctx.content_rect().left_top() + egui::vec2(40.0, 60.0));
    let panel = crate::dockable::Panel::Replace;
    crate::dockable::show(ctx, panel, title, window, Some(&mut open), |ui| {
        crate::tool_ui::intro_of(
            ui,
            "For each wire point of the old structure, choose where its wires go on the new \
             one.",
            "A wire point is where a string holds a wire (its set number). What ends there \
             (sections, jumpers) moves to the new set chosen; \"none\" removes it, after a \
             list. Matching points are chosen already. It is one change of the project: \
             Edit › Undo (⌘Z) takes it back.",
            crate::tools::Tool::Replace,
        );
        if let Some(note) = &m.note {
            ui.colored_label(crate::check_help::note_colour(ui, note), note);
        }
        ui.separator();
        egui::Grid::new("replace-mapping")
            .striped(true)
            .num_columns(6)
            .show(ui, |ui| {
                for h in ["set", "label", "side", "height", "ends here", "new set"] {
                    ui.label(egui::RichText::new(h).small().strong());
                }
                ui.end_row();
                for w in &m.old {
                    ui.label(w.set.to_string());
                    ui.label(&w.label);
                    ui.label(w.side.name());
                    ui.label(format!("{:.2} m", w.height));
                    ui.label(&w.ends);
                    let chosen = m.choice.entry(w.set).or_insert(None);
                    let text = |set: Option<u32>| match set {
                        None => "none (removed)".to_owned(),
                        Some(s) => match m.new.iter().find(|n| n.set == s) {
                            Some(n) => format!(
                                "set {s} {} — {}, {:.2} m",
                                n.label,
                                n.side.name(),
                                n.height
                            ),
                            None => format!("set {s}"),
                        },
                    };
                    egui::ComboBox::from_id_salt(("replace-set", w.set))
                        .selected_text(text(*chosen))
                        .width(230.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(chosen, None, text(None));
                            for n in &m.new {
                                ui.selectable_value(chosen, Some(n.set), text(Some(n.set)));
                            }
                        });
                    ui.end_row();
                }
            });
        if m.old.is_empty() {
            ui.label(egui::RichText::new("Nothing ends at this structure.").weak());
        }
        ui.separator();
        attachment_points_ui(ui, m);
        ui.separator();
        let mut ok = false;
        match &m.impact {
            Ok(i) if i.has_dependents() => {
                ui.label("Removed or dropped with it (drawn red in the 3D view):");
                egui::ScrollArea::vertical()
                    .id_salt("replace-removed")
                    .max_height(180.0)
                    .min_scrolled_height(180.0)
                    .show(ui, |ui| {
                        for (title, items) in i.groups() {
                            if items.is_empty() {
                                continue;
                            }
                            ui.label(
                                egui::RichText::new(format!("{title} ({})", items.len())).strong(),
                            );
                            for it in items {
                                ui.label(egui::RichText::new(format!("  {it}")).small());
                            }
                        }
                    });
                ok = true;
            }
            Ok(_) => {
                ui.label("Nothing is removed.");
                ok = true;
            }
            Err(e) => {
                egui::ScrollArea::vertical()
                    .id_salt("replace-error")
                    .max_height(80.0)
                    .show(ui, |ui| {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                    });
            }
        }
        let chosen = m.points_chosen();
        let why = if chosen {
            "Not possible as chosen: see above"
        } else {
            "Choose what becomes of every attachment point first"
        };
        match crate::tool_ui::buttons(
            ui,
            "Replace",
            ok && chosen,
            Some(why),
            crate::tool_ui::Keys::Escape,
        ) {
            Some(crate::tool_ui::Pressed::Action) => {
                step = Step::Apply(rewired_words(m, model), m.command());
            }
            Some(crate::tool_ui::Pressed::Cancel) => step = Step::Cancel,
            None => {}
        }
    });
    if !open || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        step = Step::Cancel;
    }
    step
}

/// The Attachment points list of the mapping window: each old point
/// (label, side, height, strings hanging) and what becomes of it — an
/// exact joint taken, the nearest attach joint offered with its offset and
/// moment arm, or the user's choice; in a scroll box of fixed height.
fn attachment_points_ui(ui: &mut egui::Ui, m: &mut Mapping) {
    ui.label(egui::RichText::new(format!("Attachment points ({})", m.points.len())).strong())
        .on_hover_text(
            "Each old attachment point linked to a joint of the new type: a joint at its very \
             position is taken; else the nearest attach joint is offered, the distance kept as \
             the point's offset (its moment is applied at the joint by the structure analysis); \
             or choose another, or remove it",
        );
    if m.points.is_empty() {
        ui.label(egui::RichText::new("The old structure has no attachment point.").weak());
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("replace-points")
        .max_height(120.0)
        .show(ui, |ui| {
            egui::Grid::new("replace-points-grid")
                .striped(true)
                .num_columns(6)
                .show(ui, |ui| {
                    for h in ["point", "side", "height", "strings", "match", "becomes"] {
                        ui.label(egui::RichText::new(h).small().strong());
                    }
                    ui.end_row();
                    for (k, r) in m.points.iter().enumerate() {
                        ui.label(&r.label);
                        ui.label(r.side.name());
                        ui.label(format!("{:.2} m", r.height));
                        ui.label(&r.strings);
                        let what = match (&r.matched.exact, &r.matched.nearest) {
                            (Some(j), _) => format!("exact: joint {j}"),
                            (None, Some(o)) => format!(
                                "nearest: joint {}, {:.3} m away; moment arm {:.3} m",
                                o.joint,
                                o.distance,
                                o.offset[0].hypot(o.offset[1])
                            ),
                            (None, None) if r.matched.tie => {
                                "attach joints equally near: choose".to_owned()
                            }
                            (None, None) => "no attach joint".to_owned(),
                        };
                        if r.matched.exact.is_some() {
                            ui.colored_label(crate::menu::ok_color(ui), what);
                        } else {
                            ui.colored_label(ui.visuals().warn_fg_color, what);
                        }
                        let chosen = &mut m.point_choice[k];
                        egui::ComboBox::from_id_salt(("replace-point", k))
                            .selected_text(r.choice_text(chosen.as_ref()))
                            .width(300.0)
                            .show_ui(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(240.0)
                                    .show(ui, |ui| {
                                        for c in r.choices() {
                                            let text = r.choice_text(Some(&c));
                                            ui.selectable_value(chosen, Some(c), text);
                                        }
                                    });
                            });
                        ui.end_row();
                    }
                });
        });
}

/// The picker or the mapping window of `r`'s replacement, and what they
/// end with.
pub fn window(
    ctx: &egui::Context,
    r: &mut crate::app::Ready,
    rs: Option<&eframe::egui_wgpu::RenderState>,
) {
    let Some(mut rep) = r.replace.take() else {
        if !r.view3d.removed.is_empty() {
            r.view3d.removed.clear();
            r.view3d.dirty.insert(crate::scene::Layer::Draft);
        }
        return;
    };
    let step = match &mut rep.stage {
        Stage::Pick(p) => {
            let id = egui::Id::new(("replace-picker", rep.id.clone()));
            match p.show(ctx, id, &r.model, rs, &mut r.picker_preview) {
                Some(Outcome::Choose {
                    structure_type: Some(t),
                    extension,
                }) => rep.chosen(&r.model, t, extension),
                Some(_) => Step::Cancel,
                None => Step::Wait,
            }
        }
        Stage::Map(m) => mapping_window(ctx, m, &r.model),
    };
    // What would be removed, red in the 3D view.
    let lines = match &rep.stage {
        Stage::Map(m) => match &m.impact {
            Ok(i) => removed_lines(&r.model, r.case, i),
            Err(_) => Vec::new(),
        },
        Stage::Pick(_) => Vec::new(),
    };
    if lines != r.view3d.removed {
        r.view3d.removed = lines;
        r.view3d.dirty.insert(crate::scene::Layer::Draft);
    }
    match step {
        Step::Wait => r.replace = Some(rep),
        Step::Cancel => {}
        Step::Apply(what, command) => {
            r.perform(crate::edit::Action::Command { what, command });
        }
        Step::Fail(e) => r.status = Some((e, true)),
    }
    if r.replace.is_none() && !r.view3d.removed.is_empty() {
        r.view3d.removed.clear();
        r.view3d.dirty.insert(crate::scene::Layer::Draft);
    }
}
