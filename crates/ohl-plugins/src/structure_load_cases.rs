// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The optional `structure-load-cases` interface (2026-12-22; built, in
//! active development, not approved yet): a design code's load cases on
//! one placed structure, made from the wires at it. The export is looked
//! up alone, by its name, so a plugin without it loads as before. What a
//! plugin gives is checked whole ([`check_made`]): one bad case refuses
//! the answer with the reason, none is dropped.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::{PluginError, WasmHost, classify};

mod bindings {
    wasmtime::component::bindgen!({
        world: "structure-load-cases-export",
        path: "wit",
    });
}

pub use bindings::exports::ohl::plugin::structure_load_cases::{
    AttachmentPoint, Body, BodyWind, Choice, Entries, Held, LoadCase, Made, Offered,
    PlacedStructure, PointLoad, Proposal, Pull, SetState, Side, Stage, WireEnd, WirePull,
};

/// Export name of the optional `structure-load-cases` interface of any
/// plugin.
pub const STRUCTURE_LOAD_CASES_EXPORT: &str = "ohl:plugin/structure-load-cases@0.1.0";

/// The most wire ends sent.
pub const MAX_ENDS: usize = 1_000;
/// The most line cases sent.
pub const MAX_LINE_CASES: usize = 200;
/// The most load cases taken.
pub const MAX_CASES: usize = 5_000;
/// The longest name (a case, a point, a clause, an id), characters.
pub const MAX_NAME: usize = 200;
/// The longest sentence, reason or note, characters.
pub const MAX_TEXT: usize = 2_000;
/// The most notes of a case, or of all together.
pub const MAX_NOTES: usize = 200;
/// The largest force of a point load, N, and pressure of a wind, Pa: far
/// beyond any structure's.
pub const MAX_LOAD: f64 = 1e9;

/// The export of an instance, looked up alone.
fn guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<bindings::exports::ohl::plugin::structure_load_cases::Guest> {
    let pre = instance.instance_pre(&*store);
    bindings::exports::ohl::plugin::structure_load_cases::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

/// A name: not empty, not too long.
fn name(what: &str, s: &str) -> Result<(), String> {
    if s.trim().is_empty() {
        return Err(format!("{what} without a name"));
    }
    if s.chars().count() > MAX_NAME {
        let start: String = s.chars().take(40).collect();
        return Err(format!(
            "{what} \"{start}…\": a name over {MAX_NAME} characters"
        ));
    }
    Ok(())
}

fn text(what: &str, s: &str) -> Result<(), String> {
    if s.chars().count() > MAX_TEXT {
        return Err(format!("{what}: a text over {MAX_TEXT} characters"));
    }
    Ok(())
}

fn notes(what: &str, given: &[String]) -> Result<(), String> {
    if given.len() > MAX_NOTES {
        return Err(format!(
            "{what}: {} notes, at most {MAX_NOTES}",
            given.len()
        ));
    }
    given.iter().try_for_each(|n| text(what, n))
}

fn unit(what: &str, (x, y): (f64, f64)) -> Result<(), String> {
    if (x.hypot(y) - 1.0).abs() > 1e-6 || !(x.is_finite() && y.is_finite()) {
        return Err(format!(
            "{what}: ({x}, {y}) is no direction (a unit vector)"
        ));
    }
    Ok(())
}

/// What a plugin offers, checked: at least one type, each named, each id
/// once in its list.
fn check_offered(o: &Offered) -> Result<(), String> {
    name("the design code", &o.code)?;
    if o.kinds.is_empty() {
        return Err("no type of structure offered".into());
    }
    for (what, list) in [
        ("type", &o.kinds),
        ("group", &o.groups),
        ("option", &o.options),
    ] {
        let mut seen = HashSet::new();
        for c in list {
            name(what, &c.id)?;
            name(what, &c.name)?;
            text(&format!("{what} {}", c.id), &c.what)?;
            if !seen.insert(c.id.as_str()) {
                return Err(format!("two {what}s with the id {}", c.id));
            }
        }
    }
    Ok(())
}

/// Whether what is sent is within the limits.
fn check_sent(s: &PlacedStructure) -> Result<(), String> {
    for (n, most, what) in [
        (s.ends.len(), MAX_ENDS, "wire ends"),
        (s.line_cases.len(), MAX_LINE_CASES, "line cases"),
    ] {
        if n > most {
            return Err(format!("structure {}: {n} {what}, at most {most}", s.id));
        }
    }
    Ok(())
}

/// A proposal, checked against what is offered and sent.
fn check_proposal(o: &Offered, s: &PlacedStructure, p: &Proposal) -> Result<(), String> {
    if !o.kinds.iter().any(|k| k.id == p.kind) {
        return Err(format!("the type proposed, \"{}\", is not offered", p.kind));
    }
    text("the reason", &p.reason)?;
    if p.reason.trim().is_empty() {
        return Err("a type proposed without a reason".into());
    }
    match p
        .top_earth_sets
        .iter()
        .find(|t| !s.ends.iter().any(|e| e.set == **t))
    {
        Some(t) => Err(format!("set {t} proposed at the top has no wire")),
        None => Ok(()),
    }
}

/// The load cases a plugin gave for `s`, checked: every wire, wire set,
/// line case, group and point known; each wire and set once in a case; the
/// sets of one point in one line case; shares from 0 to 1; directions
/// that are ones; every number finite; every name once; the limits. The
/// error names the case.
pub fn check_made(o: &Offered, s: &PlacedStructure, m: &Made) -> Result<(), String> {
    if m.cases.len() > MAX_CASES {
        return Err(format!("{} load cases, at most {MAX_CASES}", m.cases.len()));
    }
    notes("the notes", &m.notes)?;
    let line_cases: HashSet<&str> = s.line_cases.iter().map(String::as_str).collect();
    if let Some(r) = m.replaces.iter().find(|r| !line_cases.contains(r.as_str())) {
        return Err(format!("replaces \"{r}\", which is no line case sent"));
    }
    let groups: HashSet<&str> = o.groups.iter().map(|g| g.id.as_str()).collect();
    let mut names = HashSet::new();
    for c in &m.cases {
        name("a load case", &c.name)?;
        if !names.insert(c.name.as_str()) {
            return Err(format!("two load cases named \"{}\"", c.name));
        }
    }
    for c in &m.cases {
        check_case(s, &line_cases, &groups, &names, c)
            .map_err(|e| format!("load case \"{}\": {e}", c.name))?;
    }
    Ok(())
}

fn check_case(
    s: &PlacedStructure,
    line_cases: &HashSet<&str>,
    groups: &HashSet<&str>,
    names: &HashSet<&str>,
    c: &LoadCase,
) -> Result<(), String> {
    name("the clause", &c.clause)?;
    text("its sentence", &c.sentence)?;
    if c.sentence.trim().is_empty() {
        return Err("not said in words".into());
    }
    text("its factor's source", &c.factor_from)?;
    notes("its notes", &c.notes)?;
    if let Some(g) = c.groups.iter().find(|g| !groups.contains(g.as_str())) {
        return Err(format!("group \"{g}\" is not offered"));
    }
    if let Some(t) = c.twin_of.as_ref()
        && (!names.contains(t.as_str()) || *t == c.name)
    {
        return Err(format!("the twin of \"{t}\", which is no other case"));
    }
    if !(c.factor.is_finite() && c.factor > 0.0 && c.factor <= 100.0) {
        return Err(format!("a factor of {}", c.factor));
    }
    let mut state: HashMap<u32, &str> = HashMap::new();
    for x in &c.states {
        if !s.ends.iter().any(|e| e.set == x.set) {
            return Err(format!("set {} has no wire at the structure", x.set));
        }
        if !line_cases.contains(x.line_case.as_str()) {
            return Err(format!("\"{}\" is no line case sent", x.line_case));
        }
        if state.insert(x.set, &x.line_case).is_some() {
            return Err(format!("set {} named twice", x.set));
        }
    }
    if state.is_empty() {
        return Err("no wire set: no weight would act".into());
    }
    // The line gives a point's forces for all its sets together.
    for p in &s.points {
        let of: Vec<Option<&&str>> = p.sets.iter().map(|x| state.get(x)).collect();
        if of.windows(2).any(|w| w[0] != w[1]) {
            return Err(format!(
                "point {} holds sets {:?}, not all in the same line case: the line gives its \
                 forces together",
                p.label, p.sets
            ));
        }
    }
    let mut pulling = HashSet::new();
    for x in &c.pulls {
        let Some(e) = s.ends.get(x.end as usize) else {
            return Err(format!(
                "wire end {} pulls, {} sent (counted from 0)",
                x.end,
                s.ends.len()
            ));
        };
        let what = format!("the wire of set {} to {}", e.set, e.to);
        if !pulling.insert(x.end) {
            return Err(format!("{what} pulls twice"));
        }
        if !(0.0..=1.0).contains(&x.share) {
            return Err(format!("{what} pulls with a share of {} (0 to 1)", x.share));
        }
        let Some(of) = state.get(&e.set) else {
            return Err(format!("{what} pulls, its set is in no line case"));
        };
        if !e.pulls.iter().any(|p| p.line_case == **of) {
            return Err(format!("{what} pulls, the line gives no pull in \"{of}\""));
        }
        if let Some(d) = x.direction {
            unit(&what, d)?;
        }
    }
    for w in &c.winds {
        unit("its wind", w.towards)?;
        let pressures = [Some(w.pressure), w.above.map(|a| a.1)];
        if let Some(p) = pressures
            .into_iter()
            .flatten()
            .find(|p| !(0.0..=MAX_LOAD).contains(p))
        {
            return Err(format!("a wind of {p} Pa"));
        }
        if let Some((h, _)) = w.above
            && !(h.is_finite() && h >= 0.0)
        {
            return Err(format!("a wind above {h} m"));
        }
        if !(0.0..=1.0).contains(&w.lee) {
            return Err(format!("a lee factor of {} (0 to 1)", w.lee));
        }
    }
    for p in &c.points {
        if !s.points.iter().any(|q| q.label == p.point) {
            return Err(format!("a load at \"{}\", which is no point sent", p.point));
        }
        text("a point load", &p.what)?;
        let (x, y, z) = p.force;
        if let Some(f) = [x, y, z].iter().find(|f| f.is_nan() || f.abs() > MAX_LOAD) {
            return Err(format!("a load of {f} N at {}", p.point));
        }
    }
    Ok(())
}

impl WasmHost {
    /// What the plugin in `dir` offers for the load cases of structures
    /// (its `structure-load-cases` export). None: the plugin has no such
    /// export. Errors name the plugin.
    pub fn structure_load_cases_offer(&self, dir: &Path) -> Result<Option<Offered>, PluginError> {
        self.load_cases_call(dir, |_, o| Ok(o))
    }

    /// The type and the earth wires at the top the plugin in `dir` proposes
    /// for `structure`, with its reason. None: no such export.
    pub fn propose_structure(
        &self,
        dir: &Path,
        structure: &PlacedStructure,
    ) -> Result<Option<Proposal>, PluginError> {
        self.load_cases_call(dir, |c, o| {
            check_sent(structure)?;
            let given = c.propose(structure)?;
            check_proposal(&o, structure, &given)?;
            Ok(given)
        })
    }

    /// The load cases the plugin in `dir` makes for `structure` with the
    /// user's `entries`, checked ([`check_made`]). None: no such export.
    /// Errors name the plugin: its own (what is missing), an entry it does
    /// not offer, an answer refused.
    pub fn make_structure_load_cases(
        &self,
        dir: &Path,
        structure: &PlacedStructure,
        entries: &Entries,
    ) -> Result<Option<Made>, PluginError> {
        self.load_cases_call(dir, |c, o| {
            check_sent(structure)?;
            check_entries(&o, structure, entries)?;
            let given = c.generate(structure, entries)?;
            check_made(&o, structure, &given)?;
            Ok(given)
        })
    }

    /// The plugin's export, what it offers read and checked, then `run`;
    /// errors in words with the plugin's name before them.
    fn load_cases_call<R>(
        &self,
        dir: &Path,
        run: impl FnOnce(&mut Call<'_>, Offered) -> Result<R, Refused>,
    ) -> Result<Option<R>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, STRUCTURE_LOAD_CASES_EXPORT)?
        else {
            return Ok(None);
        };
        let export = guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let mut call = Call { p: &mut p, export };
        let done = call.offer().and_then(|o| {
            check_offered(&o)?;
            run(&mut call, o)
        });
        match done {
            Ok(r) => Ok(Some(r)),
            Err(Refused::Said(e)) => Err(PluginError::Runtime(format!(
                "plugin {}: structure-load-cases: {e}",
                p.manifest.plugin.name
            ))),
            Err(Refused::Call(e)) => Err(e),
        }
    }
}

/// Entries that name only what is offered and sent.
fn check_entries(o: &Offered, s: &PlacedStructure, e: &Entries) -> Result<(), String> {
    let known = |list: &[Choice], id: &str| list.iter().any(|c| c.id == id);
    if !known(&o.kinds, &e.kind) {
        return Err(format!("no type \"{}\" of structure", e.kind));
    }
    for (what, list, given) in [
        ("group", &o.groups, &e.groups_off),
        ("option", &o.options, &e.options),
    ] {
        if let Some(g) = given.iter().find(|g| !known(list, g)) {
            return Err(format!("no {what} \"{g}\""));
        }
    }
    let wire = |set: &u32| s.ends.iter().any(|x| x.set == *set);
    if let Some(t) = e.top_earth_sets.iter().find(|t| !wire(t)) {
        return Err(format!("set {t}, entered at the top, has no wire"));
    }
    for st in &e.stages {
        name("a building stage", &st.name)?;
        if let Some(t) = st.sets.iter().find(|t| !wire(t)) {
            return Err(format!("stage {}: set {t} has no wire", st.name));
        }
    }
    Ok(())
}

/// Why a call gave nothing.
enum Refused {
    /// In words, the plugin's or the host's.
    Said(String),
    /// The call itself failed (a trap, a limit).
    Call(PluginError),
}

impl From<String> for Refused {
    fn from(e: String) -> Self {
        Self::Said(e)
    }
}

struct Call<'a> {
    p: &'a mut crate::Prepared,
    export: bindings::exports::ohl::plugin::structure_load_cases::Guest,
}

impl Call<'_> {
    fn failed(&self, e: wasmtime::Error) -> Refused {
        Refused::Call(classify(
            e,
            &self.p.manifest,
            "structure-load-cases",
            self.p.limits,
        ))
    }

    fn start(&mut self) {
        self.p
            .store
            .set_epoch_deadline(self.p.limits.deadline_ticks());
    }

    fn offer(&mut self) -> Result<Offered, Refused> {
        self.start();
        self.export
            .call_offer(&mut self.p.store)
            .map_err(|e| self.failed(e))
    }

    fn propose(&mut self, s: &PlacedStructure) -> Result<Proposal, Refused> {
        self.start();
        let given = self.export.call_propose(&mut self.p.store, s);
        Ok(given.map_err(|e| self.failed(e))??)
    }

    fn generate(&mut self, s: &PlacedStructure, e: &Entries) -> Result<Made, Refused> {
        self.start();
        let given = self.export.call_generate(&mut self.p.store, s, e);
        Ok(given.map_err(|e| self.failed(e))??)
    }
}

#[cfg(test)]
#[path = "structure_load_cases_tests.rs"]
mod tests;
