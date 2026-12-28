// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jump of a line's section when its ice drops: how high each span
//! comes, and how hard the wire and each string pull.

use ohl_cables::Cable;
use ohl_core::budget::Budget;
use ohl_line::solve::SpanCases;
use ohl_line::{Line, Section};

use crate::chain::V3;
use crate::follow::{Followed, NoResult, PERIODS, follow_beside};
use crate::near::{Beside, Nearest};
use crate::section::{ObjectIce, Places, Prepared, Stretch, prepare};

/// A damping of the user's own.
#[derive(Debug, Clone, PartialEq)]
pub struct Damping {
    /// The share of the critical damping at the slowest swing (0.01: 1 %);
    /// faster swings are damped less.
    pub share: f64,
    /// Where the value comes from.
    pub source: String,
}

/// How a jump is calculated.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// None: no damping, the jump the highest.
    pub damping: Option<Damping>,
    /// What the wire does when stretched.
    pub stretch: Stretch,
    /// What the ice on the objects of a span that sheds does.
    pub objects: ObjectIce,
    /// The clamps of dead ends held where they are.
    pub held_ends: bool,
}

/// One span over time.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanJump {
    /// It shed its ice.
    pub shed: bool,
    /// The wire at the drop, at even shares of its length.
    pub iced: Vec<V3>,
    /// The same places at rest after the drop.
    pub rest: Vec<V3>,
    /// The highest each came, m, and when, s after the drop. This, the
    /// rise and the pulls hold the change from half as many bars on top
    /// ([`Followed::rise_more`]).
    pub highest: Vec<(f64, f64)>,
    /// The farthest each came from where it was, in plan, m, and when, s
    /// after the drop: as calculated, without the change on top.
    pub sideways: Vec<(f64, f64)>,
    /// The greatest rise, m.
    pub rise: f64,
    /// Where: the share of the span's wire.
    pub rise_at: f64,
    /// When, s after the drop.
    pub rise_time: f64,
    /// The greatest rise at rest after the drop, m.
    pub rise_at_rest: f64,
    /// The wire's largest pull with the ice, N (one wire).
    pub pull_iced: f64,
    /// Its largest pull over time, N (one wire), and when, s after the
    /// drop. None: it did not prove itself ([`Followed::pull_proven`]).
    pub pull: Option<(f64, f64)>,
    /// The wire went slack somewhere at some time.
    pub slack: bool,
}

/// One string over time.
#[derive(Debug, Clone, PartialEq)]
pub struct StringPull {
    /// Its structure.
    pub structure: String,
    /// Its label there.
    pub label: String,
    /// The section's point it is at.
    pub point: usize,
    /// It holds a dead end.
    pub dead_end: bool,
    /// Its pull with the ice, N (the whole phase's).
    pub iced: f64,
    /// Its largest pull over time. None: it did not prove itself.
    pub most: Option<StringPeak>,
    /// It went slack at some time.
    pub slack: bool,
}

/// The largest pull of a string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StringPeak {
    /// N (the whole phase's).
    pub pull: f64,
    /// Its force on what it hangs on then, N (the whole phase's).
    pub force: V3,
    /// When, s after the drop.
    pub time: f64,
}

/// How the calculation proved itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Proof {
    /// Bars in the longest span.
    pub bars: usize,
    /// How much the greatest rise changed from half as many, a share.
    pub change: f64,
    /// How much a pull changed at most, a share of the largest.
    pub pull_change: f64,
    /// The energy gained or lost, a share of the largest energy of motion.
    pub energy: f64,
    /// The time step, s.
    pub step: f64,
    /// How much a distance asked changed at most, m.
    pub nearest_change: f64,
    /// How long it was followed, s.
    pub seconds: f64,
    /// The same in slowest periods.
    pub periods: f64,
    /// How much higher it came in the second half of the time, a share.
    pub late: f64,
    /// How much harder it pulled in the second half of the time, a share.
    pub late_pull: f64,
    /// How far the wire at rest after the drop is from the line's own solve,
    /// m, at most.
    pub rest_off: f64,
}

/// The jump of a section.
#[derive(Debug, Clone, PartialEq)]
pub struct Jump {
    /// The section.
    pub section: String,
    /// Its spans.
    pub spans: Vec<SpanJump>,
    /// Its strings.
    pub strings: Vec<StringPull>,
    /// The calculation's own checks.
    pub proof: Proof,
    /// The nearest its spans came to what was asked, in the order asked,
    /// in the line's places. The distances are less what the wire can move
    /// between two looks, and less what a division twice as fine still
    /// changed.
    pub nearest: Vec<Nearest>,
    /// What to know of the result.
    pub notes: Vec<String>,
}

/// The jump of `section` when the ice of `iced` falls to that of `after`
/// (the same weather but for the ice of the spans that shed).
///
/// Only a run that kept its energy, and whose result stayed with shorter
/// bars, gives numbers; else the reason ([`NoResult`]). Exit clause:
/// `budget`, asked every few hundred steps of every run.
pub fn jump(
    line: &Line,
    section: &Section,
    cable: &Cable,
    iced: &SpanCases,
    after: &SpanCases,
    options: &Options,
    budget: &Budget,
) -> Result<Jump, NoResult> {
    let prepared = prepare(line, section, cable, iced, after, options, budget)?;
    jump_of(&prepared, options, budget)
}

/// The jump of a prepared section.
pub fn jump_of(prepared: &Prepared, options: &Options, budget: &Budget) -> Result<Jump, NoResult> {
    jump_beside(prepared, options, &[], budget)
}

/// The jump of a prepared section, and the nearest its spans come to what
/// stands `beside` them (the wires at rest around it; the places as the
/// line gives them).
pub fn jump_beside(
    prepared: &Prepared,
    options: &Options,
    beside: &[Beside<'_>],
    budget: &Budget,
) -> Result<Jump, NoResult> {
    let share = match &options.damping {
        None => 0.0,
        Some(d) if !(d.share >= 0.0 && d.share < 1.0) => {
            return Err(NoResult::Refused(format!(
                "a damping of {} of the critical one cannot be used. Give a share from 0 to \
                 below 1",
                d.share
            )));
        }
        Some(d) if d.source.trim().is_empty() => {
            return Err(NoResult::Refused(
                "the damping has no source. Say where its value comes from, or leave it empty \
                 (no damping, the jump the highest)"
                    .into(),
            ));
        }
        Some(d) => d.share,
    };
    if !prepared.shed().contains(&true) {
        return Err(NoResult::Refused(format!(
            "section {}: no span sheds ice. Choose a case with ice",
            prepared.iced.section
        )));
    }
    let make = |bars: usize| {
        prepared
            .chain(bars, options.held_ends, budget)
            .map(|p| p.ready)
    };
    // The chain's places are the line's less the origin.
    let measured: Vec<_> = beside
        .iter()
        .map(|b| {
            move |i, j| {
                let (d, [on, there]) = (b.distance)(prepared.place(i), prepared.place(j));
                (d, [on, there].map(|p| prepared.back_in_place(p)))
            }
        })
        .collect();
    let beside: Vec<Beside<'_>> = beside
        .iter()
        .zip(&measured)
        .map(|(b, distance)| Beside {
            span: b.span,
            distance,
        })
        .collect();
    let followed = follow_beside(make, share, &PERIODS, &beside, budget)?;
    let places = prepared.chain(followed.bars, options.held_ends, budget)?;
    Ok(result(prepared, options, &followed, &places))
}

/// The most bars of a shape kept to be drawn: a finer one is thinned (every
/// distance of every calculation of a section has its own).
const DRAWN: usize = 64;

/// The wire `nodes` in at most [`DRAWN`] bars, by its nodes' number.
fn thinned(nodes: &[V3]) -> Vec<V3> {
    let bars = nodes.len().saturating_sub(1);
    if bars <= DRAWN {
        return nodes.to_vec();
    }
    (0..=DRAWN)
        .map(|k| {
            let (i, rest) = (k * bars / DRAWN, k * bars % DRAWN);
            let (a, b) = (nodes[i], nodes[(i + 1).min(bars)]);
            let u = rest as f64 / DRAWN as f64;
            [0, 1, 2].map(|c| a[c] + u * (b[c] - a[c]))
        })
        .collect()
}

fn result(prepared: &Prepared, options: &Options, run: &Followed, places: &Places) -> Jump {
    let (start, moved) = (&run.ready.start, &run.seen);
    let bundle = prepared.bundle();
    let shed = prepared.shed();
    let at_first = run.ready.chain.pulls(start);
    let biggest = |of: &mut dyn Iterator<Item = (usize, f64)>| {
        of.fold((0, f64::NEG_INFINITY), |m, x| if x.1 > m.1 { x } else { m })
    };
    let spans: Vec<SpanJump> = places
        .spans
        .iter()
        .enumerate()
        .map(|(k, nodes)| {
            let rises = |to: &dyn Fn(usize) -> f64| {
                biggest(
                    &mut nodes
                        .iter()
                        .enumerate()
                        .map(|(i, &n)| (i, to(n) - start[n][2])),
                )
            };
            let (i, rise) = rises(&|n| moved.highest[n].value);
            // What a still finer division may add.
            let more = if rise > 0.0 {
                run.rise_more[k] / rise
            } else {
                0.0
            };
            let (_, rise_at_rest) = rises(&|n| places.rest[n][2]);
            let bars = &run.ready.pulls[k];
            let (b, pull) = biggest(&mut bars.iter().map(|&b| (b, moved.pulls[b].value)));
            let (_, pull_iced) = biggest(&mut bars.iter().map(|&b| (b, at_first[b])));
            SpanJump {
                shed: shed[k],
                iced: nodes.iter().map(|&n| prepared.place(start[n])).collect(),
                rest: nodes
                    .iter()
                    .map(|&n| prepared.place(places.rest[n]))
                    .collect(),
                highest: nodes
                    .iter()
                    .map(|&n| {
                        let h = moved.highest[n];
                        let z = h.value + more * (h.value - start[n][2]);
                        (prepared.place([0.0, 0.0, z])[2], h.time)
                    })
                    .collect(),
                sideways: nodes
                    .iter()
                    .map(|&n| (moved.sideways[n].value, moved.sideways[n].time))
                    .collect(),
                rise: rise + run.rise_more[k],
                rise_at: i as f64 / (nodes.len() - 1) as f64,
                rise_time: moved.highest[nodes[i]].time,
                rise_at_rest,
                pull_iced,
                pull: run
                    .pull_proven
                    .then_some((pull + run.pull_more[k], moved.pulls[b].time)),
                slack: bars.iter().any(|&b| moved.slack[b]),
            }
        })
        .collect();
    let mut strings = Vec::new();
    // (The strings' pulls come after the spans' in the list.)
    let mut more = run.pull_more[places.spans.len()..].iter();
    for (point, (bars, names)) in places.strings.iter().zip(prepared.strings()).enumerate() {
        for (&b, (structure, label, dead_end)) in bars.iter().zip(names) {
            let more = more.next().copied().unwrap_or(0.0);
            let pull = (moved.pulls[b].value + more) * bundle;
            // From its top to its bottom.
            let d = moved.directions[b];
            strings.push(StringPull {
                structure: structure.into(),
                label: label.into(),
                point,
                dead_end,
                iced: at_first[b] * bundle,
                most: run.pull_proven.then_some(StringPeak {
                    pull,
                    force: [d[0] * pull, d[1] * pull, d[2] * pull],
                    time: moved.pulls[b].time,
                }),
                slack: moved.slack[b],
            });
        }
    }
    let proof = Proof {
        bars: run.bars,
        change: run.change,
        pull_change: run.pull_change,
        nearest_change: run.nearest_more.iter().copied().fold(0.0, f64::max),
        energy: moved.energy_error,
        step: run.time_step,
        seconds: moved.seconds,
        periods: run.periods,
        late: run.late,
        late_pull: run.late_pull,
        rest_off: prepared.rest_off(places).into_iter().fold(0.0, f64::max),
    };
    Jump {
        section: prepared.iced.section.clone(),
        notes: crate::notes::notes(prepared, options, &spans, &proof),
        nearest: run
            .nearest
            .iter()
            .zip(&run.nearest_more)
            .map(|(n, more)| Nearest {
                distance: (n.distance - more).max(0.0),
                time: n.time,
                places: n.places.map(|p| prepared.place(p)),
                at: n.at,
                shape: thinned(&n.shape)
                    .into_iter()
                    .map(|p| prepared.place(p))
                    .collect(),
            })
            .collect(),
        spans,
        strings,
        proof,
    }
}
