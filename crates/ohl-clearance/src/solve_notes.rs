// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the solve of the wires leaves out, said with every result made of
//! it (2026-12-24): one function ([`of`]) for every check, window, report
//! and command, instead of a list in each, which had drifted apart.
//!
//! - the structures taken as rigid ([`crate::rigid_structures`]; of a check
//!   that measures no clearance below the wires, in its own words: [`Own`]),
//!   where the check does not take the line's calculation level;
//! - the model of the bimetallic wires ([`ohl_line::bimetallic_notes`]:
//!   the sag; [`lowest_tension`]: the tension, of a check of forces);
//! - the jumpers' loads on their clamps estimated, for a check that measures
//!   from or to the wires ([`ohl_loads::jumper_notes::wire_note`]);
//! - a local wind or ice factor below 1 ([`low_factors`]);
//! - a string whose insulator assembly is not in the library
//!   ([`missing_insulators`]);
//! - a string without a weight or a wind area, taken as zero
//!   ([`strings_without_values`]);
//! - a post insulator held rigid though it gives a deflection
//!   ([`ohl_line::post::deflection::notes`]), of a check of distances;
//! - wires before creep, or without creep data ([`before_creep`]), where
//!   the check looks at the lowest wire;
//! - the objects on the spans of a section solved by ruling span, which
//!   leaves their weight out ([`without_point_loads`]), of the same checks;
//! - sections on routes of different parameters solved under one set
//!   ([`one_set_only`]), where the caller does not keep the worst;
//! - what a solved section says of itself ([`of_shapes`]), with the
//!   suspension strings the wire lifts in each weather case
//!   ([`of_states`]; of the cases a rule is checked in, `lifted_in`).
//!
//! What is unsafe depends on the check: a lower wire for a clearance below
//! it, a higher tension for a string. The electric and the magnetic field
//! have their own words ([`of_field`]): the field below a wire that hangs
//! lower is larger.

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::condition::{Condition, Method};
use ohl_line::solve::SectionShape;
use ohl_line::{Line, Section};

use crate::calculation::Calc;

pub use ohl_loads::jumper_notes::{Computed, wire_note};

/// The most sections or strings a note names (the others: counted).
const NAMED: usize = 8;

/// What a check does with the wires' solve: which notes it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Check<'a> {
    /// It solves the wires with the structures rigid at every calculation
    /// level (the clearance checks do).
    pub rigid: bool,
    /// What that means for it, when it is no clearance below the wires
    /// (none: one below them, [`crate::rigid_structures`]).
    pub own: Option<Own>,
    /// The calculations it is solved by, when a lower wire is the worse one
    /// (a clearance to the ground, a temperature limit): none otherwise.
    pub lowest: Option<&'a [Calc]>,
    /// It keeps the worst over the parameter sets of the routes a section is
    /// on.
    pub every_set: bool,
    /// It checks tensions, strings or loads: a higher tension is the worse
    /// one ([`lowest_tension`]).
    pub forces: bool,
    /// The sections it looks at, its targets among them (none: those solved,
    /// else every one).
    pub sections: Option<&'a BTreeSet<String>>,
    /// The structures it looks at (none: every one of its sections').
    pub structures: Option<&'a BTreeSet<String>>,
    /// What it finds from the wires, for the words of the jumpers' estimated
    /// loads (where it measures from or to them).
    pub finds: Computed,
}

impl<'a> Check<'a> {
    /// A clearance below the wires, solved by `calcs`.
    pub fn below(calcs: &'a [Calc]) -> Self {
        Self {
            rigid: true,
            own: None,
            lowest: Some(calcs),
            every_set: false,
            forces: false,
            sections: None,
            structures: None,
            finds: Computed::Distance,
        }
    }

    /// A distance between the wires, or to their structures.
    pub const BETWEEN: Self = Self {
        rigid: true,
        own: None,
        lowest: None,
        every_set: false,
        forces: false,
        sections: None,
        structures: None,
        finds: Computed::Distance,
    };

    /// A check of `own`, the structures rigid said in its words.
    pub const fn own(own: Own) -> Self {
        Self {
            own: Some(own),
            ..Self::BETWEEN
        }
    }

    /// A check of tensions, strings or loads: it takes the line's
    /// calculation level.
    pub const FORCES: Self = Self {
        rigid: false,
        own: None,
        lowest: None,
        every_set: false,
        forces: true,
        sections: None,
        structures: None,
        finds: Computed::Distance,
    };

    /// Whether it measures from or to the wires (a check of forces does not,
    /// but for one of the wires' heights).
    fn measures(&self) -> bool {
        self.rigid || !self.forces
    }

    /// Whether it looks at section `id` at `structure`; `solved`: the sections
    /// it gives (none: not known).
    fn looks_at(&self, solved: &BTreeSet<&str>, id: &str, structure: &str) -> bool {
        let section = match self.sections {
            Some(on) => on.contains(id),
            None => solved.is_empty() || solved.contains(id),
        };
        section && self.structures.is_none_or(|on| on.contains(structure))
    }
}

/// A check for which the structures rigid in the wires' solve mean something
/// else than a wire hanging lower above the ground: what it leaves out,
/// which way that is unsafe, and what makes it safe are its own
/// ([`rigid_in`]; 2026-12-26: before, each said that *a clearance below the
/// wires* can be smaller than shown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Own {
    /// The wires, jumpers and strings against the structure's body.
    StructureBody,
    /// The jump of a wire that drops its ice, against the other wires.
    IceShedding,
    /// The distance between the conductors, alike or in unequal wind.
    ConductorDistance,
    /// The ellipses of galloping wires against each other.
    Galloping,
    /// The shielding wires over the phases.
    Lightning,
    /// How far the wires swing out of the right of way.
    RightOfWay,
    /// The wires at their highest above the ground.
    WireHeight,
}

/// The structures rigid in the solve of the wires, in the words of `own`:
/// once, with the calculation level `line` asks for. Where it is not known
/// which way it is unsafe, that is said.
pub fn rigid_in(line: &Line, own: Own) -> String {
    let words = match own {
        // (The plan of 2026-11-15, §6.2: a conductor moved by the level
        // against a body drawn as it stands would not be consistent.)
        Own::StructureBody => {
            "arms and structures giving under the wires' pull, which moves the wires, the jumpers \
             and the strings against the structure's body; a distance can then be smaller than \
             shown. Safe: a margin on the distance"
        }
        Own::IceShedding => {
            "arms and structures giving under the pull of the iced wires. Unsafe: a wire that \
             then hangs lower can jump higher when its ice drops, and come nearer to the other \
             wires than computed. Where the structures give by different amounts the two can also \
             stay further apart: which of the two is not known without the structures' \
             flexibility. Safe: a margin on the rule's distance"
        }
        Own::ConductorDistance => {
            "arms and structures giving under the wires' pull. Unsafe: two wires whose points \
             give by different amounts can come nearer together than computed, and a wire that \
             then hangs lower has a larger sag, for which a code can ask a larger distance. They \
             can also be further apart: which of the two is not known without the structures' \
             flexibility. Safe: a margin on the distance required"
        }
        Own::Galloping => {
            "arms and structures giving under the wires' pull. Unsafe: a wire that then hangs \
             lower gallops in a larger ellipse where the parameters size it by the sag, and two \
             wires whose points give by different amounts can come nearer together than computed. \
             They can also be further apart: which of the two is not known without the \
             structures' flexibility. Safe: a margin on the distance required"
        }
        Own::Lightning => {
            "arms, peaks and structures giving under the wires' pull. Unsafe: a shielding wire \
             that then hangs lower, or moves aside from the phases, shields them less: a phase \
             can need a larger angle, or be exposed at a larger striking distance, than shown. A \
             phase that hangs lower as well is shielded better: which of the two weighs more is \
             not known without the structures' flexibility. Safe: a margin on the rule's angle or \
             striking distance"
        }
        Own::RightOfWay => {
            "arms and structures giving under the wires' pull and the wind. Unsafe: a slacker \
             wire swings out further, and a structure leaning across the line carries its wires \
             out with it: they can reach further out than shown. Safe: a margin to the edge of \
             the right of way"
        }
        Own::WireHeight => {
            "arms and structures giving under the wires' pull. Unsafe: a structure drawn over to \
             the harder pull tightens the wires on its other side, and structures that spring \
             back in a case with less pull than when the wires were strung tighten them too: a \
             wire then hangs higher than computed. Elsewhere it hangs lower, on the safe side \
             here: which of the two is not known without the structures' flexibility. Safe: a \
             margin on the limit"
        }
    };
    let level = if line.solver.structures.is_default() {
        String::new()
    } else {
        format!(
            "; the line asks for {}, not taken here{}",
            line.solver.structures.describe(),
            match own {
                Own::StructureBody => " until the structure body is drawn deflected",
                _ => " yet",
            }
        )
    };
    format!(
        "NOT ON THE SAFE SIDE: the structures rigid in the wire solve (calculation level \
         2){level}. Left out: {words}"
    )
}

/// What `check`'s results on `line` (as it was solved, with the local
/// conditions taken) leave out, each once: see the module. `library`: the
/// wire types (none: the caller says the bimetallic model's sag, where it
/// matters). `shapes`: its solved sections, of every weather case.
pub fn of<'a>(
    line: &Line,
    library: Option<&ohl_cables::Library>,
    shapes: impl IntoIterator<Item = &'a SectionShape>,
    check: Check<'_>,
) -> Vec<String> {
    let shapes: Vec<&SectionShape> = shapes.into_iter().collect();
    let mut out = Vec::new();
    if check.rigid {
        out.push(match check.own {
            Some(own) => rigid_in(line, own),
            None => crate::rigid_structures(line),
        });
    }
    if check.measures() {
        let solved = shapes.iter().map(|s| s.section.as_str()).collect();
        let on = |id: &str, at: &str| check.looks_at(&solved, id, at);
        out.extend(wire_note(line, check.finds, &on));
        out.extend(ohl_loads::jumper_notes::on_jumper_note(line));
    }
    if let Some(library) = library {
        out.extend(ohl_line::bimetallic_notes(line, library));
    }
    if check.forces {
        out.extend(lowest_tension(shapes.iter().copied()));
    }
    out.extend(low_factors(line));
    out.extend(missing_insulators(line));
    out.extend(strings_without_values(line));
    // Posts held rigid though they give a deflection (2026-12-28): what
    // checks forces takes the larger of both and says it itself.
    if !check.forces {
        out.extend(ohl_line::post::deflection::notes(line, false));
    }
    if let (Some(calcs), Some(library)) = (check.lowest, library) {
        out.extend(before_creep(line, library, calcs));
        out.extend(without_point_loads(line, calcs));
    }
    if !check.every_set {
        out.extend(one_set_only(line));
    }
    add(&mut out, of_shapes(shapes));
    out
}

/// [`of`] for the sections `on` of another line called `name`, whose wires a
/// check reads as targets, solved by `calcs`: each note with that line's
/// name before it. (That structures are taken as rigid is said once, with
/// the line checked.)
pub fn of_other_line(
    name: &str,
    line: &Line,
    library: &ohl_cables::Library,
    on: &dyn Fn(&str) -> bool,
    calcs: &[Calc],
) -> Vec<String> {
    let mut part = line.clone();
    part.sections.retain(|s| on(&s.id));
    let at: std::collections::HashSet<&str> = part
        .sections
        .iter()
        .flat_map(|s| s.points.iter().map(|p| p.structure.as_str()))
        .collect();
    part.structures.retain(|s| at.contains(s.id.as_str()));
    let check = Check {
        rigid: false,
        ..Check::below(calcs)
    };
    of(&part, Some(library), [], check)
        .into_iter()
        .map(|n| format!("{name}: {n}"))
        .collect()
}

/// Adds to `notes` those of `more` it does not hold yet.
pub fn add(notes: &mut Vec<String>, more: impl IntoIterator<Item = String>) {
    for n in more {
        if !notes.contains(&n) {
            notes.push(n);
        }
    }
}

/// "A, B and 3 more".
pub(crate) fn named<S: AsRef<str>>(of: &[S]) -> String {
    let mut out = of
        .iter()
        .take(NAMED)
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .join(", ");
    if of.len() > NAMED {
        out.push_str(&format!(" and {} more", of.len() - NAMED));
    }
    out
}

/// What the solved sections `shapes` say of themselves that a result made of
/// them must say too: every flag marked NOT ON THE SAFE SIDE, and a wire
/// beyond its stress-strain curves; each once with its sections. (Not the
/// spans past the knee point: the bimetallic note says it for the wire
/// type, [`lowest_tension`] for a check of forces; nor the lifted strings:
/// [`ohl_line::solve::lifted_notes`] says them with their weather cases.)
pub fn of_shapes<'a>(shapes: impl IntoIterator<Item = &'a SectionShape>) -> Vec<String> {
    let mut by_words: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for s in shapes {
        for f in &s.flags {
            // (The number of the span is not kept: its section is named.)
            let words = words_of(f);
            if words.starts_with(ohl_line::bimetallic::PAST_KNEE)
                || s.lifted.iter().any(|l| l.flag() == *f)
            {
                continue;
            }
            let curves = words.starts_with("stress-strain ");
            if !curves && !words.contains("NOT ON THE SAFE SIDE") {
                continue;
            }
            let words = if curves { BEYOND_CURVES } else { words }.to_owned();
            let of = by_words.entry(words).or_default();
            if !of.contains(&s.section.as_str()) {
                of.push(&s.section);
            }
        }
    }
    by_words
        .into_iter()
        .map(|(words, sections)| format!("{words} (section(s) {})", named(&sections)))
        .collect()
}

/// The words of flag `f` of a solved section, without the number of its span.
fn words_of(f: &str) -> &str {
    match f.strip_prefix("span ").and_then(|r| r.split_once(": ")) {
        Some((n, rest)) if n.parse::<usize>().is_ok() => rest,
        _ => f,
    }
}

/// The sections of `shapes` with a span past the knee point of its
/// bimetallic wire ([`ohl_line::bimetallic::past_knee_flag`]) for which
/// `not_safe_for` ("the tension", "the sag") is not on the safe side.
fn past_knee<'a>(
    shapes: impl IntoIterator<Item = &'a SectionShape>,
    not_safe_for: &str,
) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for s in shapes {
        let is = s.flags.iter().map(|f| words_of(f)).any(|f| {
            f.starts_with(ohl_line::bimetallic::PAST_KNEE)
                && f.contains(&format!("for {not_safe_for}"))
        });
        if is && !out.contains(&s.section.as_str()) {
            out.push(&s.section);
        }
    }
    out
}

/// The note of a check of tensions, strings or loads whose solved sections
/// `shapes` are past the knee point of their bimetallic wire with outer
/// strands that take compression: the tension is then the lowest of the
/// models, and the real one can be higher (2026-12-25; before, the string
/// checks said nothing, the wire tensions only that the sag is the largest).
pub fn lowest_tension<'a>(shapes: impl IntoIterator<Item = &'a SectionShape>) -> Option<String> {
    let sections = past_knee(shapes, "the tension");
    (!sections.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: section(s) {} past the knee point of their bimetallic wire in \
             a weather case, computed with outer strands that take compression. Left out: outer \
             strands gone slack (a bird cage), which leave the pull to the core. Unsafe: the \
             wires can then pull harder than computed, and load the strings and the structures \
             more. Safe: this check once more with the model Bird cage (Criteria › Bimetallic \
             conductor model, or the wire type's own), the worse of the two kept",
            named(&sections)
        )
    })
}

/// What the solved sections of several states (each its weather case and
/// its sections) say of themselves: the suspension strings the wire lifts,
/// one note for the run ([`ohl_line::solve::lifted_notes`], 2026-12-17),
/// and [`of_shapes`].
pub fn of_states<'a>(
    states: impl IntoIterator<Item = (&'a str, &'a [SectionShape])> + Clone,
) -> Vec<String> {
    let mut out = ohl_line::solve::lifted_notes(states.clone());
    out.extend(of_shapes(states.into_iter().flat_map(|(_, shapes)| shapes)));
    out
}

/// The note of the suspension strings the wire lifts in those of the
/// `solved` cases (each by a calculation) that a rule is checked in
/// (`checked`).
pub(crate) fn lifted_in(
    solved: &[(&str, Calc, &[SectionShape])],
    checked: impl Fn(&str, Calc) -> bool,
) -> Vec<String> {
    ohl_line::solve::lifted_notes(
        solved
            .iter()
            .filter(|(case, calc, _)| checked(case, *calc))
            .map(|(case, _, shapes)| (*case, *shapes)),
    )
}

/// Said of a section with a wire beyond its stress-strain curves.
const BEYOND_CURVES: &str = "NOT ON THE SAFE SIDE: a wire strained beyond the range its \
     stress-strain curves are given for: they are read on beyond it as they are, and the wire can \
     hang lower or pull harder than computed. Safe: the maker's curves up to that strain";

/// Every line naming the spans whose wind is lowered starts with this.
pub const LOW_WIND_PREFIX: &str = "NOT ON THE SAFE SIDE (local wind)";

/// Every line naming the spans whose ice is lowered starts with this.
pub const LOW_ICE_PREFIX: &str = "NOT ON THE SAFE SIDE (local ice)";

/// The spans of `line` whose local wind factor is below 1, in words:
/// "S1 spans 2–3 × 0.7, 5 × 0" per section, spans counted from 1, a run
/// of the same factor joined; at most `most` sections, then how many
/// more; none without any.
pub fn low_wind_spans(line: &Line, most: usize) -> Option<String> {
    low_spans(line, |s| &s.wind_factors, most)
}

/// [`low_wind_spans`] of the factors `of` gives of a section.
fn low_spans(
    line: &Line,
    of: impl Fn(&Section) -> &[ohl_line::SpanWind],
    most: usize,
) -> Option<String> {
    let num = |f: f64| {
        let t = format!("{f:.3}");
        t.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    let mut parts: Vec<String> = Vec::new();
    let mut more = 0;
    for sec in &line.sections {
        let mut low: Vec<(usize, f64)> = of(sec)
            .iter()
            .filter(|w| w.factor < 1.0)
            .map(|w| (w.span, w.factor))
            .collect();
        if low.is_empty() {
            continue;
        }
        if parts.len() >= most {
            more += 1;
            continue;
        }
        low.sort_by_key(|w| w.0);
        // Runs of consecutive spans with the same factor: (first, last,
        // factor).
        let mut runs: Vec<(usize, usize, f64)> = Vec::new();
        for (span, f) in low {
            match runs.last_mut() {
                Some(r) if r.1 + 1 == span && r.2 == f => r.1 = span,
                _ => runs.push((span, span, f)),
            }
        }
        let words: Vec<String> = runs
            .iter()
            .map(|&(a, b, f)| {
                if a == b {
                    format!("{} × {}", a + 1, num(f))
                } else {
                    format!("{}–{} × {}", a + 1, b + 1, num(f))
                }
            })
            .collect();
        let one = runs.len() == 1 && runs[0].0 == runs[0].1;
        parts.push(format!(
            "{} span{} {}",
            sec.id,
            if one { "" } else { "s" },
            words.join(", ")
        ));
    }
    if parts.is_empty() {
        return None;
    }
    let mut out = parts.join("; ");
    if more > 0 {
        out.push_str(&format!("; and {more} more section(s)"));
    }
    Some(out)
}

/// The notes of a check whose results a local wind or ice factor below 1
/// lowers: the spans named, what is left out, why it can be unsafe, what
/// makes it safe. `line` is the line the check computes on (with the
/// structures' local conditions on its spans when they are used). Empty
/// when no span has a factor below 1.
pub fn low_factors(line: &Line) -> Vec<String> {
    let wind = low_wind_spans(line, NAMED).map(|spans| {
        format!(
            "{LOW_WIND_PREFIX}: a local wind factor below 1 on {spans}. In every weather case \
             with wind these spans take less than the case's wind, so their blowout, the wire \
             tensions, the structure loads and the clearances are computed with the lower wind \
             (left out: the case's full wind there). Unsafe if the shelter is not there for \
             every wind direction and season, or is lost (trees felled, buildings removed). Safe \
             where a wind study of the site or the design code's terrain factor gives the factor."
        )
    });
    let ice = low_spans(line, |s| &s.ice_factors, NAMED).map(|spans| {
        format!(
            "{LOW_ICE_PREFIX}: a local ice factor below 1 on {spans}. In every weather case with \
             ice or snow on the wires these spans take less than the case's, so their sag, the \
             wire tensions, the structure loads and the clearances are computed with the lower \
             ice (left out: the case's full ice there). Unsafe if the site can ice as much as \
             the case, or if the design code allows no less. Safe where a study of the site \
             gives the factor and the code allows it."
        )
    });
    wind.into_iter().chain(ice).collect()
}

/// The strings of `line` (as resolved) naming an insulator assembly the
/// library does not have, and without a weight or a wind area of their own:
/// computed without them. (An assembly found gives every string a
/// stiffness.)
pub fn missing_insulators(line: &Line) -> Option<String> {
    let mut strings = Vec::new();
    let mut assemblies = std::collections::BTreeSet::new();
    for s in &line.structures {
        for x in &s.strings {
            let Some(i) = x.insulator.as_deref().filter(|i| !i.is_empty()) else {
                continue;
            };
            if x.stiffness.is_none() && (x.weight == 0.0 || x.wind_area == 0.0) {
                strings.push(format!("{} {}", s.id, x.label));
                assemblies.insert(i);
            }
        }
    }
    let assemblies: Vec<&str> = assemblies.into_iter().collect();
    (!strings.is_empty()).then(|| {
        format!(
            "NOT CHECKED, NOT ON THE SAFE SIDE: insulator assembly {} not in the library: the \
             sections and jumpers on the string(s) {} are not solved, so what they do is not in \
             this result. Safe: the library with the assembly, another one chosen at the strings, \
             or their own weight and wind area given",
            named(&assemblies),
            named(&strings)
        )
    })
}

/// The strings of `line` (as resolved) computed without a weight, and those
/// computed without a wind area: neither the string nor its insulator
/// assembly gives one, which the solve takes as zero. Not those whose
/// assembly the library lacks ([`missing_insulators`]: not solved), nor
/// the tension strings whose weight the solve estimates from where the
/// data puts them (a lone string at a dead end, not called a tension
/// string by its data).
///
/// Expected cost: linear in the strings and the sections (no solve).
pub fn strings_without_values(line: &Line) -> Vec<String> {
    let all = Valueless::of(line);
    let weight: Vec<&str> = all.weight.iter().map(|s| s.name.as_str()).collect();
    let wind: Vec<&str> = all.wind.iter().map(|s| s.name.as_str()).collect();
    // Those no wire hangs on swing nothing and lower nothing.
    let bare = |strings: &[StringNamed]| match strings.iter().filter(|s| !s.wire).count() {
        0 => String::new(),
        n if n == strings.len() => {
            " (no wire hangs on them: it matters for the loads on the structures only)".to_owned()
        }
        n => format!(
            " (no wire hangs on {n} of them: there it matters for the loads on the structures only)"
        ),
    };
    let weight = (!weight.is_empty()).then(|| {
        format!(
            "{NO_WEIGHT_PREFIX}: the string(s) {} have no weight and are computed as weighing \
             nothing{}. Left out: their own weight. Unsafe for the loads on the structures (too \
             small) and, at tension strings, for the clearances below (the real string droops \
             and the wires hang lower). A suspension string swings further than it will: unsafe \
             only where less swing is the worse case. Safe: the weight of the data sheet, at the \
             string or in its insulator assembly",
            named(&weight),
            bare(&all.weight)
        )
    });
    let wind = (!wind.is_empty()).then(|| {
        format!(
            "{NO_WIND_AREA_PREFIX}: the string(s) {} have no wind area and are computed as \
             standing out of the wind{}. Left out: the wind on them. Unsafe for the swing and for \
             the loads on the structures in every case with wind (both too small). Safe: the \
             wind area of the string (its length by its width, where the data sheet gives none), \
             at the string or in its insulator assembly",
            named(&wind),
            bare(&all.wind)
        )
    });
    weight.into_iter().chain(wind).collect()
}

/// The strings of a line computed without a value of their own
/// ([`strings_without_values`]).
struct Valueless {
    /// Without a weight.
    weight: Vec<StringNamed>,
    /// Without a wind area.
    wind: Vec<StringNamed>,
}

/// A string by name.
struct StringNamed {
    /// Its structure and its label.
    name: String,
    /// Its structure.
    structure: String,
    /// A tension string (called so, or at a dead end).
    tension: bool,
    /// A wire hangs on it (or on one it holds or is held by): it is in the
    /// solve of a section or of a jumper, not in the structure loads alone.
    wire: bool,
}

impl Valueless {
    fn of(line: &Line) -> Self {
        // The dead ends of the sections, found once ([`Line::is_dead_end`]
        // reads every section).
        let mut ends: std::collections::HashSet<(&str, u32)> = std::collections::HashSet::new();
        for s in &line.sections {
            for p in s.points.first().into_iter().chain(s.points.last()) {
                ends.insert((p.structure.as_str(), p.set));
            }
        }
        // The clamps the wires hang on: the sections' points and the jumpers'
        // ends by their sets, the jumpers' support clamps by their names.
        let mut sets: std::collections::HashSet<(&str, u32)> = std::collections::HashSet::new();
        let mut clamps: std::collections::HashSet<(&str, &str)> = std::collections::HashSet::new();
        for p in line.sections.iter().flat_map(|s| &s.points) {
            sets.insert((p.structure.as_str(), p.set));
        }
        for j in &line.jumpers {
            for p in [&j.from, &j.to].into_iter().filter_map(|e| e.point()) {
                sets.insert((p.structure.as_str(), p.set));
            }
            clamps.extend(
                (j.supports().iter())
                    .filter_map(|c| line.structure(c.structure_id(j)).zip(Some(c)))
                    .filter_map(|(s, c)| Some((s.id.as_str(), s.wire(&c.wire)?.label.as_str()))),
            );
        }
        let (mut weight, mut wind) = (Vec::new(), Vec::new());
        for s in &line.structures {
            for x in &s.strings {
                let named = x.insulator.as_deref().is_some_and(|i| !i.is_empty());
                if named && x.stiffness.is_none() {
                    continue;
                }
                if x.weight != 0.0 && x.wind_area != 0.0 {
                    continue;
                }
                let set = s.wire(&x.wire).and_then(|w| w.set);
                let end = set.is_some_and(|set| ends.contains(&(s.id.as_str(), set)));
                let estimated = !x.strain && end && s.strings_to(&x.wire).count() == 1;
                let of = || StringNamed {
                    name: format!("{} {}", s.id, x.label),
                    structure: s.id.clone(),
                    tension: x.strain || end,
                    wire: s.component(&x.wire).wires.iter().any(|&i| {
                        let w = &s.wires[i];
                        w.set
                            .is_some_and(|set| sets.contains(&(s.id.as_str(), set)))
                            || clamps.contains(&(s.id.as_str(), w.label.as_str()))
                    }),
                };
                if x.weight == 0.0 && !estimated {
                    weight.push(of());
                }
                if x.wind_area == 0.0 {
                    wind.push(of());
                }
            }
        }
        Self { weight, wind }
    }
}

/// How [`strings_without_values`] starts on the weight.
pub const NO_WEIGHT_PREFIX: &str = "STRINGS WITHOUT A WEIGHT, NOT ON THE SAFE SIDE";

/// How [`strings_without_values`] starts on the wind area.
pub const NO_WIND_AREA_PREFIX: &str = "STRINGS WITHOUT A WIND AREA, NOT ON THE SAFE SIDE";

/// Whether wire type `cable` stretches with time in the model it is
/// computed with (the condition after creep is not its initial one).
pub fn creeps(cable: &ohl_cables::Cable) -> bool {
    match cable.model {
        ohl_cables::CableModel::Nonlinear => std::iter::once(&cable.outer)
            .chain(&cable.core)
            .any(|c| c.stress_strain.as_ref().is_some_and(|p| p.creep.is_some())),
        _ => cable.creep_temperature_shift.is_some_and(|t| t > 0.0),
    }
}

/// The notes of a check of the lowest wire, solved by `calcs` (a rule's own
/// calculation, or none: the sections'), on wires before creep, and on
/// wires after creep whose type has no creep data (the same as before it).
pub fn before_creep(line: &Line, library: &ohl_cables::Library, calcs: &[Calc]) -> Vec<String> {
    let Creepless {
        initial,
        none,
        types,
    } = Creepless::of(line, library, |s| {
        calcs
            .iter()
            .map(|c| c.unwrap_or(s.calculation).condition)
            .collect()
    });
    let mut out = Vec::new();
    if !initial.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE: section(s) {} computed in the initial condition, before creep: \
             with the years the wires stretch and hang lower. Safe: the calculation Max Sag or \
             Creep for the section or the rule, with a wire type that gives its creep",
            named(&initial)
        ));
    }
    if !none.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE: section(s) {} computed after creep, but wire type {} gives no \
             creep data for its model: the same as before creep. Safe: the maker's creep data in \
             the wire library",
            named(&none),
            named(&types)
        ));
    }
    out
}

/// The notes of a check of the lowest wire, solved by `calcs` as
/// [`before_creep`], on the sections solved by ruling span whose spans carry
/// objects: that method leaves their loads out. In the words of
/// [`of_shapes`], which says it of the sections given solved (2026-12-28;
/// before, only of those).
pub fn without_point_loads(line: &Line, calcs: &[Calc]) -> Vec<String> {
    let by_rs = |s: &&Section| {
        let of = |c: &Calc| c.unwrap_or(s.calculation).method() == Method::Rs;
        calcs.iter().any(of)
    };
    (line.sections.iter().filter(by_rs))
        .filter_map(|s| {
            let left = ohl_line::solve::point_loads_left_out(s)?;
            Some(format!("{left} (section(s) {})", s.id))
        })
        .collect()
}

/// The sections of a line whose wires do not have their creep.
struct Creepless<'a> {
    /// Computed before creep.
    initial: Vec<&'a str>,
    /// After creep, of a wire type without creep data.
    none: Vec<&'a str>,
    /// Those wire types.
    types: Vec<String>,
}

impl<'a> Creepless<'a> {
    /// Each section computed in the conditions `asked` gives.
    fn of(
        line: &'a Line,
        library: &ohl_cables::Library,
        asked: impl Fn(&Section) -> Vec<Condition>,
    ) -> Self {
        let mut out = Self {
            initial: Vec::new(),
            none: Vec::new(),
            types: Vec::new(),
        };
        // (A route's own version of its wire type: that one's creep.)
        for (s, wire) in line.sections.iter().zip(line.route_wires().sections) {
            let asked = asked(s);
            if asked.contains(&Condition::Initial) {
                out.initial.push(&s.id);
            }
            let creep = asked
                .iter()
                .any(|c| matches!(c, Condition::Creep | Condition::MaxSag));
            if creep && library.get(&wire).is_some_and(|c| !creeps(c)) {
                out.none.push(&s.id);
                if !out.types.contains(&wire) {
                    out.types.push(wire);
                }
            }
        }
        out
    }
}

/// The note of the sections on routes of different parameters, solved under
/// one set only.
pub fn one_set_only(line: &Line) -> Option<String> {
    one_set_only_of(line, &|_| true)
}

/// The sections `on` says (by id) that are on routes of different
/// parameters.
fn on_several_sets<'a>(line: &'a Line, on: &dyn Fn(&str) -> bool) -> Vec<&'a str> {
    if !line.has_route_parameters() {
        return Vec::new();
    }
    line.parameter_sets()
        .several()
        .into_iter()
        .map(|k| line.sections[k].id.as_str())
        .filter(|id| on(id))
        .collect()
}

/// [`one_set_only`] of the sections `on` says (by id).
pub fn one_set_only_of(line: &Line, on: &dyn Fn(&str) -> bool) -> Option<String> {
    let several = on_several_sets(line, on);
    (!several.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: section(s) {} are on routes of different parameters (Criteria › \
             Parameters per route) and computed here under the first route's only: under another \
             route's the result can be worse. Safe: the wire clearances, the vertical and radial \
             clearances, the danger trees, the safety volumes, the right of way (`ohl clearance row`), the wire tensions, the string check, \
             the internal clearances, the thermal rating and the structure loads, which keep the \
             worst, or the check once per route's parameters",
            named(&several)
        )
    })
}

mod field;
pub use field::{FieldAt, of_field};

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_line::condition::Calculation;

    pub(crate) fn library() -> ohl_cables::Library {
        ohl_cables::Library::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap()
    }

    /// Two level spans of 300 m on fixed wire points, the middle one on a
    /// string of assembly "gone" (INVENTED).
    pub(crate) fn line() -> Line {
        Line::from_json(
            r#"{
  "format": "ohl-line", "version": 6, "name": "notes", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 27], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [300, 0, 30]}],
     "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0,
                  "insulator": "gone"}],
     "wires": [{"label": "W1", "position": [300, 0, 27], "set": 1}]},
    {"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [600, 0, 27], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1},
               {"structure": "T3", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}}]
}"#,
        )
        .unwrap()
    }

    /// A string whose assembly the library does not have is said, until its
    /// values are given (as the library gives them).
    #[test]
    fn a_string_without_its_assembly_is_said() {
        let mut line = line();
        let n = missing_insulators(&line).unwrap();
        assert!(n.contains("NOT ON THE SAFE SIDE") && n.contains("gone") && n.contains("T2 S1"));
        let x = &mut line.structures[1].strings[0];
        (x.weight, x.wind_area, x.stiffness) = (800.0, 0.5, Some(5e7));
        assert_eq!(missing_insulators(&line), None);
    }

    /// A jumper on a clamp hanging on strings, its load estimated: said with
    /// every check that measures from or to the wires, of the sections and
    /// structures it looks at; not with one of forces (its own notes say it).
    #[test]
    fn the_clamps_with_an_estimated_jumper_are_said() {
        let mut line = line();
        let jumper = r#"{"id": "J", "cable": "acsr-drake-26-7", "length": 6.0,
            "from": {"structure": "T2", "set": 1}, "to": {"structure": "T3", "set": 1}}"#;
        line.jumpers.push(serde_json::from_str(jumper).unwrap());
        let said = |check: Check<'_>| {
            let mut of = of(&line, None, [], check);
            of.retain(|n| n.contains("T2 set 1 (J)"));
            of.len()
        };
        let (on, off) = (["S"], ["other"]);
        let [on, off] = [on, off].map(|s| s.map(String::from).into_iter().collect());
        let (at, away) = (["T2"], ["T3"]);
        let [at, away] = [at, away].map(|s| s.map(String::from).into_iter().collect());
        let between = Check::BETWEEN;
        let with = |sections, structures| Check {
            sections,
            structures,
            ..between
        };
        assert_eq!(said(between), 1);
        assert_eq!(said(Check::below(&[None])), 1);
        assert_eq!(said(with(Some(&on), None)), 1);
        assert_eq!(said(with(Some(&off), None)), 0);
        assert_eq!(said(with(None, Some(&at))), 1);
        assert_eq!(said(with(None, Some(&away))), 0);
        assert_eq!(said(Check::FORCES), 0);
        // The heights of the wires: with a higher pull the worse one, and
        // measured.
        let heights = Check {
            forces: true,
            ..Check::own(Own::WireHeight)
        };
        assert_eq!(said(heights), 1);
        // Another line's wires, read as targets.
        let other = |on: &dyn Fn(&str) -> bool| {
            of_other_line("X", &line, &library(), on, &[None])
                .iter()
                .filter(|n| n.starts_with("X: NOT ON THE SAFE SIDE for a distance"))
                .count()
        };
        assert_eq!((other(&|s| s == "S"), other(&|_| false)), (1, 0));
    }

    /// A string without a weight or a wind area is taken as zero: said with
    /// every check, each on its own, until the value is given. Not where the
    /// assembly is missing (said so), nor for the weight of a lone string at
    /// a dead end, which the solve estimates.
    #[test]
    fn a_string_without_a_weight_or_a_wind_area_is_said() {
        let mut line = line();
        assert!(strings_without_values(&line).is_empty(), "assembly missing");
        line.structures[1].strings[0].insulator = None;
        let n = strings_without_values(&line);
        assert_eq!(n.len(), 2, "{n:?}");
        assert!(n[0].starts_with(NO_WEIGHT_PREFIX) && n[1].starts_with(NO_WIND_AREA_PREFIX));
        for n in &n {
            assert!(n.contains("NOT ON THE SAFE SIDE") && n.contains("T2 S1"));
            assert!(n.contains("Left out:") && n.contains("Unsafe") && n.contains("Safe:"));
        }
        for check in [Check::BETWEEN, Check::FORCES, Check::below(&[None])] {
            let all = of(&line, Some(&library()), [], check);
            assert!(n.iter().all(|n| all.contains(n)), "{all:?}");
        }
        // An assembly of the library that gives none is said as well.
        let x = &mut line.structures[1].strings[0];
        (x.insulator, x.stiffness) = (Some("zero".into()), Some(5e7));
        assert_eq!(strings_without_values(&line), n);
        line.structures[1].strings[0].weight = 800.0;
        assert_eq!(strings_without_values(&line), n[1..]);
        line.structures[1].strings[0].wind_area = 0.5;
        assert!(strings_without_values(&line).is_empty());

        // At a dead end: the weight is estimated, unless the string is
        // called a tension string.
        let mut end = line.structures[1].strings[0].clone();
        (end.weight, end.wind_area) = (0.0, 0.5);
        line.structures[0].strings = vec![end.clone()];
        assert!(strings_without_values(&line).is_empty());
        line.structures[0].strings[0].strain = true;
        let n = strings_without_values(&line);
        assert_eq!(n.len(), 1, "{n:?}");
        assert!(n[0].starts_with(NO_WEIGHT_PREFIX) && n[0].contains("T1 S1"));
        // Two strings to the clamp: not estimated.
        line.structures[0].strings[0].strain = false;
        end.label = "S2".into();
        line.structures[0].strings.push(end);
        let n = strings_without_values(&line);
        assert!(n[0].contains("T1 S1, T1 S2") && !n[0].contains("no wire hangs"));

        // Strings no wire hangs on (2026-12-27): only the loads on the
        // structures have them, and what the field is computed from does not.
        line.sections.clear();
        let n = strings_without_values(&line);
        assert!(n[0].contains("(no wire hangs on them: "), "{n:?}");
        assert!(Valueless::of(&line).weight.iter().all(|s| !s.wire));
    }

    /// The structures rigid in the words of a check that measures no
    /// clearance below the wires: what is left out, which way it is unsafe
    /// (or that this is not known), what makes it safe; once, with the level
    /// the line asks for.
    #[test]
    fn the_structures_rigid_in_a_checks_own_words() {
        let mut line = line();
        let own = [
            Own::StructureBody,
            Own::IceShedding,
            Own::ConductorDistance,
            Own::Galloping,
            Own::Lightning,
            Own::RightOfWay,
            Own::WireHeight,
        ];
        for level in [
            ohl_line::StructuresInSolve::Rigid,
            ohl_line::StructuresInSolve::Linear,
            ohl_line::StructuresInSolve::Full,
        ] {
            line.solver.structures = level;
            for o in own {
                let notes = of(&line, Some(&library()), [], Check::own(o));
                let said: Vec<_> = notes.iter().filter(|n| n.contains("rigid")).collect();
                let [n] = said[..] else {
                    panic!("{o:?}: {notes:?}");
                };
                assert!(n.starts_with("NOT ON THE SAFE SIDE: the structures rigid"));
                assert!(n.contains("Left out: ") && n.contains("Safe: "), "{n}");
                assert!(!n.contains("clearance below"), "{n}");
                assert_eq!(n.contains("the line asks for"), !level.is_default(), "{n}");
                assert_eq!(n.contains(level.describe()), !level.is_default(), "{n}");
                let open = !matches!(o, Own::StructureBody | Own::RightOfWay);
                assert_eq!(n.contains("not known"), open, "{o:?}: {n}");
            }
        }
        let words: std::collections::BTreeSet<_> = own.map(|o| rigid_in(&line, o)).into();
        assert_eq!(words.len(), own.len(), "each its own");
    }

    /// The objects a ruling-span solve leaves out are said by the section's
    /// own calculation or a rule's, once beside the solved section's words.
    #[test]
    fn point_loads_left_out_by_the_ruling_span_are_said() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let rs = ohl_line::condition::Calculation::INITIAL_RS;
        assert!(without_point_loads(&line, &[None]).is_empty());
        let by_rule = without_point_loads(&line, &[None, Some(rs)]);
        assert_eq!(by_rule.len(), 1, "{by_rule:?}");
        assert!(by_rule[0].contains("point loads (L1: 55 N down)"));
        assert!(by_rule[0].ends_with("(section(s) S1)"), "{by_rule:?}");
        line.sections.iter_mut().for_each(|s| s.calculation = rs);
        assert_eq!(without_point_loads(&line, &[None]), by_rule);
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let case = ohl_weather::WeatherCase::still(
            "hot",
            ohl_core::units::Temperature::from_celsius(80.0),
        );
        let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library, &case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let all = of(&line, Some(&library), &shapes, Check::below(&[None]));
        let said = all.iter().filter(|n| n.contains("point loads")).count();
        assert_eq!(said, 1, "{all:?}");
    }

    /// Before creep is said of a check of the lowest wire, by the section's
    /// or the rule's calculation; after creep only of a wire type without
    /// creep data.
    #[test]
    fn a_wire_before_creep_is_said() {
        let (line, library) = (line(), library());
        let initial = before_creep(&line, &library, &[None]);
        assert_eq!(initial.len(), 1, "{initial:?}");
        assert!(initial[0].contains("before creep"), "{initial:?}");
        let crept = before_creep(&line, &library, &[Some(Calculation::CREEP_FE)]);
        let has = creeps(library.get("acsr-drake-26-7").unwrap());
        assert_eq!(crept.is_empty(), has, "{crept:?}");
        // A route's own version of the type is the one named.
        let (mut routes, mut library) = (line.clone(), library.clone());
        let text = "[[cable]]\nid = \"acsr-drake-26-7__2\"\nname = \"own\"\nkind = \"acsr\"\n\
                    diameter = \"28 mm\"\nmass_per_length = \"1.6 kg/m\"\n\
                    rated_tensile_strength = \"130 kN\"\n\
                    outer = { area = \"400 mm²\", modulus = \"55 GPa\", \
                    thermal_expansion = 23.0e-6 }\n";
        let at = std::path::Path::new("own.ohlw");
        library.add_toml(at, text).unwrap();
        assert!(library.skipped().is_empty(), "{:?}", library.skipped());
        let entry = [("acsr-drake-26-7".into(), "acsr-drake-26-7__2".into())].into();
        routes.route_libraries = std::sync::Arc::new(ohl_line::route_libraries::RouteLibraries {
            sets: vec![ohl_line::route_libraries::RouteLibrary {
                entries: [("cables".into(), entry)].into(),
                ..Default::default()
            }],
            own: 1,
            ..Default::default()
        });
        let own = before_creep(&routes, &library, &[Some(Calculation::CREEP_FE)]);
        assert!(own[0].contains("acsr-drake-26-7__2"), "{own:?}");
        // Not for a distance between wires.
        let between = of(&line, Some(&library), [], Check::BETWEEN);
        assert!(!between.iter().any(|n| n.contains("creep")), "{between:?}");
        assert_eq!(between[0], crate::rigid_structures(&line));
        assert_ne!(
            of(&line, Some(&library), [], Check::FORCES).first(),
            between.first()
        );
    }

    /// Past the knee point with outer strands that take compression, a check
    /// of forces says that the tension can be higher; a check of a distance
    /// does not, nor one computed as a bird cage.
    #[test]
    fn a_check_of_forces_says_the_lowest_tension() {
        use ohl_cables::mechanics::OuterState;
        let (mut line, library) = (line(), library());
        line.structures[1].strings[0].stiffness = Some(5e7);
        let case = ohl_weather::WeatherCase::still(
            "invented",
            ohl_core::units::Temperature::from_celsius(40.0),
        );
        let mut shape = ohl_line::solve::solve_line(&line, &library, &case)
            .remove(0)
            .unwrap();
        let mut said = |state, check| {
            shape.flags = ohl_line::bimetallic::past_knee_flag(1, state)
                .into_iter()
                .collect();
            of(&line, None, [&shape], check)
                .into_iter()
                .filter(|n| n.contains("past the knee point"))
                .collect::<Vec<_>>()
        };
        for state in [OuterState::Compression(1e6), OuterState::AtLimit(1e6)] {
            let n = said(state, Check::FORCES);
            assert_eq!(n.len(), 1, "{state:?}: {n:?}");
            assert!(n[0].starts_with("NOT ON THE SAFE SIDE: section(s) S "));
            assert!(n[0].contains("Left out:") && n[0].contains("Safe:"));
            assert!(said(state, Check::BETWEEN).is_empty());
        }
        assert!(said(OuterState::Slack, Check::FORCES).is_empty());
        assert!(said(OuterState::Tension, Check::FORCES).is_empty());
    }

    /// A local factor below 1 on the ice is said as the wind's is.
    #[test]
    fn low_ice_is_said_as_low_wind_is() {
        let mut line = line();
        assert!(low_factors(&line).is_empty());
        let half = ohl_line::SpanWind {
            span: 1,
            factor: 0.5,
        };
        line.sections[0].ice_factors = vec![half];
        let n = low_factors(&line);
        assert_eq!(n.len(), 1, "{n:?}");
        assert!(
            n[0].starts_with(LOW_ICE_PREFIX) && n[0].contains("S span 2 × 0.5"),
            "{n:?}"
        );
        line.sections[0].wind_factors = vec![half];
        assert!(low_factors(&line)[0].starts_with(LOW_WIND_PREFIX));
    }
}
