// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The strings window: the strings holding a wire point, their command,
//! the window drawn.

use super::*;
use crate::tables::kept_values::Gives;
use ohl_structures::insulators::PostDeflection;

impl StringForm {
    /// A new I-string on structure `id`: the next free set, hanging 3 m
    /// from a point of the structure (the first no string hangs from, else
    /// the first; a new point only on a structure without points, 20 m up).
    pub fn new_on(model: &Model, id: &str) -> Option<Self> {
        let s = model.line.structure(id)?;
        let set = s.sets().max().unwrap_or(0) + 1;
        let local = |p| to_local(s.position, s.orientation_deg, p);
        let top = s
            .points
            .iter()
            .find(|p| !s.strings.iter().any(|x| x.top == p.label))
            .or(s.points.first())
            .map_or([0.0, 0.0, 20.0], |p| local(p.position));
        let mut form = Self {
            new: true,
            structure: id.to_owned(),
            set,
            points: s
                .points
                .iter()
                .map(|p| PointRow {
                    description: p.description.clone(),
                    label: p.label.clone(),
                    at: to_local(s.position, s.orientation_deg, p.position),
                })
                .collect(),
            wires: Vec::new(),
            strings: Vec::new(),
            opened: (Vec::new(), Vec::new()),
            overrides_type: false,
            note: None,
            joints: Default::default(),
        };
        form.preset(Preset::I, top, model);
        Some(form)
    }

    /// A new upright post insulator on structure `id` (the Add post
    /// insulator tool, 2026-11-14): standing on its point `label`, else on
    /// the point a new string would hang from ([`Self::new_on`]); the next
    /// free set at its top. The window offers the horizontal and the
    /// braced post (its shapes).
    pub fn post_on(model: &Model, id: &str, label: Option<&str>) -> Option<Self> {
        let mut form = Self::new_on(model, id)?;
        let top = match label {
            Some(l) => form.points.iter().find(|p| p.label == l)?.at,
            None => form
                .strings
                .first()
                .and_then(|x| form.points.iter().find(|p| p.label == x.top))
                .map_or([0.0, 0.0, 20.0], |p| p.at),
        };
        form.preset(Preset::StationPost, top, model);
        Some(form)
    }

    /// A new string hanging from point `label` of structure `id`: a
    /// structure point (a new set, its wire point 3 m straight down), or a
    /// wire point (its strings' window, the new string added below it with
    /// the next free set: a TAK).
    pub fn hanging_from(model: &Model, id: &str, label: &str) -> Option<Self> {
        let s = model.line.structure(id)?;
        let next_set = s.sets().max().unwrap_or(0) + 1;
        let mut form = if s.wire(label).is_some() {
            Self::of_wire(model, id, label)?
        } else {
            s.point(label)?;
            let mut form = Self::new_on(model, id)?;
            form.wires.clear();
            form.strings.clear();
            form.points.retain(|p| s.point(&p.label).is_some());
            form
        };
        let top = form
            .points
            .iter()
            .find(|p| p.label == label)
            .map(|p| p.at)
            .or_else(|| form.wires.iter().find(|w| w.label == label).map(|w| w.at))?;
        let set = form
            .wires
            .iter()
            .filter_map(|w| w.set)
            .fold(next_set, |a, b| a.max(b + 1));
        if form.new {
            form.set = set;
        }
        let wire = form.free_label(model, &format!("W{set}"));
        form.wires.push(WireRow {
            description: Default::default(),
            label: wire.clone(),
            at: from_polar(top, 0.0, 0.0, 3.0),
            set: Some(set),
            weight: 0.0,
            dead_end: false,
            dead_end_was: false,
        });
        let string = form.free_label(model, &format!("S{set}"));
        form.strings.push(StringRow {
            label: string,
            top: label.to_owned(),
            wire,
            ..Default::default()
        });
        Some(form)
    }

    /// The strings holding wire point `set` of structure `id`
    /// ([`Self::of_wire`]).
    pub fn of(model: &Model, id: &str, set: u32) -> Option<Self> {
        let s = model.line.structure(id)?;
        Self::of_wire(model, id, &s.wire_at_set(set)?.label)
    }

    /// The strings holding wire point `wire` of structure `id` and those
    /// joined to them (where they are as resolved, their values as stored:
    /// what a library entry gives is not a string's own); its set, else one among them, else 0
    /// (a jumper's helping string: no wire ends there).
    pub fn of_wire(model: &Model, id: &str, wire: &str) -> Option<Self> {
        let s = model.line.structure(id)?;
        let c = s.component(wire);
        let set = s
            .wire(wire)
            .and_then(|w| w.set)
            .or_else(|| c.wires.iter().find_map(|&i| s.wires[i].set))
            .unwrap_or(0);
        let local = |p| to_local(s.position, s.orientation_deg, p);
        let wires: Vec<WireRow> = c
            .wires
            .iter()
            .map(|&i| {
                let w = &s.wires[i];
                WireRow {
                    description: w.description.clone(),
                    label: w.label.clone(),
                    at: local(w.position),
                    set: w.set,
                    weight: w.weight,
                    dead_end: model.line.is_dead_end(s, &w.label),
                    dead_end_was: model.line.is_dead_end(s, &w.label),
                }
            })
            .collect();
        let strings: Vec<StringRow> = c
            .strings
            .iter()
            .map(|&i| string_row(model, s, &s.strings[i]))
            .collect();
        let overrides_type = s.structure_type.is_some()
            && model.stored_line().is_some_and(|l| {
                l.structure(id).is_some_and(|x| {
                    x.wires
                        .iter()
                        .any(|w| wires.iter().any(|r| r.label == w.label))
                })
            });
        Some(Self {
            new: false,
            structure: id.to_owned(),
            set,
            points: s
                .points
                .iter()
                .map(|p| PointRow {
                    description: p.description.clone(),
                    label: p.label.clone(),
                    at: local(p.position),
                })
                .collect(),
            opened: (
                strings.iter().map(|x| x.label.clone()).collect(),
                wires.iter().map(|w| w.label.clone()).collect(),
            ),
            wires,
            strings,
            overrides_type,
            note: None,
            joints: Default::default(),
        })
    }

    /// The strings holding the wire point of string `label` of structure
    /// `id` (one with a set among them).
    pub fn of_string(model: &Model, id: &str, label: &str) -> Option<Self> {
        let s = model.line.structure(id)?;
        Self::of_wire(model, id, &s.string(label)?.wire)
    }

    /// A label like `stem` not taken on the structure nor in the form.
    pub(super) fn free_label(&self, model: &Model, stem: &str) -> String {
        let s = model.line.structure(&self.structure);
        let taken = |l: &str| {
            self.points.iter().any(|p| p.label == l)
                || self.wires.iter().any(|w| w.label == l)
                || self.strings.iter().any(|x| x.label == l)
                || s.is_some_and(|s| s.node(l).is_some() || s.string(l).is_some())
        };
        if !taken(stem) {
            return stem.to_owned();
        }
        (2..)
            .map(|n| format!("{stem}.{n}"))
            .find(|l| !taken(l))
            .expect("a free label")
    }

    /// Replaces the strings and wire points by a preset hanging from `top`
    /// (local): new points, wire points and strings, the set(s) from the
    /// form's.
    pub fn preset(&mut self, preset: Preset, top: [f64; 3], model: &Model) {
        let set = self.set;
        // Points the earlier preset added (not on the structure) go.
        let on_structure = model.line.structure(&self.structure);
        self.points
            .retain(|p| on_structure.is_some_and(|s| s.point(&p.label).is_some()));
        self.wires.clear();
        self.strings.clear();
        let at = |d: [f64; 3]| [top[0] + d[0], top[1] + d[1], top[2] + d[2]];
        // A point of the structure already there (within 5 cm) is used;
        // a new one only where there is none.
        let point = |form: &mut Self, stem: &str, d: [f64; 3]| {
            let p = at(d);
            if let Some(q) = form
                .points
                .iter()
                .find(|q| (0..3).all(|k| (q.at[k] - p[k]).abs() < 0.05))
            {
                return q.label.clone();
            }
            let label = form.free_label(model, stem);
            form.points.push(PointRow {
                description: Default::default(),
                label: label.clone(),
                at: at(d),
            });
            label
        };
        let wire = |form: &mut Self, stem: &str, d: [f64; 3], set: Option<u32>| {
            let label = form.free_label(model, stem);
            form.wires.push(WireRow {
                description: Default::default(),
                label: label.clone(),
                at: at(d),
                set,
                weight: 0.0,
                dead_end: false,
                dead_end_was: false,
            });
            label
        };
        let string = |form: &mut Self, stem: &str, top: &str, wire: &str, strain: bool| {
            let label = form.free_label(model, stem);
            form.strings.push(StringRow {
                label,
                top: top.to_owned(),
                wire: wire.to_owned(),
                strain,
                ..Default::default()
            });
        };
        match preset {
            Preset::I => {
                let a = point(self, &format!("A{set}"), [0.0; 3]);
                let w = wire(self, &format!("W{set}"), [0.0, 0.0, -3.0], Some(set));
                string(self, &format!("S{set}"), &a, &w, false);
            }
            Preset::V | Preset::VAndString => {
                let l = point(self, &format!("A{set}-L"), [-2.0, 0.0, 0.0]);
                let r = point(self, &format!("A{set}-R"), [2.0, 0.0, 0.0]);
                let tip = if preset == Preset::V {
                    wire(self, &format!("W{set}"), [0.0, 0.0, -3.0], Some(set))
                } else {
                    wire(self, &format!("V{set}"), [0.0, 0.0, -3.0], None)
                };
                string(self, &format!("S{set}-L"), &l, &tip, false);
                string(self, &format!("S{set}-R"), &r, &tip, false);
                if preset == Preset::VAndString {
                    let w = wire(self, &format!("W{set}"), [0.0, 0.0, -3.5], Some(set));
                    string(self, &format!("S{set}"), &tip, &w, false);
                }
            }
            Preset::Tak => {
                let a = point(self, &format!("A{set}"), [0.0; 3]);
                let n = wire(self, &format!("N{set}"), [0.0, 0.0, -3.0], None);
                let b = wire(self, &format!("W{set}"), [0.0, -3.0, -3.0], Some(set));
                let f = wire(
                    self,
                    &format!("W{}", set + 1),
                    [0.0, 3.0, -3.0],
                    Some(set + 1),
                );
                string(self, &format!("S{set}"), &a, &n, false);
                string(self, &format!("S{set}-B"), &n, &b, true);
                string(self, &format!("S{set}-F"), &n, &f, true);
            }
            // Post insulators (2026-11-14): 1.5 m long, an invented length
            // to change; standing out to the side of the structure the
            // point is on (its right for a point on the axis).
            Preset::StationPost | Preset::LinePost | Preset::BracedPost => {
                let side = if top[0] < 0.0 { -1.0 } else { 1.0 };
                let base = point(self, &format!("A{set}"), [0.0; 3]);
                let tip = match preset {
                    Preset::StationPost => [0.0, 0.0, 1.5],
                    _ => [1.5 * side, 0.0, 0.0],
                };
                let w = wire(self, &format!("W{set}"), tip, Some(set));
                string(self, &format!("P{set}"), &base, &w, false);
                let p = self.strings.last_mut().expect("the post");
                p.post.post = true;
                p.post.hinged = preset == Preset::BracedPost;
                if preset == Preset::BracedPost {
                    let b = point(self, &format!("A{set}-B"), [0.0, 0.0, 1.5]);
                    string(self, &format!("B{set}"), &b, &w, false);
                }
            }
        }
        // Its strain strings' wire points are dead ends.
        for w in &mut self.wires {
            w.dead_end = self.strings.iter().any(|x| x.wire == w.label && x.strain);
        }
    }

    /// String `k` takes an insulator assembly of the library, a post where
    /// the assembly is one; its values are the assembly's, not its own; the
    /// wire point it makes moves to the assembly's length (same
    /// angles), a strain clamp where the assembly is a tension one. What
    /// was only the entry's before goes, as in the Strings table
    /// ([`crate::tables::kept_values::replace`]). `id` not in `library`:
    /// nothing changes.
    pub fn take_from_library(
        &mut self,
        k: usize,
        library: &ohl_structures::InsulatorLibrary,
        id: &str,
    ) {
        let (Some(x), Some(new)) = (self.strings.get_mut(k), library.get(id)) else {
            return;
        };
        x.take_back();
        let old = x.insulator.as_deref().and_then(|i| library.get(i));
        let strain = x.strain;
        let mut own = own_string(x, strain);
        crate::tables::kept_values::replace(&mut own, old, new);
        x.strain = own.strain;
        if x.post.post && !own.post {
            x.post = crate::editors::PostRow::default();
        }
        x.take(own);
        if new.kind == ohl_structures::AssemblyKind::Post {
            x.post.by_entry = !x.post.post;
            x.post.post = true;
            // (A post does not swing: these are not shown.)
            x.no_swing();
        }
        let a = &LibraryString::of(new);
        let (top, wire) = (x.top.clone(), x.wire.clone());
        let owns = self.strings.iter().position(|y| y.wire == wire) == Some(k);
        let at = self
            .points
            .iter()
            .find(|p| p.label == top)
            .map(|p| p.at)
            .or_else(|| self.wires.iter().find(|w| w.label == top).map(|w| w.at));
        if owns
            && let Some(top) = at
            && let Some(w) = self.wires.iter_mut().find(|w| w.label == wire)
        {
            let (down, dir, _) = polar(top, w.at);
            w.at = from_polar(top, down, dir, a.length);
            if w.set.is_some() {
                w.dead_end = a.strain;
            }
        }
    }

    /// String `k` has no library label from now on ("(given here)"): all
    /// its entry gave are its own values, seen in the window and changed
    /// there. Its shapes with them.
    ///
    /// # Errors
    ///
    /// The entry gave what a string cannot have as its own (shapes blocked
    /// from swinging or twisting), or the strings as they are now cannot be
    /// read: nothing changes.
    pub fn give_here(&mut self, model: &Model, k: usize) -> Result<(), String> {
        let Some(id) = self.strings.get(k).and_then(|x| x.insulator.clone()) else {
            return Ok(());
        };
        let Some((structures, library)) = model.types.as_ref() else {
            self.strings[k].insulator = None;
            return Ok(());
        };
        let Some(a) = library.get(&id) else {
            // Not in the library: it gives nothing.
            self.strings[k].insulator = None;
            return Ok(());
        };
        // The string as stored and as the line would have it, the window
        // applied.
        let mut line = model.stored_line().unwrap_or(&model.line).clone();
        let label = &self.strings[k].label;
        let not_found = || format!("{} {label}: not in the line", self.structure);
        let s = line
            .structures
            .iter_mut()
            .find(|s| s.id == self.structure)
            .ok_or_else(not_found)?;
        self.apply_to(s, model.line.structure(&self.structure));
        let mut own = s.string(label).ok_or_else(not_found)?.clone();
        let line = line
            .resolve_with(structures, library, Some(&model.resolve_cache))
            .map_err(|e| e.to_string())?;
        let was = line
            .structure(&self.structure)
            .and_then(|s| s.string(label))
            .ok_or_else(not_found)?;
        crate::tables::kept_values::keep(&mut own, was, a)?;
        let before = self.strings[k].clone();
        let post = own.post;
        let x = &mut self.strings[k];
        x.take(own);
        // A post is no tension string, whatever the string was before.
        x.strain &= !post;
        let after = x.clone();
        x.given = Some(Box::new(GivenHere {
            v: a.kind == ohl_structures::AssemblyKind::VString,
            entry: LibraryString::of(a),
            before,
            after,
        }));
        Ok(())
    }

    /// Row `x` as it is applied: one given here whose length, weight, wind
    /// area and stiffness are still its entry's has its entry again. The
    /// program gives a string without a label the entry of those values
    /// (its shapes would count twice, its own and the entry's); a V's are
    /// not looked for.
    fn applied<'a>(&self, x: &'a StringRow) -> std::borrow::Cow<'a, StringRow> {
        let unchanged = x.given.as_deref().is_some_and(|g| {
            let strain = self.is_strain(x);
            self.length(x).is_some_and(|length| {
                !g.v && g
                    .entry
                    .is_found_by(strain, length, x.weight, x.wind_area, x.stiffness)
            })
        });
        let mut x = std::borrow::Cow::Borrowed(x);
        if unchanged {
            x.to_mut().take_back();
        }
        x
    }

    /// Whether row `x` is a tension string as applied: one to a set where
    /// the set is made a dead end, a suspension one where it is made none.
    fn is_strain(&self, x: &StringRow) -> bool {
        match self.wires.iter().find(|w| w.label == x.wire) {
            Some(w) if w.set.is_some() && w.dead_end != w.dead_end_was => w.dead_end,
            _ => x.strain,
        }
    }

    /// The wire points hanging under wire point `wire` (itself, the wire
    /// points of the strings hanging from it, and so on).
    pub(super) fn chain_below(&self, wire: &str) -> Vec<String> {
        let mut out = vec![wire.to_owned()];
        let mut k = 0;
        while k < out.len() {
            for x in &self.strings {
                if x.top == out[k] && !out.contains(&x.wire) {
                    out.push(x.wire.clone());
                }
            }
            k += 1;
        }
        out
    }

    /// The wire points string `k` may end at (besides a new one of its
    /// own): the form's and the structure's other wire points, but the one
    /// it ends at, the one it hangs from and those hanging below it (a
    /// loop).
    pub fn end_choices(&self, model: &Model, k: usize) -> Vec<String> {
        let Some(x) = self.strings.get(k) else {
            return Vec::new();
        };
        let below = self.chain_below(&x.wire);
        let mut out: Vec<String> = self.wires.iter().map(|w| w.label.clone()).collect();
        if let Some(s) = model.line.structure(&self.structure) {
            for w in &s.wires {
                if !out.contains(&w.label) {
                    out.push(w.label.clone());
                }
            }
        }
        out.retain(|w| {
            *w != x.wire
                && *w != x.top
                && !below.contains(w)
                && !(self.wires.iter().any(|r| r.label == *w)
                    && self.chain_below(w).contains(&x.top))
        });
        out
    }

    /// The wire points string `k` may hang from: the form's and the
    /// structure's others (with or without a set: a TAK's tension strings
    /// hang from a suspension string's wire point), but its own and those
    /// hanging below it (a loop).
    pub fn top_choices(&self, model: &Model, k: usize) -> Vec<String> {
        let Some(x) = self.strings.get(k) else {
            return Vec::new();
        };
        let below = self.chain_below(&x.wire);
        let mut out: Vec<String> = self.wires.iter().map(|w| w.label.clone()).collect();
        if let Some(s) = model.line.structure(&self.structure) {
            for w in &s.wires {
                if !out.contains(&w.label) {
                    out.push(w.label.clone());
                }
            }
        }
        out.retain(|w| !below.contains(w));
        out
    }

    /// String `k` hangs from wire point `top` of the form or the structure
    /// ([`Self::move_top`]); one outside the form is taken in first with
    /// what moves with it.
    pub fn hang_from(&mut self, model: &Model, k: usize, top: &str) -> Result<(), String> {
        let in_form =
            self.points.iter().any(|p| p.label == top) || self.wires.iter().any(|w| w.label == top);
        if !in_form {
            self.absorb(model, top);
        }
        self.move_top(k, top)
    }

    /// Takes wire point `wire` of the structure (as resolved) into the
    /// form with the strings and wire points joined to it, to be edited
    /// and applied with the rest.
    pub(super) fn absorb(&mut self, model: &Model, wire: &str) {
        let Some(s) = model.line.structure(&self.structure) else {
            return;
        };
        let c = s.component(wire);
        let local = |p| to_local(s.position, s.orientation_deg, p);
        for &i in &c.wires {
            let w = &s.wires[i];
            if self.wires.iter().any(|r| r.label == w.label) {
                continue;
            }
            let dead_end = model.line.is_dead_end(s, &w.label);
            self.wires.push(WireRow {
                description: w.description.clone(),
                label: w.label.clone(),
                at: local(w.position),
                set: w.set,
                weight: w.weight,
                dead_end,
                dead_end_was: dead_end,
            });
            self.opened.1.push(w.label.clone());
        }
        for &i in &c.strings {
            let x = &s.strings[i];
            if self.strings.iter().any(|y| y.label == x.label) {
                continue;
            }
            self.strings.push(string_row(model, s, x));
            self.opened.0.push(x.label.clone());
        }
    }

    /// String `k` ends at wire point `wire` (of the form or the structure)
    /// instead, keeping its length: where one string ends there already,
    /// the two make a V and the point goes where both lengths meet; where
    /// none does, it goes to the string's end; what hangs below moves
    /// along. The wire point it alone held goes: what hung from it hangs
    /// from the new end (lengths kept), its set going along where the new
    /// end has none. Refused (nothing changes) where the legs cannot meet,
    /// where two strings end there already, where it would hang below
    /// itself, or where both wire points have a set.
    pub fn end_at(&mut self, model: &Model, k: usize, wire: &str) -> Result<(), String> {
        let at = |f: &Self, l: &str| {
            f.points
                .iter()
                .find(|p| p.label == l)
                .map(|p| p.at)
                .or_else(|| f.wires.iter().find(|w| w.label == l).map(|w| w.at))
        };
        let dist =
            |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
        let Some(x) = self.strings.get(k).cloned() else {
            return Ok(());
        };
        if !self.end_choices(model, k).iter().any(|w| w == wire) {
            return Err(format!(
                "{} cannot end at {wire}: it hangs from it, ends there already or {wire} hangs below it",
                x.label
            ));
        }
        let before = self.clone();
        let result = (|| {
            if !self.wires.iter().any(|w| w.label == wire) {
                self.absorb(model, wire);
            }
            // Its wire point now: held by it alone, what hangs from it is
            // hung from the new end instead (moving along, lengths kept),
            // its set going along where the new end has none.
            let alone = !self
                .strings
                .iter()
                .enumerate()
                .any(|(i, y)| i != k && y.wire == x.wire);
            let hanging: Vec<String> = self
                .strings
                .iter()
                .filter(|y| y.top == x.wire)
                .map(|y| y.label.clone())
                .collect();
            let old_set = self
                .wires
                .iter()
                .find(|w| w.label == x.wire)
                .and_then(|w| w.set);
            let new_set = self
                .wires
                .iter()
                .find(|w| w.label == wire)
                .and_then(|w| w.set);
            if alone && let (Some(a), Some(b)) = (old_set, new_set) {
                return Err(format!(
                    "{} cannot end at {wire}: {} (set {a}) would go and {wire} has a set already \
                     ({b}) — take one of the sets away first",
                    x.label, x.wire
                ));
            }
            let (Some(top), Some(old), Some(w)) =
                (at(self, &x.top), at(self, &x.wire), at(self, wire))
            else {
                self.strings[k].wire = wire.to_owned();
                return Ok(());
            };
            let length = dist(top, old);
            let legs: Vec<usize> = (0..self.strings.len())
                .filter(|&i| i != k && self.strings[i].wire == wire)
                .collect();
            let target = match legs[..] {
                [] => {
                    let l = dist(top, w);
                    let u = if l > 1e-9 {
                        [0, 1, 2].map(|i| (w[i] - top[i]) / l)
                    } else {
                        [0.0, 0.0, -1.0]
                    };
                    [0, 1, 2].map(|i| top[i] + length * u[i])
                }
                [o] => {
                    let other = &self.strings[o];
                    let ot = at(self, &other.top).unwrap_or(w);
                    let lo = dist(ot, w);
                    let apart = dist(top, ot);
                    ohl_structures::structures::v_meeting(top, length, ot, lo, w).ok_or_else(|| {
                        format!(
                            "{} cannot end at {wire}: it is {length:.3} m long and {} {lo:.3} m, but \
                             their tops ({} and {}) are {apart:.3} m apart — the two legs cannot meet",
                            x.label, other.label, x.top, other.top
                        )
                    })?
                }
                _ => {
                    return Err(format!(
                        "{} cannot end at {wire}: two strings meet there already",
                        x.label
                    ));
                }
            };
            self.place_wire(wire, target);
            if alone {
                // What hangs from the old end: below the new one, as it was
                // below the old (moved by as much).
                let d = [0, 1, 2].map(|i| target[i] - old[i]);
                let below: Vec<String> = self
                    .chain_below(&x.wire)
                    .into_iter()
                    .filter(|w| *w != x.wire)
                    .collect();
                for r in self.wires.iter_mut().filter(|r| below.contains(&r.label)) {
                    r.at = [0, 1, 2].map(|i| r.at[i] + d[i]);
                }
                for y in self
                    .strings
                    .iter_mut()
                    .filter(|y| hanging.contains(&y.label))
                {
                    y.top = wire.to_owned();
                }
                if new_set.is_none()
                    && let Some(set) = old_set
                    && let Some(w) = self.wires.iter_mut().find(|w| w.label == wire)
                {
                    w.set = Some(set);
                }
            }
            self.strings[k].wire = wire.to_owned();
            self.drop_unused_wires();
            Ok(())
        })();
        if result.is_err() {
            *self = before;
        }
        result
    }

    /// Moves wire point `wire` to `at`, and what hangs below it along
    /// with it (their strings keep their lengths).
    pub fn place_wire(&mut self, wire: &str, at: [f64; 3]) {
        let Some(w) = self.wires.iter().find(|w| w.label == wire).map(|w| w.at) else {
            return;
        };
        let d = [0, 1, 2].map(|i| at[i] - w[i]);
        let below = self.chain_below(wire);
        for r in self.wires.iter_mut().filter(|r| below.contains(&r.label)) {
            r.at = [0, 1, 2].map(|i| r.at[i] + d[i]);
        }
    }

    /// String `k` takes length `length`, the other strings keeping theirs:
    /// its wire point moves along it (an I), or where it and the other leg
    /// meet (a V); what hangs below moves along. Where no such point
    /// exists, nothing changes and the reason is returned.
    pub fn set_length(&mut self, k: usize, length: f64) -> Result<(), String> {
        let at = |f: &Self, l: &str| {
            f.points
                .iter()
                .find(|p| p.label == l)
                .map(|p| p.at)
                .or_else(|| f.wires.iter().find(|w| w.label == l).map(|w| w.at))
        };
        let dist =
            |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
        let Some(x) = self.strings.get(k).cloned() else {
            return Ok(());
        };
        if !(length.is_finite() && length > 0.0) {
            return Err(format!("{}: a length must be more than 0", x.label));
        }
        let (Some(top), Some(w)) = (at(self, &x.top), at(self, &x.wire)) else {
            return Ok(());
        };
        let legs: Vec<usize> = (0..self.strings.len())
            .filter(|&i| i != k && self.strings[i].wire == x.wire)
            .collect();
        let target = match legs.first() {
            None => {
                let l = dist(top, w);
                let u = if l > 1e-9 {
                    [0, 1, 2].map(|i| (w[i] - top[i]) / l)
                } else {
                    [0.0, 0.0, -1.0]
                };
                [0, 1, 2].map(|i| top[i] + length * u[i])
            }
            Some(&o) => {
                let other = &self.strings[o];
                let ot = at(self, &other.top).unwrap_or(w);
                let lo = dist(ot, w);
                let apart = dist(top, ot);
                let p = ohl_structures::structures::v_meeting(top, length, ot, lo, w).ok_or_else(|| {
                    format!(
                        "{} cannot be {length:.3} m long: with {} at {lo:.3} m the two legs of the V \
                         cannot meet — their tops ({} and {}) are {apart:.3} m apart, so the legs \
                         must be at least {apart:.3} m together and differ by at most {apart:.3} m",
                        x.label, other.label, x.top, other.top
                    )
                })?;
                for &i in &legs[1..] {
                    let y = &self.strings[i];
                    if let Some(yt) = at(self, &y.top)
                        && (dist(yt, p) - dist(yt, w)).abs() > 1e-3
                    {
                        return Err(format!(
                            "{} cannot be {length:.3} m long: {} would change its length",
                            x.label, y.label
                        ));
                    }
                }
                p
            }
        };
        self.place_wire(&x.wire, target);
        Ok(())
    }

    /// String `k` hangs from `top` instead, keeping its length: its wire
    /// point moves with it (and what hangs below, unchanged). A V's leg
    /// keeps its length and the other leg's: its wire point goes where
    /// both meet; where they cannot, nothing changes and the reason is
    /// returned.
    pub fn move_top(&mut self, k: usize, top: &str) -> Result<(), String> {
        let at = |f: &Self, l: &str| {
            f.points
                .iter()
                .find(|p| p.label == l)
                .map(|p| p.at)
                .or_else(|| f.wires.iter().find(|w| w.label == l).map(|w| w.at))
        };
        let dist =
            |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
        let Some(x) = self.strings.get(k).cloned() else {
            return Ok(());
        };
        let below = self.chain_below(&x.wire);
        if below.iter().any(|w| w == top) {
            return Err(format!(
                "{} cannot hang from {top}: {top} hangs below it",
                x.label
            ));
        }
        let (Some(old), Some(new), Some(w)) = (at(self, &x.top), at(self, top), at(self, &x.wire))
        else {
            self.strings[k].top = top.to_owned();
            return Ok(());
        };
        let length = dist(old, w);
        let legs: Vec<usize> = (0..self.strings.len())
            .filter(|&i| i != k && self.strings[i].wire == x.wire)
            .collect();
        let target = match legs.first() {
            None => [0, 1, 2].map(|i| w[i] + new[i] - old[i]),
            Some(&o) => {
                let other = &self.strings[o];
                let ot = at(self, &other.top).unwrap_or(w);
                let lo = dist(ot, w);
                let p = ohl_structures::structures::v_meeting(new, length, ot, lo, w).ok_or_else(
                    || {
                        format!(
                            "{} cannot hang from {top}: it is {length:.2} m long and {} {lo:.2} m, \
                         but {top} is {:.2} m from {} — the two legs of the V cannot meet",
                            x.label,
                            other.label,
                            dist(new, ot),
                            other.top
                        )
                    },
                )?;
                // A third leg (or more) must keep its length too.
                for &i in &legs[1..] {
                    let y = &self.strings[i];
                    if let Some(yt) = at(self, &y.top)
                        && (dist(yt, p) - dist(yt, w)).abs() > 1e-3
                    {
                        return Err(format!(
                            "{} cannot hang from {top}: {} would change its length",
                            x.label, y.label
                        ));
                    }
                }
                p
            }
        };
        self.place_wire(&x.wire, target);
        self.strings[k].top = top.to_owned();
        Ok(())
    }

    /// Takes away the wire points no string ends at any more, with the
    /// strings hanging from them (and so on).
    pub fn drop_unused_wires(&mut self) {
        loop {
            let unused: Vec<String> = self
                .wires
                .iter()
                .filter(|w| !self.strings.iter().any(|x| x.wire == w.label))
                .map(|w| w.label.clone())
                .collect();
            if unused.is_empty() {
                return;
            }
            self.wires.retain(|w| !unused.contains(&w.label));
            self.strings.retain(|x| !unused.contains(&x.top));
        }
    }

    /// A string's length, m (from its rows' positions).
    pub fn length(&self, x: &StringRow) -> Option<f64> {
        let at = |l: &str| {
            self.points
                .iter()
                .find(|p| p.label == l)
                .map(|p| p.at)
                .or_else(|| self.wires.iter().find(|w| w.label == l).map(|w| w.at))
        };
        let (a, b) = (at(&x.top)?, at(&x.wire)?);
        Some((0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt())
    }

    /// The form put on structure `s` (as stored): its strings and wire
    /// points as the structure's own (replacing those it was opened with;
    /// for a typed structure, over the type's), its points where new or
    /// moved from `resolved` (the structure as resolved).
    pub fn apply_to(&self, s: &mut Structure, resolved: Option<&Structure>) {
        let (position, orientation) = (s.position, s.orientation_deg);
        let global = |p| to_global(position, orientation, p);
        // The points and wire points moved, or new. (One not in the form: not
        // its to move.)
        let moved: Vec<&str> = {
            let was = |l: &str| {
                let of = |s: &Structure| s.node(l).map(|n| n.position());
                of(s).or_else(|| resolved.and_then(of))
            };
            let points = self.points.iter().map(|p| (p.label.as_str(), p.at));
            let wires = self.wires.iter().map(|w| (w.label.as_str(), w.at));
            points
                .chain(wires)
                .filter(|(l, at)| {
                    let now = global(*at);
                    !was(l).is_some_and(|q| (0..3).all(|k| (q[k] - now[k]).abs() < 1e-6))
                })
                .map(|(l, _)| l)
                .collect()
        };
        let still = |l: &str| !moved.contains(&l);
        for p in &self.points {
            // The structure's own, as it was.
            if still(&p.label)
                && !self.joints.contains_key(&p.label)
                && (s.point(&p.label)).is_some_and(|q| q.description == p.description)
            {
                continue;
            }
            let position = global(p.at);
            let same = resolved
                .and_then(|r| r.point(&p.label))
                .is_some_and(|q| (0..3).all(|k| (q.position[k] - position[k]).abs() < 1e-6));
            if same && s.point(&p.label).is_none() {
                continue;
            }
            // A new point of a typed structure: linked to the attach joint
            // chosen, its distance from it the offset; a linked point moved
            // stays on its joint, its offset following (decided
            // 2026-10-21).
            let was = resolved.and_then(|r| r.point(&p.label));
            let (joint, offset) = match (self.joints.get(&p.label), was) {
                (Some((j, at)), _) if s.structure_type.is_some() => (
                    Some(j.clone()),
                    [0, 1, 2].map(|k| {
                        let v = p.at[k] - at[k];
                        if v.abs() < ohl_structures::SAME_JOINT {
                            0.0
                        } else {
                            v
                        }
                    }),
                ),
                (_, Some(q)) if s.structure_type.is_some() && q.is_linked() => {
                    let m = ohl_line::links::moved(q, s.orientation_deg, position);
                    (m.joint, m.offset)
                }
                _ => (None, [0.0; 3]),
            };
            s.points.retain(|q| q.label != p.label);
            s.points.push(StructurePoint {
                description: p.description.clone(),
                label: p.label.clone(),
                position,
                joint,
                offset,
                unlinked: false,
            });
        }
        let (strings, wires) = &self.opened;
        let gone = |opened: &[String], now: &[&str], l: &str| {
            opened.iter().any(|o| o == l) && !now.contains(&l)
        };
        let now: Vec<&str> = self.strings.iter().map(|x| x.label.as_str()).collect();
        s.strings.retain(|x| !gone(strings, &now, &x.label));
        let now: Vec<&str> = self.wires.iter().map(|w| w.label.as_str()).collect();
        s.wires.retain(|w| !gone(wires, &now, &w.label));
        for w in &self.wires {
            let old = s.wires.iter().position(|v| v.label == w.label);
            let position = match old {
                Some(k) if still(&w.label) => s.wires[k].position,
                _ => global(w.at),
            };
            let new = WirePoint {
                description: w.description.clone(),
                label: w.label.clone(),
                position,
                set: w.set,
                weight: w.weight,
            };
            match old {
                Some(k) => s.wires[k] = new,
                None => s.wires.push(new),
            }
        }
        for x in &self.strings {
            let x = &*self.applied(x);
            let mut new = own_string(x, self.is_strain(x));
            match s.strings.iter_mut().find(|y| y.label == x.label) {
                Some(old) => {
                    // Where it hung: its length and angles to the last digit.
                    if (&old.top, &old.wire) == (&new.top, &new.wire)
                        && still(&new.top)
                        && still(&new.wire)
                    {
                        (new.length, new.angle_deg, new.direction_deg) =
                            (old.length, old.angle_deg, old.direction_deg);
                    }
                    *old = new;
                }
                None => s.strings.push(new),
            }
        }
        if s.structure_type.is_some() {
            let now: Vec<&str> = self
                .strings
                .iter()
                .map(|x| x.label.as_str())
                .chain(self.wires.iter().map(|w| w.label.as_str()))
                .collect();
            s.omit.retain(|l| !now.contains(&l.as_str()));
            s.omit_sets
                .retain(|set| !self.wires.iter().any(|w| w.set == Some(*set)));
            // Those taken away from the type's stay out.
            for l in strings.iter().chain(wires) {
                if !now.contains(&l.as_str()) && !s.omit.contains(l) {
                    s.omit.push(l.clone());
                }
            }
        }
    }

    /// Whether anything in the window is not as it was opened: Apply has
    /// something to write. (A type's strings left as they are stay the
    /// type's.)
    pub fn changed(&self, model: &Model) -> bool {
        let opened = (self.opened.1.first())
            .filter(|_| !self.new)
            .and_then(|w| Self::of_wire(model, &self.structure, w));
        !opened.is_some_and(|o| {
            o.opened == self.opened
                && o.points == self.points
                && o.wires == self.wires
                && o.strings.len() == self.strings.len()
                && (o.strings.iter().zip(&self.strings)).all(|(a, b)| *a == *self.applied(b))
        })
    }

    /// The command of a window without a change: the structure as stored.
    pub(super) fn as_stored(&self, stored: Option<&Line>) -> Result<(String, Command), String> {
        let s = stored
            .and_then(|l| l.structure(&self.structure))
            .ok_or_else(|| format!("no structure {}", self.structure))?;
        Ok((
            format!("{}: nothing changed", self.structure),
            Command::Put {
                kind: Kind::Structure,
                id: s.id.clone(),
                value: serde_json::to_value(s).map_err(|e| e.to_string())?,
                ord: None,
            },
        ))
    }

    pub(super) fn command(
        &self,
        stored: Option<&Line>,
        resolved: &Line,
        reset: bool,
    ) -> Result<(String, Command), String> {
        let mut s = stored
            .and_then(|l| l.structure(&self.structure))
            .ok_or_else(|| format!("no structure {}", self.structure))?
            .clone();
        if reset {
            let (strings, wires) = &self.opened;
            s.strings.retain(|x| !strings.contains(&x.label));
            s.wires.retain(|w| !wires.contains(&w.label));
            s.omit
                .retain(|l| !strings.contains(l) && !wires.contains(l));
            s.omit_sets.retain(|set| *set != self.set);
        } else {
            self.apply_to(&mut s, resolved.structure(&self.structure));
        }
        let what = if reset {
            format!("set {} of {} back to its type", self.set, self.structure)
        } else {
            format!(
                "{} the strings of set {} of {}",
                if self.new { "added" } else { "changed" },
                self.set,
                self.structure
            )
        };
        Ok((
            what,
            Command::Put {
                kind: Kind::Structure,
                id: s.id.clone(),
                value: serde_json::to_value(&s).map_err(|e| e.to_string())?,
                ord: None,
            },
        ))
    }
}

/// String `x` of structure `s` (both as resolved) as a row: its own values,
/// the stored line's; a type's string (or a project that cannot be edited):
/// as resolved, without what its library entry gives it.
fn string_row(model: &Model, s: &Structure, x: &InsulatorString) -> StringRow {
    let own = model
        .stored_line()
        .and_then(|l| l.structure(&s.id))
        .and_then(|s| s.string(&x.label))
        .cloned()
        .unwrap_or_else(|| {
            let legs = s.strings_to(&x.wire).count();
            entry_gives(model, &s.id, x.insulator.as_deref(), legs)
                .map_or_else(|| x.clone(), |g| g.taken_from(x))
        });
    StringRow {
        label: x.label.clone(),
        top: x.top.clone(),
        wire: x.wire.clone(),
        description: x.description.clone(),
        limits: own.limits(),
        strain: own.strain,
        post: crate::editors::PostRow {
            post: x.post,
            by_entry: x.post && !own.post,
            hinged: own.hinged,
            cantilever_load: own.cantilever_load,
            exit_angle_deg: own.exit_angle_deg,
            exit_direction_deg: own.exit_direction_deg,
            hinge_friction_nm: own.hinge_friction_nm,
            ice_diameter: own.ice_diameter,
            deflection: own.deflection,
        },
        insulator: own.insulator,
        weight: own.weight,
        compression: own.compression,
        wind_area: own.wind_area,
        stiffness: own.stiffness,
        ratings: own.ratings,
        shapes: own.shapes,
        given: None,
    }
}

/// What library entry `id` gives one of `legs` strings to a wire point of
/// `structure`: of the version its routes' library set holds.
fn entry_gives(model: &Model, structure: &str, id: Option<&str>, legs: usize) -> Option<Gives> {
    let (id, (_, library)) = (id?, model.types.as_ref()?);
    let sets = &model.line.route_libraries;
    let version = (!sets.is_empty())
        .then(|| {
            let k = (model.line).structure_library(structure, &model.routes_of().structures);
            sets.qualified(k, "insulators", id)
        })
        .flatten();
    library
        .get(version.unwrap_or(id))
        .map(|a| Gives::of(a, legs))
        .map(|g| Gives {
            id: id.to_owned(),
            ..g
        })
}

/// Row `x` as the structure's own string; `strain`: its clamp.
fn own_string(x: &StringRow, strain: bool) -> InsulatorString {
    let post = &x.post;
    // One by its library entry says so itself only where it has a value a
    // post alone has.
    let is_post = post.post
        && (!post.by_entry
            || post.hinged
            || post.cantilever_load.is_some()
            || post.exit_angle_deg.is_some()
            || post.exit_direction_deg.is_some()
            || post.hinge_friction_nm.is_some()
            || post.ice_diameter.is_some()
            || post.deflection.is_some());
    InsulatorString {
        description: x.description.clone(),
        label: x.label.clone(),
        top: x.top.clone(),
        wire: x.wire.clone(),
        insulator: x.insulator.clone(),
        weight: x.weight,
        compression: x.compression,
        wind_area: x.wind_area,
        stiffness: x.stiffness,
        // (A post entry overrules it.)
        strain: strain && !(is_post && post.by_entry),
        max_load: x.limits.max_load,
        max_swing_deg: x.limits.max_swing_deg,
        max_swing_across_deg: x.limits.max_swing_across_deg,
        max_swing_along_deg: x.limits.max_swing_along_deg,
        shapes: x.shapes.clone(),
        post: is_post,
        hinged: is_post && post.hinged,
        cantilever_load: post.cantilever_load.filter(|_| is_post),
        exit_angle_deg: post.exit_angle_deg.filter(|_| is_post),
        exit_direction_deg: post.exit_direction_deg.filter(|_| is_post),
        hinge_friction_nm: post.hinge_friction_nm.filter(|_| is_post && post.hinged),
        ratings: x.ratings,
        ice_diameter: post.ice_diameter.filter(|_| is_post && !post.hinged),
        deflection: post.deflection.filter(|_| is_post && !post.hinged),
        // From its wire point as placed here.
        length: 0.0,
        angle_deg: 0.0,
        direction_deg: 0.0,
    }
}

/// Returns true when "back to the type" is clicked.
pub(super) fn string_ui(ui: &mut egui::Ui, f: &mut StringForm, model: &Model) -> bool {
    // Directions in plan as the project counts them.
    let ahead = model.line.display.ahead_deg;
    let mut reset = false;
    if f.new {
        preset_ui(ui, f, model);
    }
    let structure = model.line.structure(&f.structure);
    // Points of the structure strings may hang from (with the new ones of
    // the form), and where each is (local).
    let on_structure: Vec<String> = structure
        .map(|s| s.points.iter().map(|p| p.label.clone()).collect())
        .unwrap_or_default();
    let new_points: Vec<usize> = (0..f.points.len())
        .filter(|&k| !on_structure.contains(&f.points[k].label))
        .collect();
    let point_names: Vec<String> = on_structure
        .iter()
        .cloned()
        .chain(new_points.iter().map(|&k| f.points[k].label.clone()))
        .collect();
    egui::ScrollArea::vertical()
        .max_height(460.0)
        .show(ui, |ui| {
            strings_ui(ui, f, model, &point_names, ahead);
            loose_wires_ui(ui, f);
            add_string_ui(ui, f, model, &point_names);
            new_points_ui(ui, f, model, &new_points);
        });
    if f.overrides_type {
        ui.label(
            egui::RichText::new("These strings are the structure's own, over its type's.").small(),
        );
        reset = ui.button("Back to the type's strings").clicked();
    }
    reset
}

/// A new string's set, and a shape to replace its strings with.
fn preset_ui(ui: &mut egui::Ui, f: &mut StringForm, model: &Model) {
    ui.horizontal(|ui| {
        ui.label("set");
        crate::style::field(ui, egui::DragValue::new(&mut f.set).range(1..=9999));
        ui.label("shape");
        let top = f
            .strings
            .first()
            .and_then(|x| f.points.iter().find(|p| p.label == x.top))
            .map_or([0.0, 0.0, 20.0], |p| p.at);
        let mut chosen = None;
        egui::ComboBox::from_id_salt("string-preset")
            .selected_text("replace with…")
            .show_ui(ui, |ui| {
                for p in Preset::ALL {
                    if p == Preset::POSTS[0] {
                        ui.separator();
                        ui.label(egui::RichText::new("post insulators").small().weak());
                    }
                    if ui.selectable_label(false, p.name()).clicked() {
                        chosen = Some(p);
                    }
                }
            });
        if let Some(p) = chosen {
            f.preset(p, top, model);
        }
    });
}

impl LibraryString {
    /// Whether a string of these values and no library label is given this
    /// entry ([`ohl_line::Line::catalogue_strings`], for an entry not a
    /// V's), within the steps it is looked for in, not less.
    pub fn is_found_by(
        &self,
        strain: bool,
        length: f64,
        weight: f64,
        wind_area: f64,
        stiffness: Option<f64>,
    ) -> bool {
        let near = |a: f64, b: f64, step: f64| (a - b).abs() < step;
        strain == self.strain
            && near(length, self.length, 1e-3)
            && near(weight, self.weight, 0.1)
            && near(wind_area, self.wind_area, 1e-4)
            && stiffness.is_none_or(|s| near(s, self.stiffness, 1.0))
    }

    /// What a string takes from assembly `a` (a V's: each leg's half).
    pub fn of(a: &ohl_structures::InsulatorAssembly) -> Self {
        use ohl_structures::AssemblyKind as K;
        let share = if a.kind == K::VString { 0.5 } else { 1.0 };
        Self {
            id: a.id.clone(),
            length: a.length.si(),
            weight: a.weight.si() * share,
            wind_area: a.wind_area.si() * share,
            stiffness: a.axial_stiffness.si(),
            strain: a.kind == K::Strain,
        }
    }
}

impl StringRow {
    /// What an entry given or taken off changed of the string, `own`.
    ///
    /// Every field named: a new one is shown in the window or kept with the
    /// row, and does not build until that is decided.
    fn take(&mut self, own: InsulatorString) {
        self.limits = own.limits();
        let InsulatorString {
            // The window's own, not the entry's.
            description: _,
            label: _,
            top: _,
            wire: _,
            length: _,
            angle_deg: _,
            direction_deg: _,
            hinged: _,
            hinge_friction_nm: _,
            exit_angle_deg: _,
            exit_direction_deg: _,
            // From the wire point's clamp in the window.
            strain: _,
            // In `limits`.
            max_load: _,
            max_swing_deg: _,
            max_swing_across_deg: _,
            max_swing_along_deg: _,
            insulator,
            weight,
            wind_area,
            stiffness,
            compression,
            post,
            cantilever_load,
            ice_diameter,
            deflection,
            ratings,
            shapes,
        } = own;
        self.insulator = insulator;
        (self.weight, self.wind_area, self.stiffness) = (weight, wind_area, stiffness);
        self.compression = compression;
        self.ratings = ratings;
        self.shapes = shapes;
        (self.post.post, self.post.by_entry) = (post, false);
        self.post.cantilever_load = cantilever_load;
        self.post.ice_diameter = ice_diameter;
        self.post.deflection = deflection;
    }

    /// No limits on its swing.
    fn no_swing(&mut self) {
        self.limits.max_swing_deg = None;
        self.limits.max_swing_across_deg = None;
        self.limits.max_swing_along_deg = None;
    }

    /// The library label taken off with "(given here)" is put back: what it
    /// gave is the entry's again, a value changed since stays.
    fn take_back(&mut self) {
        /// `now` as it was `before`, unless changed from `after`.
        fn back<T: Clone + PartialEq>(now: &mut T, before: &T, after: &T) {
            if now == after {
                now.clone_from(before);
            }
        }
        let Some(g) = self.given.take() else {
            return;
        };
        let (b, a) = (&g.before, &g.after);
        self.insulator.clone_from(&b.insulator);
        back(&mut self.weight, &b.weight, &a.weight);
        back(&mut self.wind_area, &b.wind_area, &a.wind_area);
        back(&mut self.stiffness, &b.stiffness, &a.stiffness);
        back(&mut self.compression, &b.compression, &a.compression);
        back(&mut self.ratings, &b.ratings, &a.ratings);
        back(&mut self.shapes, &b.shapes, &a.shapes);
        back(&mut self.strain, &b.strain, &a.strain);
        let (now, b_, a_) = (&mut self.limits, &b.limits, &a.limits);
        back(&mut now.max_load, &b_.max_load, &a_.max_load);
        back(&mut now.max_swing_deg, &b_.max_swing_deg, &a_.max_swing_deg);
        back(
            &mut now.max_swing_across_deg,
            &b_.max_swing_across_deg,
            &a_.max_swing_across_deg,
        );
        back(
            &mut now.max_swing_along_deg,
            &b_.max_swing_along_deg,
            &a_.max_swing_along_deg,
        );
        let (now, b_, a_) = (&mut self.post, &b.post, &a.post);
        back(&mut now.post, &b_.post, &a_.post);
        back(&mut now.by_entry, &b_.by_entry, &a_.by_entry);
        back(
            &mut now.cantilever_load,
            &b_.cantilever_load,
            &a_.cantilever_load,
        );
        back(&mut now.ice_diameter, &b_.ice_diameter, &a_.ice_diameter);
        back(&mut now.deflection, &b_.deflection, &a_.deflection);
    }
}

/// An entry of the string library as a string may take it: its name,
/// whether it is a V's leg, what the string takes.
type LibraryChoice = (String, bool, LibraryString);

/// The string library's entries ([`LibraryChoice`]).
fn library_strings(model: &Model) -> Vec<LibraryChoice> {
    model
        .types
        .as_ref()
        .map(|(_, lib)| {
            lib.iter()
                .map(|a| {
                    use ohl_structures::AssemblyKind as K;
                    (a.name.clone(), a.kind == K::VString, LibraryString::of(a))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What the parts of a string's row share: which string it is, whether
/// it makes its wire point, its length, the strings' tops, the points and
/// the wire points it may hang from, the wire points it may end at, what its
/// library entry gives it, the library's entries, the names its wire point
/// may not take, the project's direction ahead.
#[derive(Clone, Copy)]
struct Row<'a> {
    k: usize,
    owns: bool,
    length: &'a Option<f64>,
    tops: &'a [Option<[f64; 3]>],
    point_names: &'a [String],
    others: &'a [String],
    ends: &'a [String],
    gives: Option<&'a Gives>,
    library: &'a [LibraryChoice],
    names: &'a [String],
    ahead: f64,
}

/// What a string's row asks for, done once the row is drawn.
#[derive(Default)]
struct RowAsks {
    /// Ends at another wire point (none: one of its own, made).
    ends_at: Option<Option<String>>,
    /// Hung from another point.
    retop: Option<String>,
    /// A length typed (kept: what it moves follows) or, for a string
    /// making its wire point alone, angles typed (its wire point there,
    /// what hangs below along).
    want_len: Option<f64>,
    want_at: Option<[f64; 3]>,
    /// An entry of the library chosen.
    pick: Option<usize>,
    /// "(given here)" chosen: no entry, its values its own.
    given_here: bool,
    /// A wire point renamed: (old, new) for its strings.
    rename: Option<(String, String)>,
}

/// The strings: a row each, and what the rows ask for done.
fn strings_ui(
    ui: &mut egui::Ui,
    f: &mut StringForm,
    model: &Model,
    point_names: &[String],
    ahead: f64,
) {
    crate::tool_ui::heading(ui, "Strings", super::STRING_HELP);
    // (name, a V's leg, what the string takes).
    let library = library_strings(model);
    let tops: Vec<Option<[f64; 3]>> = f
        .strings
        .iter()
        .map(|x| {
            f.points
                .iter()
                .find(|p| p.label == x.top)
                .map(|p| p.at)
                .or_else(|| f.wires.iter().find(|w| w.label == x.top).map(|w| w.at))
        })
        .collect();
    let lengths: Vec<Option<f64>> = f.strings.iter().map(|x| f.length(x)).collect();
    // The string that makes each wire point: the first to it.
    let owner = |f: &StringForm, wire: &str| f.strings.iter().position(|x| x.wire == wire);
    let mut remove = None;
    for (k, length) in lengths.iter().enumerate() {
        let owns = owner(f, &f.strings[k].wire) == Some(k);
        let others: Vec<String> = f.top_choices(model, k);
        let ends = f.end_choices(model, k);
        // Names its wire point may not take (its own current one
        // aside).
        let wire_now = f.strings[k].wire.clone();
        let structure = model.line.structure(&f.structure);
        let names: Vec<String> = f
            .points
            .iter()
            .map(|p| p.label.clone())
            .chain(f.wires.iter().map(|w| w.label.clone()))
            .chain(f.strings.iter().map(|x| x.label.clone()))
            .chain(structure.into_iter().flat_map(|s| {
                s.points
                    .iter()
                    .map(|p| p.label.clone())
                    .chain(s.wires.iter().map(|w| w.label.clone()))
                    .chain(s.strings.iter().map(|x| x.label.clone()))
            }))
            .filter(|l| *l != wire_now)
            .collect();
        let x = &f.strings[k];
        let legs = f.strings.iter().filter(|y| y.wire == x.wire).count();
        let gives = entry_gives(model, &f.structure, x.insulator.as_deref(), legs);
        let cx = Row {
            k,
            owns,
            length,
            tops: &tops,
            point_names,
            others: &others,
            ends: &ends,
            gives: gives.as_ref(),
            library: &library,
            names: &names,
            ahead,
        };
        let mut asks = RowAsks::default();
        egui::Frame::group(ui.style())
            .show(ui, |ui| string_row_ui(ui, f, &cx, &mut asks, &mut remove));
        apply_asks(f, model, &cx, asks, &lengths);
    }
    if let Some(k) = remove {
        f.strings.remove(k);
        f.drop_unused_wires();
    }
    if let Some(note) = &f.note {
        crate::menu::error_label(ui, egui::RichText::new(note).small());
    }
}

/// A string's row: its name and library entry, where it hangs and ends,
/// its loads and limits, a V's leg's length, the wire point it makes.
fn string_row_ui(
    ui: &mut egui::Ui,
    f: &mut StringForm,
    cx: &Row<'_>,
    asks: &mut RowAsks,
    remove: &mut Option<usize>,
) {
    let Row {
        k,
        owns,
        tops,
        ahead,
        gives,
        ..
    } = *cx;
    let x = &mut f.strings[k];
    string_head_ui(ui, x, cx, asks, remove);
    string_ends_ui(ui, x, cx, asks);
    string_loads_ui(ui, x, gives);
    post_ui(ui, x, gives);
    // A V's leg (strings meeting at one wire point): its
    // length only; where the legs meet follows from both.
    let legs = f
        .strings
        .iter()
        .filter(|y| y.wire == f.strings[k].wire)
        .count();
    leg_length_ui(ui, f, cx, legs, asks);
    // The wire point it makes.
    if owns
        && let Some(top) = tops[k]
        && let Some(w) = f.wires.iter_mut().find(|w| w.label == f.strings[k].wire)
    {
        wire_place_ui(ui, w, top, legs, ahead, asks);
        wire_name_ui(ui, w, cx, f.set, asks);
        ui.horizontal(|ui| {
            ui.label("wire point description");
            ui.add(
                egui::TextEdit::singleline(&mut w.description)
                    .desired_width(220.0)
                    .hint_text("what it is (free text)"),
            );
        });
    }
}

/// A string's name, length and remove button, its library entry, its
/// description.
fn string_head_ui(
    ui: &mut egui::Ui,
    x: &mut StringRow,
    cx: &Row<'_>,
    asks: &mut RowAsks,
    remove: &mut Option<usize>,
) {
    let Row {
        k, length, library, ..
    } = *cx;
    ui.horizontal(|ui| {
        ui.label("string");
        ui.add(egui::TextEdit::singleline(&mut x.label).desired_width(110.0));
        match length {
            Some(l) => ui.label(format!("{l:.3} m long")),
            None => ui.label("—"),
        };
        if ui
            .small_button("×")
            .on_hover_text("Take this string away, with the wire point it makes")
            .clicked()
        {
            *remove = Some(k);
        }
    });
    if !library.is_empty() {
        ui.horizontal(|ui| {
                            ui.label("library label");
                            let rows = crate::object_list::Rows::plain(library.iter().map(|a| {
                                let text = format!(
                                    "{} — {}, {:.2} m, {:.0} N{}",
                                    a.2.id,
                                    a.0,
                                    a.2.length,
                                    a.2.weight,
                                    if a.2.strain { ", tension" } else if a.1 { ", one of two strings" } else { "" }
                                );
                                (a.2.id.clone(), text)
                            }));
                            let how = crate::object_list::Choose {
                                current: Some(x.insulator.as_deref().unwrap_or("")),
                                first: &[("", "(given here)")],
                                ..Default::default()
                            };
                            let text = x.insulator.clone().unwrap_or_else(|| "(given here)".into());
                            let (picked, button) =
                                crate::object_list::combo(ui, ("string-library", k), &rows, text, None, how);
                            match picked.as_deref() {
                                Some("") => asks.given_here = true,
                                Some(id) => asks.pick = library.iter().position(|a| a.2.id == id),
                                None => {}
                            }
                            button
                                .on_hover_text(
                                    "Its entry among the insulator assemblies (Project › Structures › Insulator assemblies table): its \
                                     length, weight, wind area and stiffness are taken (shown dimmed: \
                                     they stay the entry's); a tension assembly makes a dead end. Given here: all it gave stays, as this \
                                     string's own values to change; a label is given when applied",
                                );
                        });
    }
    ui.horizontal(|ui| {
        ui.label("description");
        ui.add(
            egui::TextEdit::singleline(&mut x.description)
                .desired_width(260.0)
                .hint_text("what it is (free text)"),
        );
    });
}

/// What a string hangs from and where it ends.
fn string_ends_ui(ui: &mut egui::Ui, x: &mut StringRow, cx: &Row<'_>, asks: &mut RowAsks) {
    let Row {
        k,
        owns,
        point_names,
        others,
        ends,
        ..
    } = *cx;
    ui.horizontal(|ui| {
                        if x.post.post {
                            crate::tool_ui::label(ui, "stands on", "The point of the structure its base stands on (earthed)");
                        } else {
                            crate::tool_ui::label(ui, "hangs from", "The point of the structure it is attached to");
                        }
                        egui::ComboBox::from_id_salt(("string-top", k))
                            .selected_text(&x.top)
                            .height(300.0)
                            .show_ui(ui, |ui| {
                                ui.label(egui::RichText::new("points of the structure").small().weak());
                                for t in point_names {
                                    if ui.selectable_label(x.top == *t, t).clicked() && x.top != *t {
                                        asks.retop = Some(t.clone());
                                    }
                                }
                                ui.separator();
                                ui.label(
                                    egui::RichText::new(
                                        "the bottom of another string (with or without a set)",
                                    )
                                    .small()
                                    .weak(),
                                );
                                for w in others {
                                    if ui.selectable_label(x.top == *w, w).clicked() && x.top != *w {
                                        asks.retop = Some(w.clone());
                                    }
                                }
                            });
                        crate::tool_ui::label(ui, "ends at", "Its own wire point (made by it), or another wire point of the structure: \
                             where a string ends already, two strings end at one wire point (both keep their lengths); \
                             strings chain (a string below two)",
                        );
                        let shown = if owns {
                            format!("its own wire point ({})", x.wire)
                        } else {
                            format!("{}'s wire point", x.wire)
                        };
                        egui::ComboBox::from_id_salt(("string-ends", k))
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(owns, "its own wire point").clicked() && !owns {
                                    asks.ends_at = Some(None);
                                }
                                for w in ends {
                                    if ui.selectable_label(false, format!("the wire point {w}")).clicked() {
                                        asks.ends_at = Some(Some(w.clone()));
                                    }
                                }
                            });
                    });
}

/// A string's weight, wind area, compression and limits; a post's: its
/// weight, wind area and its ratings along it (compression, tension) —
/// no swing (2026-11-14).
fn string_loads_ui(ui: &mut egui::Ui, x: &mut StringRow, gives: Option<&Gives>) {
    let entrys = |v: fn(&Gives) -> f64| gives.map(|g| (g.id.as_str(), v(g)));
    let rating = |v: fn(&Gives) -> Option<f64>| gives.map_or(("", None), |g| (g.id.as_str(), v(g)));
    if x.post.post {
        ui.horizontal(|ui| {
            ui.label("weight");
            value_or_entrys(
                ui,
                &mut x.weight,
                entrys(|g| g.weight),
                1.0,
                " N",
                "Its own weight: at its middle (a fixed post), half at each end (a hinged one)",
            );
            ui.label("wind area");
            value_or_entrys(
                ui,
                &mut x.wind_area,
                entrys(|g| g.wind_area),
                0.01,
                " m²",
                "Area the wind blows on",
            );
        });
        ui.horizontal(|ui| {
            ui.label("ratings along it").on_hover_text(
                "Compared with its load by Checks › String checks; unticked: not given (its \
                 library post's, if it names one)",
            );
            crate::editors::optional_value(
                ui,
                "compression",
                &mut x.compression,
                20_000.0,
                rating(|g| g.compression),
                false,
                "The compression along it it is rated for. A hinged post beyond it is flagged \
                 in the solve too",
            );
            crate::editors::optional_value(
                ui,
                "tension",
                &mut x.limits.max_load,
                20_000.0,
                rating(|g| g.limits.max_load),
                false,
                "The tension along it it is rated for",
            );
        });
        crate::editors::ratings_ui(ui, &mut x.ratings);
        return;
    }
    ui.horizontal(|ui| {
        ui.label("weight");
        value_or_entrys(
            ui,
            &mut x.weight,
            entrys(|g| g.weight),
            1.0,
            " N",
            "Its own weight, half at each end",
        );
        ui.label("wind area");
        value_or_entrys(
            ui,
            &mut x.wind_area,
            entrys(|g| g.wind_area),
            0.01,
            " m²",
            "Area the wind blows on, half at each end",
        );
        let mut both = x.compression.is_some();
        if ui
            .checkbox(&mut both, "may push, up to")
            .on_hover_text(
                "It acts both ways (e.g. one of two strings to a wire point, designed to push); \
                 beyond this it is flagged. Unticked: tension only, slack when pushed",
            )
            .changed()
        {
            x.compression = both.then_some(1000.0);
        }
        if let Some(c) = &mut x.compression {
            value(ui, c, 10.0, " N");
            *c = c.max(0.0);
        }
    });
    limits_ui(ui, &mut x.limits, gives);
    crate::editors::ratings_ui(ui, &mut x.ratings);
}

/// A string as a post insulator (2026-11-14): standing on the point it
/// starts from, holding its wire point; hinged (braced), its rating across
/// it, its clamp's fixed exit direction.
fn post_ui(ui: &mut egui::Ui, x: &mut StringRow, gives: Option<&Gives>) {
    // What the other kind has goes as the tick is changed, not as the window
    // is drawn: nothing changes by opening it.
    let by_entry = gives.filter(|g| g.post);
    ui.horizontal(|ui| {
        let tick = egui::Checkbox::new(&mut x.post.post, "post insulator");
        let r = ui
            .add_enabled(by_entry.is_none(), tick)
            .on_hover_text(
                "It stands on the point it starts from (its base, earthed) and holds its wire \
                 point at its other end: rigidly (fixed), or turning about its base and held by \
                 a brace (hinged). Not a tension string. Its load goes to its base with the \
                 moment of its length; its ratings are checked in Checks › String checks.",
            )
            .on_disabled_hover_text(by_entry.map_or(String::new(), |g| {
                format!(
                    "Library entry {} is a post insulator: another entry makes it a string",
                    g.id
                )
            }));
        if r.changed() {
            if x.post.post {
                x.no_swing();
            } else {
                x.post = crate::editors::PostRow::default();
            }
        }
        if x.post.post
            && ui
                .checkbox(&mut x.post.hinged, "hinged base (braced)")
                .on_hover_text(
                    "A braced line post: it turns about its base and only pushes or pulls; another \
                 string at its wire point (its brace) must hold it",
                )
                .changed()
        {
            x.post.ice_diameter = None;
            x.post.deflection = None;
            x.post.hinge_friction_nm = None;
        }
    });
    let p = &mut x.post;
    if !p.post {
        return;
    }
    if p.hinged {
        // Decided 2026-11-15: frictionless by default, a friction moment
        // when needed.
        ui.horizontal(|ui| {
            let mut friction = p.hinge_friction_nm.is_some();
            if ui
                .checkbox(&mut friction, "hinge friction")
                .on_hover_text(HINGE_FRICTION_HELP)
                .changed()
            {
                p.hinge_friction_nm = friction.then_some(100.0);
            }
            if let Some(f) = &mut p.hinge_friction_nm {
                value(ui, f, 10.0, " N·m");
                *f = f.max(0.0);
            }
        });
    }
    ui.horizontal(|ui| {
        let mut rated = p.cantilever_load.is_some();
        if ui
            .checkbox(&mut rated, "cantilever rating")
            .on_hover_text(
                "The load across it at its top it is rated for (its data sheet); compared with \
                 its bending moment at its base over its length. Unticked: not checked (its \
                 library post's, if it names one)",
            )
            .changed()
        {
            let entrys = gives.and_then(|g| g.cantilever_load);
            p.cantilever_load = rated.then_some(entrys.unwrap_or(8000.0));
        }
        if let Some(c) = &mut p.cantilever_load {
            value(ui, c, 100.0, " N");
            *c = c.max(1.0);
        } else if let Some((g, c)) = gives.and_then(|g| Some((g, g.cantilever_load?))) {
            entrys_label(ui, &g.id, format!("{c} N"));
        }
    });
    if !p.hinged {
        ice_diameter_ui(ui, &mut p.ice_diameter, gives);
        deflection_ui(ui, &mut p.deflection, gives);
    }
    ui.horizontal(|ui| {
        let mut exit = p.exit_angle_deg.is_some();
        if ui
            .checkbox(&mut exit, "jumper exit angle")
            .on_hover_text(
                "The angle from the horizontal at which its clamp holds a jumper ending here \
                 (negative: down), fixed to the structure. Unticked: level",
            )
            .changed()
        {
            p.exit_angle_deg = exit.then_some(0.0);
        }
        if let Some(a) = &mut p.exit_angle_deg {
            value(ui, a, 1.0, "°");
            *a = a.clamp(-90.0, 90.0);
        }
        let mut dir = p.exit_direction_deg.is_some();
        if ui
            .checkbox(&mut dir, "in plan")
            .on_hover_text(
                "Its direction in plan, in the structure's axes (0 ahead along the line, 90 to \
                 the right). It also holds the clamp of a jumper passing through in that line, and \
                 the jumper's moment on it goes to the post's base. Unticked: towards the \
                 jumper's other end, and a clamp a jumper passes through turns freely",
            )
            .changed()
        {
            p.exit_direction_deg = dir.then_some(0.0);
        }
        if let Some(d) = &mut p.exit_direction_deg {
            value(ui, d, 1.0, "°");
            *d = d.rem_euclid(360.0);
        }
    });
}

/// A fixed post's ice diameter, shown in millimetres (2026-12-26).
fn ice_diameter_ui(ui: &mut egui::Ui, diameter: &mut Option<f64>, gives: Option<&Gives>) {
    let entrys = gives.and_then(|g| Some((g, g.ice_diameter?)));
    ui.horizontal(|ui| {
        let mut given = diameter.is_some();
        if ui
            .checkbox(&mut given, "ice diameter")
            .on_hover_text(ICE_DIAMETER_HELP)
            .changed()
        {
            *diameter = given.then_some(entrys.map_or(0.2, |(_, d)| d));
        }
        if let Some(d) = diameter {
            let mut mm = *d * 1000.0;
            if value(ui, &mut mm, 1.0, " mm")
                .on_hover_text(ICE_DIAMETER_HELP)
                .changed()
            {
                let largest = 1000.0 * ohl_structures::insulators::LARGEST_ICE_DIAMETER;
                *d = mm.clamp(1.0, largest) / 1000.0;
            }
        } else if let Some((g, d)) = entrys {
            entrys_label(ui, &g.id, format!("{} mm", (d * 1e6).round() / 1000.0));
        }
    });
}

/// What a fixed post's ice diameter does (the form's hover; OHL-Structure
/// says the same in its post columns).
pub const ICE_DIAMETER_HELP: &str = "The diameter over its sheds, from its data sheet, for the ice \
     on the post itself. Ticked: in a weather case with ice the post is a cylinder of this \
     diameter with the case's ice round it, the gaps between the sheds full of ice; the ice's \
     weight and the wind on the iced width go to its base. Unticked: its library post's; where \
     that gives none either, no ice on the post (NOT ON THE SAFE SIDE in the cases with ice: the \
     post and the structure can carry more than computed; give the diameter).";

/// A fixed post's deflection: how far (mm) under which load (kN)
/// (2026-12-28).
fn deflection_ui(
    ui: &mut egui::Ui,
    deflection: &mut Option<PostDeflection>,
    gives: Option<&Gives>,
) {
    let entrys = gives.and_then(|g| Some((g, g.deflection?)));
    ui.horizontal(|ui| {
        let mut given = deflection.is_some();
        if ui
            .checkbox(&mut given, "deflection")
            .on_hover_text(DEFLECTION_HELP)
            .changed()
        {
            // (No value to start from but the entry's: 0 is refused until the
            // data sheet's is typed.)
            let start = PostDeflection {
                by: 0.0,
                under: 1000.0,
            };
            *deflection = given.then_some(entrys.map_or(start, |(_, d)| d));
        }
        if let Some(d) = deflection {
            let largest = ohl_structures::insulators::LARGEST_DEFLECTION;
            let mut mm = d.by * 1000.0;
            if value(ui, &mut mm, 1.0, " mm")
                .on_hover_text(DEFLECTION_HELP)
                .changed()
            {
                d.by = (mm / 1000.0).clamp(0.0, largest);
            }
            ui.label("under");
            let mut kn = d.under / 1000.0;
            if value(ui, &mut kn, 0.1, " kN")
                .on_hover_text(DEFLECTION_HELP)
                .changed()
            {
                d.under = kn.max(0.001) * 1000.0;
            }
        } else if let Some((g, d)) = entrys {
            entrys_label(
                ui,
                &g.id,
                format!(
                    "{} mm under {} kN",
                    (d.by * 1e6).round() / 1000.0,
                    d.under / 1000.0
                ),
            );
        }
    });
}

/// What a fixed post's deflection does (the form's hover).
pub const DEFLECTION_HELP: &str = "How far its top moves across it under a load there, from its data \
     sheet: both values. Ticked: its top gives way as a spring, the wire or jumper on it with it; its \
     ratings and the loads at its base take the larger of that and of a rigid post. Lines with such \
     a post are solved twice for those. Unticked: its library post's; where that gives none \
     either, the post is rigid (the wire at its top can be that far from where it is computed: NOT \
     ON THE SAFE SIDE for clearances there; give the deflection).";

/// What a hinged post's hinge friction does (the form's hover; OHL-Structure
/// says the same in its post columns).
pub const HINGE_FRICTION_HELP: &str = "The moment its hinge holds before the post turns, N·m. \
     Unticked: frictionless (the default) — the post turns freely about the line through its \
     base and its brace's until the wires (or a jumper) balance it, and the pylon takes no \
     longitudinal load from the hinge (NOT ON THE SAFE SIDE for the pylon if the real hinge \
     sticks: its longitudinal load is then larger; tick and give the friction to take it). Ticked: the hinge holds the post where it is given while the moment needed is at \
     most this (stick), else the post turns until that moment is reached (slip); the moment goes \
     into the structure at the post's base, so the pylon's longitudinal load includes the hinge's \
     friction up to this value. Each solve starts from the post as given.";

/// A V's leg (one of `legs` strings meeting at one wire point): its
/// length.
fn leg_length_ui(ui: &mut egui::Ui, f: &StringForm, cx: &Row<'_>, legs: usize, asks: &mut RowAsks) {
    let Row {
        k,
        length,
        tops,
        ahead,
        ..
    } = *cx;
    if legs > 1
        && let (Some(top), Some(length)) = (tops[k], *length)
    {
        let mut len = length;
        ui.horizontal(|ui| {
            ui.label("length");
            if ui
                .add(
                    egui::DragValue::new(&mut len)
                        .range(0.01..=50.0)
                        .speed(0.01)
                        .max_decimals(3)
                        .suffix(" m"),
                )
                .on_hover_text(
                    "Its length: the other leg keeps its own; the point where they meet \
                                     moves (and what hangs below it along)",
                )
                .changed()
            {
                asks.want_len = Some(len);
            }
            if let Some(w) = f.wires.iter().find(|w| w.label == f.strings[k].wire) {
                let (down, dir, _) = polar(top, w.at);
                ui.label(
                    egui::RichText::new(format!(
                        "down/up {down:.1}°, direction {:.1}° (from where the legs meet)",
                        (dir + ahead).rem_euclid(360.0)
                    ))
                    .small()
                    .weak(),
                );
            }
        });
    }
}

/// Where a string puts the wire point it makes: its angles and length
/// from its top.
fn wire_place_ui(
    ui: &mut egui::Ui,
    w: &WireRow,
    top: [f64; 3],
    legs: usize,
    ahead: f64,
    asks: &mut RowAsks,
) {
    // Shown in the project's convention (ahead at its
    // angle, clockwise seen from above).
    let (mut down, dir, mut len) = polar(top, w.at);
    let mut dir = (dir + ahead).rem_euclid(360.0);
    let mut changed = false;
    // A V's tip: from its legs' lengths (above).
    if legs == 1 {
        ui.horizontal(|ui| {
            ui.label("down/up");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut down)
                        .range(0.0..=180.0)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix("°"),
                )
                .on_hover_text("Angle from straight down: 0° down, 90° level, 180° straight up")
                .changed();
            ui.label("direction");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut dir)
                        .range(0.0..=360.0)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix("°"),
                )
                .on_hover_text(format!(
                    "Direction in plan, clockwise seen from above: ahead along the line {:.0}°, \
                                         to the right {:.0}°, back {:.0}°, to the left {:.0}° \
                                         (Project › Structures › Angles around structures)",
                    ahead,
                    (ahead + 90.0) % 360.0,
                    (ahead + 180.0) % 360.0,
                    (ahead + 270.0) % 360.0
                ))
                .changed();
            ui.label("length");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut len)
                        .range(0.01..=50.0)
                        .speed(0.01)
                        .max_decimals(3)
                        .suffix(" m"),
                )
                .on_hover_text("Its length: from its top to its wire point")
                .changed();
        });
    }
    if changed {
        asks.want_at = Some(from_polar(
            top,
            down,
            (dir - ahead).rem_euclid(360.0),
            len.max(0.01),
        ));
    }
}

/// The wire point a string makes: its name, set, clamp and
/// counterweight (`form_set`: the set the form proposes).
fn wire_name_ui(
    ui: &mut egui::Ui,
    w: &mut WireRow,
    cx: &Row<'_>,
    form_set: u32,
    asks: &mut RowAsks,
) {
    let Row { k, names, .. } = *cx;
    let clash = |text: &str, own: &str| text != own && names.iter().any(|l| l == text);
    ui.horizontal(|ui| {
        ui.label("wire point");
        // Typed into a copy: its strings follow each
        // valid name; one taken or empty waits (shown
        // red) and is dropped when the field is left.
        let id = ui.id().with(("wire-label", k));
        let (own, mut text) = ui
            .data_mut(|d| d.get_temp::<(String, String)>(id))
            .unwrap_or_else(|| (w.label.clone(), w.label.clone()));
        let bad = if text.trim().is_empty() {
            Some("give it a name")
        } else if clash(&text, &own) {
            Some("taken: another point, wire point or string has this name")
        } else {
            None
        };
        let mut edit = egui::TextEdit::singleline(&mut text).desired_width(90.0);
        if bad.is_some() {
            edit = edit.text_color(ui.visuals().error_fg_color);
        }
        let r = ui.add(edit);
        if let Some(why) = bad {
            r.clone().on_hover_text(why);
        }
        if r.changed() {
            let ok = !text.trim().is_empty() && !clash(&text, &own);
            if ok && text != w.label {
                asks.rename = Some((w.label.clone(), text.clone()));
                w.label = text.clone();
            }
            ui.data_mut(|d| d.insert_temp(id, (own, text)));
        } else if !r.has_focus() {
            ui.data_mut(|d| d.remove::<(String, String)>(id));
        }
        let mut has = w.set.is_some();
        if ui
            .checkbox(&mut has, "set")
            .on_hover_text(
                "A wire is clamped here: sections and jumpers end on its set number. \
                                     Without: other strings may hang from it",
            )
            .changed()
        {
            w.set = has.then_some(form_set.max(1));
        }
        if let Some(set) = &mut w.set {
            crate::style::field(ui, egui::DragValue::new(set).range(1..=9999));
            ui.label("clamp");
            egui::ComboBox::from_id_salt(("wire-dead-end", k))
                .selected_text(if w.dead_end { "strain" } else { "suspension" })
                .width(90.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut w.dead_end, false, "suspension");
                    ui.selectable_value(&mut w.dead_end, true, "strain");
                })
                .response
                .on_hover_text(
                    "Suspension: the wire runs through, its strings hang. Strain: \
                                         a dead end, its strings are tension strings lined up with \
                                         their conductor",
                );
        }
        ui.label("counterweight");
        value(ui, &mut w.weight, 10.0, " N")
            .on_hover_text("A weight hanging at the clamp (0: none)");
        w.weight = w.weight.max(0.0);
    });
}

/// What a string's row asked for, done: its wire point renamed, the
/// library's values taken, hung elsewhere, its length or place set, ended
/// at another wire point or at one of its own.
fn apply_asks(
    f: &mut StringForm,
    model: &Model,
    cx: &Row<'_>,
    asks: RowAsks,
    lengths: &[Option<f64>],
) {
    let Row {
        k, tops, library, ..
    } = *cx;
    let RowAsks {
        ends_at,
        retop,
        want_len,
        want_at,
        pick,
        given_here,
        rename,
    } = asks;
    // Its strings follow a wire point renamed.
    if let Some((old, new)) = rename {
        for x in &mut f.strings {
            if x.wire == old {
                x.wire.clone_from(&new);
            }
            if x.top == old {
                x.top.clone_from(&new);
            }
        }
    }
    // The library's values (and the wire point at its length).
    if let Some(n) = pick {
        if let Some((_, entries)) = model.types.as_ref() {
            f.take_from_library(k, entries, &library[n].2.id);
        }
        f.note = None;
    }
    if given_here {
        f.note = f.give_here(model, k).err();
    }
    // Hung from another point: its length kept.
    if let Some(top) = retop {
        f.note = f.hang_from(model, k, &top).err();
    }
    if let Some(len) = want_len {
        f.note = f.set_length(k, len).err();
    }
    if let Some(at) = want_at {
        let wire = f.strings[k].wire.clone();
        f.place_wire(&wire, at);
        f.note = None;
    }
    match ends_at {
        Some(Some(w)) => {
            f.note = f.end_at(model, k, &w).err();
        }
        Some(None) => {
            let label = f.free_label(model, "W");
            let top = tops[k].unwrap_or([0.0, 0.0, 20.0]);
            f.wires.push(WireRow {
                description: Default::default(),
                label: label.clone(),
                at: from_polar(top, 0.0, 0.0, lengths[k].unwrap_or(3.0)),
                set: None,
                weight: 0.0,
                dead_end: false,
                dead_end_was: false,
            });
            f.strings[k].wire = label;
        }
        None => {}
    }
}

/// The wire points no string reaches: clamped straight to the structure.
fn loose_wires_ui(ui: &mut egui::Ui, f: &mut StringForm) {
    // Wire points no string reaches: the wire clamped straight to
    // the structure.
    for w in f.wires.iter_mut() {
        if f.strings.iter().any(|x| x.wire == w.label) {
            continue;
        }
        ui.horizontal(|ui| {
            ui.label(format!(
                "wire point {} — clamped straight to the structure",
                w.label
            ));
            for (i, name) in ["across", "along", "up"].iter().enumerate() {
                ui.label(*name);
                value(ui, &mut w.at[i], 0.05, " m");
            }
        });
    }
}

/// "+ string": another string with its own wire point.
fn add_string_ui(ui: &mut egui::Ui, f: &mut StringForm, model: &Model, point_names: &[String]) {
    if ui
        .small_button("+ string")
        .on_hover_text("Another string with its own wire point, 3 m straight down (to set)")
        .clicked()
        && let Some(top) = point_names.first().cloned()
    {
        let label = f.free_label(model, "S");
        let wire = f.free_label(model, "W");
        let at = f
            .points
            .iter()
            .find(|p| p.label == top)
            .map_or([0.0, 0.0, 20.0], |p| p.at);
        f.wires.push(WireRow {
            description: Default::default(),
            label: wire.clone(),
            at: from_polar(at, 0.0, 0.0, 3.0),
            set: None,
            weight: 0.0,
            dead_end: false,
            dead_end_was: false,
        });
        f.strings.push(StringRow {
            label,
            top,
            wire,
            ..Default::default()
        });
    }
}

/// The new points on the structure: a row each, "+ point".
fn new_points_ui(ui: &mut egui::Ui, f: &mut StringForm, model: &Model, new_points: &[usize]) {
    ui.separator();
    crate::tool_ui::heading(
        ui,
        "New points on the structure",
        "A string hangs from a point of the structure; the structure's points are listed \
         under \"hangs from\". Add one here where none fits (across: to the right looking \
         ahead, along: ahead, up: from the base).",
    );
    let mut drop = None;
    // A typed structure: each new point on one of its type's attach
    // joints (only those are offered), at an offset from it.
    let attach = crate::link_tool::attach_joints(model, &f.structure);
    for &k in new_points {
        let p = &mut f.points[k];
        if !attach.is_empty() && !f.joints.contains_key(&p.label) {
            // The nearest attach joint, the distance kept as the
            // offset (shown: change it here).
            if let Some(j) = attach.iter().min_by(|a, b| {
                let d = |q: &[f64; 3]| (0..3).map(|i| (q[i] - p.at[i]).powi(2)).sum::<f64>();
                d(&a.1).total_cmp(&d(&b.1))
            }) {
                f.joints.insert(p.label.clone(), j.clone());
            }
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut p.label).desired_width(90.0));
            if !attach.is_empty() {
                let mut chosen = f
                    .joints
                    .get(&p.label)
                    .map(|j| j.0.clone())
                    .unwrap_or_default();
                egui::ComboBox::from_id_salt(("new-point-joint", k))
                    .selected_text(format!("on {chosen}"))
                    .width(90.0)
                    .show_ui(ui, |ui| {
                        for (j, _) in &attach {
                            ui.selectable_value(&mut chosen, j.clone(), j);
                        }
                    })
                    .response
                    .on_hover_text(
                        "The attach joint of the structure's type it is linked to (only \
                                 attach joints take strings); chosen, the point is put on it",
                    );
                if f.joints.get(&p.label).map(|j| &j.0) != Some(&chosen)
                    && let Some(j) = attach.iter().find(|j| j.0 == chosen)
                {
                    p.at = j.1;
                    f.joints.insert(p.label.clone(), j.clone());
                }
            }
            for (i, name) in ["across", "along", "up"].iter().enumerate() {
                ui.label(*name);
                value(ui, &mut p.at[i], 0.05, " m");
            }
            if let Some((_, at)) = f.joints.get(&p.label) {
                let o = [0, 1, 2].map(|i| p.at[i] - at[i]);
                ui.label(
                    egui::RichText::new(format!(
                        "offset {:.3} m",
                        (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt()
                    ))
                    .small(),
                )
                .on_hover_text(crate::link_tool::offset_words(o));
            }
            ui.add(
                egui::TextEdit::singleline(&mut p.description)
                    .desired_width(140.0)
                    .hint_text("description"),
            );
            if ui.small_button("×").clicked() {
                drop = Some(k);
            }
        });
    }
    if let Some(k) = drop {
        let label = f.points[k].label.clone();
        if !f.strings.iter().any(|x| x.top == label) {
            f.points.remove(k);
        }
    }
    if ui.small_button("+ point").clicked() {
        let label = f.free_label(model, "A");
        let at = f.points.last().map_or([0.0, 0.0, 20.0], |p| p.at);
        f.points.push(PointRow {
            description: Default::default(),
            label,
            at,
        });
    }
}
