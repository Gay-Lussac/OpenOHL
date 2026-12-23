// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A reference state for the structures (plan of 2026-11-15, phase 5b;
//! decided 2026-11-16: "define a weather case at which the structure is
//! drawn … solve at level 4 and then keep it for later … level 2 solves
//! … to make the model match the lidar scans"; in active development, at
//! calculation level 3 until level 4 is built).
//!
//! - **The setting** ([`Line::reference`], [`StructureReference`]): a
//!   weather case, by name — typically the survey day's temperature and
//!   wind — or each section in its own case
//!   ([`StructureReference::each_section`], decided 2026-11-29: "i would
//!   like to be able to choose the line's own as the first choice so that
//!   if we implemented a thermal caluclation with weather data
//!   corresponding to the survey data, we can show it"; line file version
//!   24): the sections' display cases, each section's weather as surveyed,
//!   kept with the state ([`ReferenceState::sections`]). None: as before,
//!   bit for bit.
//! - **The state** ([`ReferenceState`]): that case solved once with the
//!   structures flexible (level 3: [`crate::solve::flexible`], done by
//!   `ohl-loads`, which reads the structures' models), kept with the
//!   line: per attachment point of each flexible structure its
//!   displacement from the structure as strung and the wires' force on it
//!   (line axes), the structures taken rigid with why, and the
//!   [`ReferenceFingerprint`] of everything it was solved from.
//! - **Used** only while it is known current ([`ReferenceStatus::Current`],
//!   set by the program that compared the fingerprint with the inputs it
//!   has now — `ohl_loads::check_reference`; never stored, so a line read
//!   or edited is [`ReferenceStatus::Unchecked`] until checked again):
//!   every finite-element section solve then places each point of a
//!   structure that holds it at its drawn position plus the stored
//!   displacement ([`Line::reference_move`]; the stringing stays on the
//!   structures as drawn). That is the level-2 solve "with the structures
//!   as deflected in the reference case": as fast as before. A stale or
//!   unchecked state is never used: the solve takes the structures as
//!   drawn, and the results say so ([`Line::reference_note`]).
//! - **Foot movements** ([`crate::feet`], decided 2026-11-16: the structures
//!   are modelled from their plans, then moved by the measured movements
//!   of their feet and the lean of the reference case): the state solved
//!   in the reference case includes them (they are part of its
//!   [`ReferenceFingerprint`]); without a reference state in use (no
//!   reference case, or one not solved, out of date or not checked) the
//!   structures moved by their foot movements alone, solved without loads
//!   ([`FeetState`], never stored), are used in its place — said
//!   ([`Line::reference_note`]).
//! - **Not used** by the coupled solves (levels 3 and 4: each case finds
//!   its own deflection from the structures as strung,
//!   [`crate::solve::Coupling::strung`]), nor where a check sets it aside
//!   ([`Line::as_drawn`]: the structure loads keep the structures as
//!   drawn, rigid — on the safe side; internal clearances, whose
//!   structure body is not deflected).

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Line, Point};

/// The line's reference case and the state solved in it
/// ([`Line::reference`]; line file version 22, written only when set).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureReference {
    /// The weather case (its name; empty with [`Self::each_section`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub case: String,
    /// Each section in its own case (line file version 24, written only
    /// when set; decided 2026-11-29): the sections' display cases (the
    /// first of each, OHL-Design's Sections table) — which case each
    /// section takes is kept with the state ([`ReferenceState::sections`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub each_section: bool,
    /// The state solved in it (none: not solved yet — the structures as
    /// drawn, said).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ReferenceState>,
    /// Whether the state is current against the inputs now: set by the
    /// program that checked it, never stored ([`ReferenceStatus`]).
    #[serde(skip)]
    pub status: ReferenceStatus,
}

impl PartialEq for StructureReference {
    /// The setting and the state (the status is the program's knowledge,
    /// not the line's content).
    fn eq(&self, other: &Self) -> bool {
        self.case == other.case
            && self.each_section == other.each_section
            && self.state == other.state
    }
}

impl StructureReference {
    /// The setting of case `case`, not solved yet.
    pub fn new(case: &str) -> Self {
        Self {
            case: case.to_owned(),
            each_section: false,
            state: None,
            status: ReferenceStatus::Unchecked,
        }
    }

    /// The setting of each section in its own case, not solved yet.
    pub fn each_section() -> Self {
        Self {
            each_section: true,
            ..Self::new("")
        }
    }

    /// The setting in words, as the results name it: `reference case
    /// "X"`, or `reference of each section's own case`.
    pub fn named(&self) -> String {
        if self.each_section {
            "reference of each section's own case".to_owned()
        } else {
            format!("reference case \"{}\"", self.case)
        }
    }
}

/// Whether a reference state may be used ([`StructureReference::status`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum ReferenceStatus {
    /// Not compared with the inputs here (a line just read or edited):
    /// not used.
    #[default]
    Unchecked,
    /// Its fingerprint is that of the inputs now: used by the level-2
    /// solves.
    Current,
    /// Out of date, with what changed ("the structures changed since it
    /// was solved"): not used.
    Stale(String),
    /// Set aside on purpose, with why ("ignored by --structure-reference
    /// ignore", "the structure loads keep the structures as drawn"): not
    /// used.
    SetAside(String),
}

/// The state of the structures in the reference case
/// ([`StructureReference::state`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceState {
    /// The case it was solved in (another case set since: out of date;
    /// empty: each section in its own, [`Self::sections`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub case: String,
    /// Solved with each section in its own case (line file version 24;
    /// empty: in [`Self::case`]): per section id the weather case's name
    /// — its display case when solved. Another case of a section since:
    /// out of date.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sections: BTreeMap<String, String>,
    /// With [`Self::sections`]: the case each flexible structure's own
    /// wind and ice were taken in (by structure id) — of the cases of the
    /// sections it holds, the one whose own wind and ice deflect it most
    /// (`ohl_loads::reference::solve_reference_each_section`); its
    /// deflected body is drawn in it again.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub structure_cases: BTreeMap<String, String>,
    /// The calculation level it was solved at (3; 4 once built).
    pub level: u8,
    /// What it was solved from.
    pub fingerprint: ReferenceFingerprint,
    /// Each attachment point of each flexible structure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<ReferencePoint>,
    /// The structures taken rigid (as drawn), with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rigid: Vec<ReferenceRigid>,
    /// What the solve assumed and left out, in words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The coupled solve's passes.
    #[serde(default)]
    pub passes: usize,
    /// Its time (the structures' setup included), s, on the computer
    /// that solved it.
    #[serde(default)]
    pub seconds: f64,
}

impl ReferenceState {
    /// Solved with each section in its own case ([`Self::sections`]).
    pub fn each_section(&self) -> bool {
        !self.sections.is_empty()
    }

    /// The different cases of its sections, each once, sorted.
    pub fn section_cases(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.sections.values().map(String::as_str).collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// What it was solved in, as the results name it: `case "X"`, or
    /// `each section's own case (N different cases)`.
    pub fn named(&self) -> String {
        if self.each_section() {
            let n = self.section_cases().len();
            format!(
                "each section's own case ({n} different case{})",
                if n == 1 { "" } else { "s" }
            )
        } else {
            format!("case \"{}\"", self.case)
        }
    }
}

/// An attachment point of a flexible structure in the reference state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferencePoint {
    /// The placed structure's id.
    pub structure: String,
    /// The point's label.
    pub label: String,
    /// Its displacement from the structure as strung (drawn), line axes,
    /// m.
    pub displacement: Point,
    /// The wires' force on it in the reference case (the whole bundles',
    /// unfactored), line axes, N; zero where no wire solved by finite
    /// elements holds it.
    pub force: Point,
    /// The same at the stringing state (the state the structure's
    /// stiffness is taken at): with `force`, the deflected body is drawn
    /// again from the stored state alone (and the structures' models).
    pub strung: Point,
}

/// A structure taken rigid in the reference state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceRigid {
    /// The placed structure's id.
    pub structure: String,
    /// Why ("no structure model (detail level 1 or 2)").
    pub reason: String,
}

/// What a reference state was solved from: stable 128-bit fingerprints
/// ([`StableHash`], hexadecimal) of its inputs, each part apart so that
/// a stale state says what changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceFingerprint {
    /// The line as solved ([`line_fingerprint`]).
    pub line: String,
    /// The wires' library entries the line uses.
    pub wires: String,
    /// The structure types the line places, their models, poles and
    /// cross-sections.
    pub structures: String,
    /// The reference case's weather (and so the structures' own wind and
    /// ice in it).
    pub case: String,
    /// The structures' measured foot movements ([`feet_fingerprint`];
    /// empty: none — a state solved before they existed reads so).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub feet: String,
    /// Each section in its own case ([`ReferenceState::sections`]): per
    /// weather case's name its weather (empty: one case — then `case`
    /// is its weather; with these, `case` is which case each section
    /// takes).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cases: BTreeMap<String, String>,
    /// The weather of the cases the permanent stretch by creep and by load
    /// is taken from ([`crate::condition::ConditionCases`]), where a wire is
    /// solved or strung after one ([`Line::has_final_wires`]); empty: none is
    /// (line file version 30, 2026-12-23: a state solved before it reads
    /// empty, and is out of date once for a line with such a wire).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stretch: String,
}

impl ReferenceFingerprint {
    /// What differs from `now`, in words (empty: nothing).
    pub fn changed(&self, now: &Self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.line != now.line {
            out.push("the line");
        }
        if self.wires != now.wires {
            out.push("the wires");
        }
        if self.structures != now.structures {
            out.push("the structures");
        }
        if self.case != now.case {
            out.push("the reference case's weather");
        }
        if self.feet != now.feet {
            out.push("the foot movements");
        }
        if self.cases != now.cases {
            out.push("the weather of the sections' cases");
        }
        if self.stretch != now.stretch {
            out.push("the weather of the creep and load cases (Criteria › Creep-Stretch)");
        }
        out
    }

    /// [`Self::changed`] in words naming the cases: with each section in
    /// its own case, "which case each section takes" and "the weather of
    /// case "X"" (at most three named) in place of the reference case's
    /// weather; else the same words.
    pub fn changed_words(&self, now: &Self) -> Vec<String> {
        if self.cases.is_empty() && now.cases.is_empty() {
            return self.changed(now).into_iter().map(str::to_owned).collect();
        }
        let mut out: Vec<String> = self
            .changed(now)
            .into_iter()
            .filter(|w| {
                *w != "the reference case's weather" && *w != "the weather of the sections' cases"
            })
            .map(str::to_owned)
            .collect();
        if self.case != now.case {
            out.push("which case each section takes".to_owned());
        }
        let mut names: Vec<&str> = self
            .cases
            .iter()
            .filter(|(name, w)| now.cases.get(*name).is_some_and(|x| x != *w))
            .map(|(name, _)| name.as_str())
            .collect();
        if !names.is_empty() {
            let more = names.len().saturating_sub(3);
            names.truncate(3);
            let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
            out.push(format!(
                "the weather of case{} {}{}",
                if quoted.len() + more == 1 { "" } else { "s" },
                quoted.join(", "),
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                }
            ));
        }
        out
    }
}

/// A stable 128-bit hash (FNV-1a), the same in every build and every
/// run: fingerprints stored in files ([`ReferenceFingerprint`]) must not
/// change with the compiler (the standard library's hasher may).
#[derive(Debug, Clone, Copy)]
pub struct StableHash(u128);

impl Default for StableHash {
    fn default() -> Self {
        Self(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d)
    }
}

impl StableHash {
    /// Feeds `bytes`.
    pub fn bytes(&mut self, bytes: &[u8]) {
        const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
        for b in bytes {
            self.0 ^= u128::from(*b);
            self.0 = self.0.wrapping_mul(PRIME);
        }
    }

    /// Feeds `value`'s `Debug` text and a separator.
    pub fn debug(&mut self, value: &dyn std::fmt::Debug) {
        // Writing into a hash never fails.
        let _ = std::fmt::Write::write_fmt(self, format_args!("{value:?}\u{1f}"));
    }

    /// Feeds `value` as JSON and a separator (a value that cannot be
    /// written: its `Debug` text).
    pub fn json<T: Serialize + std::fmt::Debug>(&mut self, value: &T) {
        if serde_json::to_writer(&mut *self, value).is_err() {
            self.debug(value);
        }
        self.bytes(&[0x1f]);
    }

    /// The hash as two words, the high one first.
    pub fn words(&self) -> [u64; 2] {
        [(self.0 >> 64) as u64, self.0 as u64]
    }

    /// The hash, 32 hexadecimal digits.
    pub fn hex(&self) -> String {
        format!("{:032x}", self.0)
    }
}

impl std::fmt::Write for StableHash {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.bytes(s.as_bytes());
        Ok(())
    }
}

impl std::io::Write for StableHash {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.bytes(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The fingerprint of `line` as a reference state depends on it: its
/// geometry, structures (as resolved), sections, jumpers, spacers, the
/// creep and bimetallic settings and the calculation options — not its
/// name, display, electrical systems and circuits, structure groups, nor
/// the calculation level chosen for the checks (the state is always
/// solved at its own level), nor the reference itself.
///
/// Expected cost: one pass over the line as JSON (a few ms for a long
/// line).
pub fn line_fingerprint(line: &Line) -> String {
    let mut h = StableHash::default();
    h.json(&line.crs);
    h.json(&line.height_datum);
    h.json(&line.alignment);
    h.json(&line.routes);
    h.json(&line.alignments);
    h.json(&line.alignment_points);
    let apart = |s: &crate::Structure| s.foot_movements.is_some() || s.foundation.is_some();
    if line.structures.iter().any(apart) {
        // Without their foot movements: those are a part of their own
        // (feet_fingerprint). Without what they stand on: no solve reads
        // it. A line without either hashes as before.
        let mut structures = line.structures.clone();
        for s in &mut structures {
            s.foot_movements = None;
            s.foundation = None;
        }
        h.json(&structures);
    } else {
        h.json(&line.structures);
    }
    if line.sections.iter().any(crate::Section::has_display) {
        // Without their display settings (decided 2026-12-06): display
        // only — the conditions they give are the fingerprint's `case` or
        // `cases` — and a line without them hashes as before.
        let mut sections = line.sections.clone();
        for s in &mut sections {
            s.display_cases.clear();
            s.display_temperature_c = None;
        }
        h.json(&sections);
    } else {
        h.json(&line.sections);
    }
    h.json(&line.jumpers);
    h.json(&line.spacers);
    h.json(&line.creep_stretch);
    h.json(&line.bimetallic);
    let mut solver = line.solver;
    solver.structures = crate::StructuresInSolve::default();
    h.json(&solver);
    h.json(&line.defaults);
    h.hex()
}

/// The fingerprint of `line`'s measured foot movements
/// ([`crate::Structure::foot_movements`], by structure id); empty when no
/// structure has any.
pub fn feet_fingerprint(line: &Line) -> String {
    let mut feet: Vec<(&str, &crate::feet::FootMovements)> = line
        .structures
        .iter()
        .filter_map(|s| {
            s.foot_movements
                .as_ref()
                .filter(|f| !f.is_empty())
                .map(|f| (s.id.as_str(), f))
        })
        .collect();
    if feet.is_empty() {
        return String::new();
    }
    feet.sort_by(|a, b| a.0.cmp(b.0));
    let mut h = StableHash::default();
    h.json(&feet);
    h.hex()
}

/// The structures moved by their measured foot movements alone
/// ([`Line::feet_state`]; decided 2026-11-16): solved without loads (each
/// structure with foot movements on its model, the elastic structure, or
/// moved as one body), by the program that checks the reference state.
/// Never stored, and equal in every line (the program's knowledge, not
/// the line's content).
#[derive(Debug, Clone, Default)]
pub struct FeetState {
    /// The state: per attachment point of each structure with foot
    /// movements its displacement (line axes, m; forces zero), the
    /// structures whose movements could not be taken with why, the
    /// fingerprint ([`ReferenceFingerprint::feet`] and the line's); case
    /// empty, level 0.
    pub state: Option<ReferenceState>,
    /// Whether it may be used (current: made from the line as it is).
    pub status: ReferenceStatus,
}

impl PartialEq for FeetState {
    /// Always equal: what a program computed from the line, not the
    /// line's content.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Line {
    /// The reference state the solves take now: set, solved and checked
    /// current ([`ReferenceStatus::Current`]); else, unless set aside on
    /// purpose ([`ReferenceStatus::SetAside`]), the structures moved by
    /// their foot movements alone when that is current ([`FeetState`]);
    /// none otherwise.
    pub fn reference_in_use(&self) -> Option<&ReferenceState> {
        if let Some(r) = self.reference.as_ref() {
            if r.status == ReferenceStatus::Current
                && let Some(state) = &r.state
            {
                return Some(state);
            }
            if matches!(r.status, ReferenceStatus::SetAside(_)) {
                return None;
            }
        }
        self.feet_in_use()
    }

    /// The structures moved by their foot movements alone, when current
    /// and not set aside ([`FeetState`]) — what the solves take without
    /// a reference state in use.
    pub fn feet_in_use(&self) -> Option<&ReferenceState> {
        (self.feet_state.status == ReferenceStatus::Current)
            .then_some(self.feet_state.state.as_ref())
            .flatten()
    }

    /// The displacement of point `label` of structure `structure` in the
    /// reference state in use (line axes, m); none: no state in use, or
    /// the point not moved (rigid, or no wire solved by finite elements
    /// on it).
    pub fn reference_move(&self, structure: &str, label: &str) -> Option<Point> {
        self.reference_in_use()?
            .points
            .iter()
            .find(|p| p.structure == structure && p.label == label)
            .map(|p| p.displacement)
            .filter(|d| *d != [0.0; 3])
    }

    /// This line with its reference state set aside for a check that
    /// keeps the structures as drawn, with why (said in its results): a
    /// copy only when one is in use.
    pub fn as_drawn(&self, why: &str) -> Cow<'_, Line> {
        if self.reference_in_use().is_none() {
            return Cow::Borrowed(self);
        }
        let mut line = self.clone();
        if let Some(r) = line.reference.as_mut() {
            r.status = ReferenceStatus::SetAside(why.to_owned());
        }
        if line.feet_state.state.is_some() {
            line.feet_state.status = ReferenceStatus::SetAside(why.to_owned());
        }
        Cow::Owned(line)
    }

    /// Marks the reference state out of date (`why`) until checked again
    /// — an edit made in memory only (a structure dragged).
    pub fn reference_stale(&mut self, why: &str) {
        if let Some(r) = self.reference.as_mut()
            && r.state.is_some()
        {
            r.status = ReferenceStatus::Stale(why.to_owned());
        }
        if self.feet_state.state.is_some() {
            self.feet_state.status = ReferenceStatus::Stale(why.to_owned());
        }
    }

    /// What a result says of the reference state (none: no reference
    /// case set): in use — the structures as deflected in case X, other
    /// cases keeping that lean, the structures as drawn; else why the
    /// structures are as drawn.
    pub fn reference_note(&self) -> Option<String> {
        let feet = self.feet_note();
        let Some(r) = self.reference.as_ref() else {
            return feet;
        };
        // The reference state not in use: the foot movements alone, when
        // they are, said after why.
        let instead = |why: String| match self.feet_in_use().and(feet.as_ref()) {
            Some(f) => format!("{why} — {f}"),
            None => why,
        };
        let named = r.named();
        let Some(state) = &r.state else {
            return Some(instead(format!(
                "{named} not solved yet: structures as drawn (Project › Criteria › Calculation \
                 options: Solve)"
            )));
        };
        Some(match &r.status {
            ReferenceStatus::Current => {
                let rigid = if state.rigid.is_empty() {
                    String::new()
                } else {
                    let mut ids: Vec<&str> =
                        state.rigid.iter().map(|x| x.structure.as_str()).collect();
                    let more = ids.len().saturating_sub(10);
                    ids.truncate(10);
                    format!(
                        "; as drawn (no computable model): {}{}",
                        ids.join(", "),
                        if more > 0 {
                            format!(" and {more} more")
                        } else {
                            String::new()
                        }
                    )
                };
                let feet = if state.fingerprint.feet.is_empty() {
                    String::new()
                } else {
                    " on their measured foot movements".to_owned()
                };
                if state.each_section() {
                    format!(
                        "structures as deflected in {} (calculation level {}){feet}: each \
                         flexible structure's attachment points moved as solved there, each \
                         section's wires in its own case, a structure between sections in \
                         different cases with its own wind and ice of the one deflecting it \
                         most; every other case keeps that lean, not its own — NOT ON THE SAFE \
                         SIDE where a case leans the structures further (heavier ice, stronger \
                         wind, colder: theory, Structure flexibility › Reference state), so a \
                         clearance can be smaller there; check those cases at calculation \
                         level 3{rigid}",
                        state.named(),
                        state.level
                    )
                } else {
                    format!(
                        "structures as deflected in case \"{}\" (calculation level {}){feet}: \
                         each flexible structure's attachment points moved as solved there; \
                         every other case keeps that lean, not its own — NOT ON THE SAFE SIDE \
                         where a case leans the structures further (heavier ice, stronger wind, \
                         colder: theory, Structure flexibility › Reference state), so a \
                         clearance can be smaller there; choose as reference the case that \
                         leans them furthest{rigid}",
                        state.case, state.level
                    )
                }
            }
            ReferenceStatus::Stale(why) => instead(format!(
                "{named} out of date ({why}): structures as drawn — solve it again (Project › \
                 Criteria › Calculation options)"
            )),
            ReferenceStatus::SetAside(why) => {
                format!("structures as drawn ({why}); the {named} not used here")
            }
            ReferenceStatus::Unchecked => instead(format!(
                "{named} not checked against the structure and wire libraries here: structures \
                 as drawn"
            )),
        })
    }

    /// What a result says of the structures moved by their foot movements
    /// alone ([`FeetState`]); none when no structure has any.
    pub fn feet_note(&self) -> Option<String> {
        if !self.has_foot_movements() {
            return None;
        }
        let f = &self.feet_state;
        Some(match (&f.state, &f.status) {
            (Some(state), ReferenceStatus::Current) => {
                let not = if state.rigid.is_empty() {
                    String::new()
                } else {
                    let list: Vec<String> = state
                        .rigid
                        .iter()
                        .take(10)
                        .map(|x| format!("{} ({})", x.structure, x.reason))
                        .collect();
                    format!(
                        "; NOT ON THE SAFE SIDE — foot movements not taken (their lean is \
                         missing, so a clearance can be smaller; fix the reason to take them): \
                         {}{}",
                        list.join("; "),
                        if state.rigid.len() > 10 { "; …" } else { "" }
                    )
                };
                format!(
                    "structures moved by their measured foot movements alone (no reference \
                     state in use: solved without loads, no lean of a weather case){not}"
                )
            }
            (_, ReferenceStatus::SetAside(why)) => {
                format!("structures as drawn ({why}); their foot movements not used here")
            }
            (_, ReferenceStatus::Stale(why)) => format!(
                "foot movements out of date ({why}): structures as drawn until checked again"
            ),
            _ => "foot movements not checked against the structure library here: structures \
                  as drawn"
                .to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stable_hash_is_fnv_1a() {
        // FNV-1a 128 of "" is its offset basis; of "a" the published value.
        assert_eq!(
            StableHash::default().hex(),
            "6c62272e07bb014262b821756295c58d"
        );
        let mut h = StableHash::default();
        h.bytes(b"a");
        assert_eq!(h.hex(), "d228cb696f1a8caf78912b704e4a8964");
    }

    #[test]
    fn what_changed_in_words() {
        let a = ReferenceFingerprint {
            line: "1".into(),
            wires: "2".into(),
            structures: "3".into(),
            case: "4".into(),
            feet: String::new(),
            cases: BTreeMap::new(),
            stretch: String::new(),
        };
        assert!(a.changed(&a).is_empty());
        let b = ReferenceFingerprint {
            structures: "x".into(),
            case: "y".into(),
            ..a.clone()
        };
        assert_eq!(
            a.changed(&b),
            ["the structures", "the reference case's weather"]
        );
    }
}
