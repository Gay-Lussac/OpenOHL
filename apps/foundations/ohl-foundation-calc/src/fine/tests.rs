// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The same poles, piles and frames divided ever finer.

use super::Fine;
use crate::beam::{Beam, GAUSS, Head, Solved, Stretch};
use crate::bending::bend_in;
use crate::frame::{self, Base, Bed, Corner, Frame, Pulled};
use crate::group::{self, Group, Pile};
use crate::methods::both;
use std::time::Instant;

const NONE: Head = Head {
    force: 0.0,
    moment: 0.0,
};

/// A pole or a pile and what pushes at its head.
#[derive(Clone)]
struct Pole {
    name: String,
    beam: Beam,
    head: Head,
}

const WHAT: [&str; 6] = [
    "shift",
    "lean",
    "moment",
    "shear",
    "shear below",
    "depth of the moment",
];

fn stretch(from: f64, to: f64, ei: f64, springs: [f64; 2], limits: [f64; 2]) -> Stretch {
    Stretch {
        from,
        to,
        bending: [ei; 2],
        springs,
        limits: Some(limits),
    }
}

impl Pole {
    fn seen(&self, fine: Fine) -> Option<[f64; 6]> {
        let s = self.beam.solve_yielding_in([self.head, NONE], fine).ok()?;
        let at = |z: f64| s.at(z, self.head);
        let top = at(0.0);
        let (depth, moment) = s.largest(|z| at(z).moment.abs());
        Some([
            top.shift,
            top.lean,
            moment,
            s.largest(|z| at(z).shear.abs()).1,
            s.largest(|z| 0.0 - at(z).shear).1,
            depth,
        ])
    }

    fn times(&self, k: f64) -> Self {
        let mut out = self.clone();
        out.head.force *= k;
        out.head.moment *= k;
        out
    }

    /// The most times its load it holds, up to a shift of a tenth of its
    /// length.
    fn holds(&self, fine: Fine) -> f64 {
        let ok = |k: f64| {
            (self.times(k).seen(fine)).is_some_and(|s| s[0].abs() < 0.1 * self.beam.length())
        };
        let (mut low, mut high) = (0.0, 1.0);
        while ok(high) && high < 1e9 {
            (low, high) = (high, 2.0 * high);
        }
        if low == 0.0 {
            low = high;
            while !ok(low) {
                (low, high) = (0.5 * low, low);
                if low < 1e-9 {
                    return 0.0;
                }
            }
        }
        for _ in 0..16 {
            let mid = 0.5 * (low + high);
            if ok(mid) { low = mid } else { high = mid }
        }
        low
    }
}

/// Grounds: a name, and from the bending stiffness, the length and the width
/// the stretches.
fn grounds(ei: f64, long: f64, wide: f64) -> Vec<(&'static str, Vec<Stretch>)> {
    let free = (1.5 * wide).min(0.4 * long);
    let clay = |k: f64, c: f64| {
        vec![
            stretch(0.0, free, ei, [k * wide; 2], [0.0; 2]),
            stretch(free, long, ei, [k * wide; 2], [9.0 * c * wide; 2]),
        ]
    };
    let sand = |n: f64| {
        let most = 3.0 * 3.7 * 19e3 * wide;
        vec![stretch(
            0.0,
            long,
            ei,
            [0.0, n * long * wide],
            [0.0, most * long],
        )]
    };
    let layer = |at: f64, thick: f64, soft: [f64; 2], hard: [f64; 2]| {
        let of = |v: f64| [v * wide; 2];
        vec![
            stretch(0.0, at * long, ei, of(soft[0]), of(soft[1])),
            stretch(at * long, at * long + thick, ei, of(hard[0]), of(hard[1])),
            stretch(at * long + thick, long, ei, of(soft[0]), of(soft[1])),
        ]
    };
    vec![
        ("soft clay", clay(3e6, 15e3)),
        ("stiff clay", clay(60e6, 150e3)),
        ("loose sand", sand(5e6)),
        ("dense sand", sand(40e6)),
        ("rock", clay(4e9, 3e6)),
        (
            "thin hard layer",
            layer(0.3, 0.01 * long, [3e6, 90e3], [4e9, 9e6]),
        ),
        (
            "thin soft layer",
            layer(0.1, 0.02 * long, [60e6, 9e5], [1e6, 3e4]),
        ),
        ("soft on rock", {
            let mut s = clay(3e6, 15e3);
            let last = s.len() - 1;
            s[last].to = 0.8 * long;
            s.push(stretch(
                0.8 * long,
                long,
                ei,
                [4e9 * wide; 2],
                [27e6 * wide; 2],
            ));
            s
        }),
    ]
}

/// Poles and piles from short and stiff to long and slender; the load 1 kN
/// at so many metres above.
fn poles() -> Vec<Pole> {
    let kinds = [
        ("concrete pole 0.5 m, 2.5 m deep", 90e6, 2.5, 0.5),
        ("steel pole 1 m, 6 m deep", 600e6, 6.0, 1.0),
        ("wood pole 0.25 m, 2 m deep", 2e6, 2.0, 0.25),
        ("narrow steel pole 0.2 m, 6 m deep", 4e6, 6.0, 0.2),
        ("cased micropile 9 m", 1.2e6, 9.0, 0.2),
        ("micropile 20 m, its bar alone", 25e3, 20.0, 0.15),
    ];
    let mut out = Vec::new();
    for (kind, ei, long, wide) in kinds {
        for (ground, stretches) in grounds(ei, long, wide) {
            for arm in [0.0, 12.0] {
                for push in [0.0, 0.3, 0.8] {
                    // (Of what buckles a free head on the softest.)
                    let soft = (stretches.iter()).flat_map(|s| s.springs).sum::<f64>()
                        / (2.0 * stretches.len() as f64);
                    let down = push * (soft * ei).sqrt().min(ei * 2.4 / (long * long));
                    out.push(Pole {
                        name: format!("{kind}, {ground}, arm {arm} m, push {push}"),
                        beam: Beam {
                            stretches: stretches.clone(),
                            down,
                        },
                        head: Head {
                            force: 1e3,
                            moment: 1e3 * arm,
                        },
                    });
                }
            }
        }
    }
    out
}

/// On two threads.
fn spread<T: Sync, R: Send>(all: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(at) = all.get(k) else { return };
                    let r = f(at);
                    done.lock().unwrap().push((k, r));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

const TIMES: [f64; 6] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];

/// The lowest and the highest of what each step leaves, with whose.
#[derive(Clone, Default)]
struct Ends(Vec<(f64, String)>);

impl Ends {
    fn add(&mut self, off: f64, name: &str) {
        self.0.push((off, name.to_owned()));
    }

    fn say(&mut self) -> String {
        self.0.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (Some(a), Some(b)) = (self.0.first(), self.0.last()) else {
            return "none".into();
        };
        let mut size: Vec<f64> = self.0.iter().map(|v| v.0.abs()).collect();
        size.sort_by(f64::total_cmp);
        let above = |most: f64| size.iter().filter(|v| **v > most).count();
        format!(
            "{:+.4} % ({}) … {:+.4} % ({}); half below {:.5} %, over 0.1 %: {}, over 0.5 %: {} of {}",
            100.0 * a.0,
            a.1,
            100.0 * b.0,
            b.1,
            100.0 * size[size.len() / 2],
            above(1e-3),
            above(5e-3),
            size.len()
        )
    }
}

/// Values of one case at every fineness, against the finest.
struct Table<const N: usize> {
    what: [&'static str; N],
    steps: Vec<(String, [Ends; N])>,
    orders: Vec<f64>,
    flips: Vec<String>,
}

impl<const N: usize> Table<N> {
    fn new(what: [&'static str; N], steps: &[Fine]) -> Self {
        Self {
            what,
            steps: (steps.iter())
                .map(|f| {
                    (
                        format!("elements × {}, rounds to × {}", f.times, f.near),
                        std::array::from_fn(|_| Ends::default()),
                    )
                })
                .collect(),
            orders: Vec::new(),
            flips: Vec::new(),
        }
    }

    /// `best`: the finest; `over`: what each is held against.
    fn add(
        &mut self,
        name: &str,
        seen: &[Option<[f64; N]>],
        best: Option<[f64; N]>,
        over: [f64; N],
    ) {
        for (k, s) in seen.iter().enumerate() {
            match (s, best) {
                (Some(s), Some(b)) => {
                    for i in 0..N {
                        if over[i] > 0.0 {
                            self.steps[k].1[i].add((s[i] - b[i]) / over[i], name);
                        }
                    }
                }
                (None, None) => {}
                (s, _) => self.flips.push(format!(
                    "{name}: {} at step {k}, the finest the other way",
                    if s.is_some() { "an answer" } else { "none" }
                )),
            }
        }
    }

    fn say(&mut self, title: &str) {
        println!("\n=== {title}");
        for (step, ends) in &mut self.steps {
            println!("{step}");
            for (what, e) in self.what.iter().zip(ends) {
                println!("    {what}: {}", e.say());
            }
        }
        self.orders.sort_by(f64::total_cmp);
        if let (Some(a), Some(b)) = (self.orders.first(), self.orders.last()) {
            println!(
                "order seen: {a:.1} … {b:.1}, the middle one {:.1}, of {}",
                self.orders[self.orders.len() / 2],
                self.orders.len()
            );
        }
        println!("flips: {}", self.flips.len());
        for f in self.flips.iter().take(12) {
            println!("    {f}");
        }
    }
}

fn steps() -> Vec<Fine> {
    (TIMES.iter())
        .map(|times| Fine {
            times: *times,
            near: 0.01,
        })
        .chain([1.0, 0.1].map(|near| Fine { times: 1.0, near }))
        .collect()
}

/// A study, not a check: some minutes. Prints what each fineness leaves.
#[test]
#[ignore = "a study: some minutes, run in release"]
fn study_of_poles() {
    let start = Instant::now();
    let steps = steps();
    let tight = 5;
    let whole = poles();
    let limits = spread(&whole, |p| p.holds(Fine::RULE));
    for share in [0.02, 0.5, 0.9, 0.98, 0.998] {
        let loaded: Vec<Pole> = (whole.iter().zip(&limits))
            .filter(|(_, k)| **k > 0.0)
            .map(|(p, k)| p.times(share * k))
            .collect();
        let seen = spread(&loaded, |p| {
            steps.iter().map(|f| p.seen(*f)).collect::<Vec<_>>()
        });
        let mut t = Table::new(WHAT, &steps);
        for (p, s) in loaded.iter().zip(&seen) {
            let best = s[tight];
            let over = best.map_or([0.0; 6], |b| {
                [
                    b[0].abs(),
                    b[1].abs(),
                    b[2],
                    b[3],
                    if b[4] > 0.01 * b[3] { b[4] } else { 0.0 },
                    p.beam.length(),
                ]
            });
            t.add(&p.name, s, best, over);
            // The order from three steps that all have an answer.
            if let (Some(a), Some(b), Some(c)) = (s[1], s[2], s[3]) {
                let (one, two) = ((a[2] - b[2]).abs(), (b[2] - c[2]).abs());
                if two > 1e-9 * c[2] {
                    t.orders.push((one / two).log2());
                }
            }
        }
        t.say(&format!("poles and piles at {share} of what they hold"));
        println!("{:.0} s", start.elapsed().as_secs_f64());
    }
}

/// How far a pole is off when it is held against its own balance, without any
/// elements: from its shift alone, the ground pushes back with its springs, at
/// most its limits; the forces and moments added up from the head must come to
/// nothing at the toe. The force and the moment left, over the loads.
///
/// A pole that passes holds its load, whatever a finer division says: what
/// balances it is within what the ground takes.
fn unbalance(
    beam: &Beam,
    down: &dyn Fn(f64) -> f64,
    s: &Solved,
    heads: [Head; 2],
    size: f64,
) -> [f64; 2] {
    const PIECES: u32 = 8;
    let long = beam.length();
    let shift = |z: f64| heads.map(|h| s.at(z, h).shift);
    let (mut shear, mut moment) = (heads.map(|h| h.force), heads.map(|h| h.moment));
    for w in s.nodes.windows(2) {
        let h = (w[1] - w[0]) / f64::from(PIECES);
        let push = down(0.5 * (w[0] + w[1]));
        for piece in 0..PIECES {
            let from = w[0] + f64::from(piece) * h;
            let (mut ground, mut turns) = ([0.0; 2], [0.0; 2]);
            for (part, weight) in GAUSS {
                let u = shift(from + part * h);
                let (spring, limit) = beam.ground_at(from + part * h);
                let far = u[0].hypot(u[1]);
                let left = match limit {
                    Some(l) if spring * far > l => l / far,
                    _ => spring,
                };
                for i in 0..2 {
                    ground[i] += weight * h * left * u[i];
                    turns[i] += weight * h * left * u[i] * (1.0 - part) * h;
                }
            }
            let (before, after) = (shift(from), shift(from + h));
            for i in 0..2 {
                moment[i] += shear[i] * h - turns[i] - push * (after[i] - before[i]);
                shear[i] -= ground[i];
            }
        }
    }
    [
        shear[0].hypot(shear[1]) / size,
        moment[0].hypot(moment[1]) / (size * long),
    ]
}

impl Pole {
    fn unbalance(&self, fine: Fine) -> Option<[f64; 2]> {
        let heads = [self.head, NONE];
        let s = self.beam.solve_yielding_in(heads, fine).ok()?;
        let size = self.head.force.abs() + self.head.moment.abs() / self.beam.length();
        Some(unbalance(&self.beam, &|_| self.beam.down, &s, heads, size))
    }

    /// How it ends: the answer's shift, or why there is none, and its rounds.
    fn ends(&self, fine: Fine) -> String {
        let mut rounds = (0, [f64::NAN; 2]);
        let end = self.beam.settle([self.head, NONE], fine, &mut |change| {
            rounds = (rounds.0 + 1, [rounds.1[1], change]);
        });
        let (n, [before, last]) = rounds;
        let how = match end {
            Ok(s) => format!("shift {:.4} m", s.at(0.0, self.head).shift),
            Err(e) => format!("{e:?}"),
        };
        format!(
            "{how} after {n} rounds, last change {last:.1e} of the load, {:.4} of the one before",
            last / before
        )
    }

    /// The most times its load a pole that does not bend holds with its head
    /// shifted by `shift`, without a push down: the two balances solved
    /// directly, the only unknown the depth it turns about.
    fn stiff_holds(&self, shift: f64) -> f64 {
        const PIECES: u32 = 4000;
        let long = self.beam.length();
        // Force and moment at the head.
        let holds = |turns: f64| {
            let mut sum = [0.0; 2];
            for s in &self.beam.stretches {
                let h = (s.to - s.from) / f64::from(PIECES);
                for k in 0..PIECES {
                    let z = s.from + (f64::from(k) + 0.5) * h;
                    let (spring, limit) = self.beam.ground_at(z);
                    let limit = limit.unwrap_or(f64::INFINITY);
                    let p = (spring * shift * (1.0 - z / turns)).clamp(-limit, limit);
                    sum[0] += p * h;
                    sum[1] -= p * h * z;
                }
            }
            sum
        };
        let arm = self.head.moment / self.head.force;
        let turns = crate::root::between(0.05 * long, long, |z| {
            let [force, moment] = holds(z);
            moment - arm * force
        });
        holds(turns)[0] / self.head.force
    }
}

/// A study, not a check: what a pole holds at the program's division, against
/// its own balance without elements ([`unbalance`]), against a pole that does
/// not bend, solved directly, and why finer divisions end earlier.
#[test]
#[ignore = "a study: minutes, run in release"]
fn study_of_what_poles_hold() {
    let start = Instant::now();
    let whole = poles();
    let seen = spread(&whole, |p| {
        let took = Instant::now();
        let k = p.holds(Fine::RULE);
        if k == 0.0 {
            println!("{}: does not stand under its push alone", p.name);
            return (None, None, 0);
        }
        let at = p.times(k * (1.0 - 1e-4));
        let own = at.unbalance(Fine::RULE);
        let stiff = (p.beam.down == 0.0).then(|| p.stiff_holds(0.1 * p.beam.length()));
        let mut lines = Vec::new();
        // Finer elements, then rounds to a tenth of the change: at 0.98, 0.998
        // of it and right below.
        for share in [0.98, 0.998, 1.0 - 1e-4] {
            let q = p.times(k * share);
            for fine in [
                Fine {
                    times: 4.0,
                    near: 1.0,
                },
                Fine {
                    times: 8.0,
                    near: 1.0,
                },
                Fine {
                    times: 1.0,
                    near: 0.1,
                },
            ] {
                if q.seen(fine)
                    .is_none_or(|s| s[0].abs() > 0.105 * p.beam.length())
                {
                    lines.push(format!(
                        "    at {share:.4}, elements × {}, rounds to × {}: {}",
                        fine.times,
                        fine.near,
                        q.ends(fine)
                    ));
                }
            }
        }
        // Where the rounds would have to go below what the digits carry.
        if p.name == "steel pole 1 m, 6 m deep, loose sand, arm 12 m, push 0" {
            for (times, near) in [(1.0, 0.01), (4.0, 0.01), (8.0, 0.01)] {
                let end = p.times(0.96 * k).ends(Fine { times, near });
                lines.push(format!(
                    "    at 0.96, elements × {times}, rounds to × {near}: {end}"
                ));
            }
        }
        if !lines.is_empty() {
            lines.push(format!("    as the program: {}", at.ends(Fine::RULE)));
            lines.push(format!(
                "    1 % more: {}",
                p.times(1.01 * k).ends(Fine::RULE)
            ));
        }
        println!(
            "{}: holds {k:.4e}, of the ground's limits {:.4}, of a pole that does not bend {:.4}, \
             its own balance off by {:.1?} millionths, {:.1} s\n{}",
            p.name,
            k / p.beam.holds(p.head),
            stiff.map_or(f64::NAN, |s| k / s),
            own.unwrap_or([f64::NAN; 2]).map(|v| 1e6 * v),
            took.elapsed().as_secs_f64(),
            lines.join("\n")
        );
        (own, stiff.map(|s| k / s), lines.len())
    });
    let mut t = Table::new(["force left", "moment left"], &[Fine::RULE]);
    for (p, (own, ..)) in whole.iter().zip(&seen) {
        t.add(&p.name, &[*own], Some([0.0; 2]), [1.0; 2]);
    }
    t.say("poles right below what they hold, against their own balance");
    let stiff = seen.iter().filter_map(|s| s.1).fold(0.0, f64::max);
    println!("the most over a pole that does not bend: {stiff:.5}");
    println!(
        "with none finer: {}",
        seen.iter().filter(|s| s.2 > 0).count()
    );
    println!("{:.0} s", start.elapsed().as_secs_f64());
}

/// Piles under a stiff pad.
#[derive(Clone)]
struct Piles {
    name: String,
    group: Group,
    beams: Vec<(Beam, f64)>,
    hinged: Vec<bool>,
    load: group::Load,
}

const OF_PILES: [&str; 6] = [
    "shift of the pad",
    "turn of the pad",
    "settlement",
    "moment in a pile",
    "shear at a head",
    "push on a pile",
];

impl Piles {
    fn seen(&self, fine: Fine) -> Option<[f64; 6]> {
        let b = bend_in(&self.group, &self.load, &self.beams, &self.hinged, fine).ok()?;
        let m = b.shares.movement;
        let most = |f: &dyn Fn(usize) -> f64| (0..b.piles.len()).map(f).fold(0.0, f64::max);
        Some([
            m[0].hypot(m[1]),
            m[3].hypot(m[4]),
            m[2],
            most(&|k| {
                let (s, heads) = &b.piles[k];
                s.largest(|z| both(s, *heads, z, |a| a.moment)).1
            }),
            most(&|k| {
                let heads = b.piles[k].1;
                heads[0].force.hypot(heads[1].force)
            }),
            most(&|k| b.shares.piles[k].abs()),
        ])
    }

    fn times(&self, k: f64) -> Self {
        let mut out = self.clone();
        out.load.force = out.load.force.map(|v| v * k);
        out.load.moment = out.load.moment.map(|v| v * k);
        out.load.down *= k;
        out
    }

    fn holds(&self, fine: Fine) -> f64 {
        let ok = |k: f64| self.times(k).seen(fine).is_some();
        let (mut low, mut high) = (0.0, 1.0);
        while ok(high) && high < 1e9 {
            (low, high) = (high, 2.0 * high);
        }
        if low == 0.0 {
            low = high;
            while !ok(low) {
                (low, high) = (0.5 * low, low);
                if low < 1e-6 {
                    return 0.0;
                }
            }
        }
        for _ in 0..14 {
            let mid = 0.5 * (low + high);
            if ok(mid) { low = mid } else { high = mid }
        }
        low
    }
}

fn groups() -> Vec<Piles> {
    let mut out = Vec::new();
    for (kind, ei, long, wide) in [
        ("cased 9 m", 1.2e6, 9.0, 0.2),
        ("bar alone 20 m", 25e3, 20.0, 0.15),
        ("bar alone 6 m", 25e3, 6.0, 0.15),
    ] {
        for (ground, stretches) in grounds(ei, long, wide) {
            for rake in [0.0, 15f64.to_radians()] {
                for hinged in [false, true] {
                    for (way, load) in [
                        ("sideways", [30e3, 10e3, 100e3, 0.0, 20e3]),
                        ("pressed", [2e3, 0.0, 800e3, 1e3, 0.0]),
                        ("pulled", [20e3, 0.0, -200e3, 5e3, 30e3]),
                    ] {
                        let (sin, cos) = rake.sin_cos();
                        let pile = |x: f64, y: f64| Pile {
                            head: [x, y],
                            axis: [sin * x.signum(), 0.0, cos],
                            stiffness: [6e7, 9e7],
                            across: None,
                        };
                        let beam = Beam {
                            stretches: stretches.clone(),
                            down: 0.0,
                        };
                        out.push(Piles {
                            name: format!(
                                "{kind}, {ground}, raked {:.0}°, {}, {way}",
                                rake.to_degrees(),
                                if hinged { "hinged" } else { "fixed" }
                            ),
                            group: Group {
                                piles: vec![
                                    pile(0.7, 0.7),
                                    pile(-0.7, 0.7),
                                    pile(-0.7, -0.7),
                                    pile(0.7, -0.7),
                                ],
                                bed: None,
                            },
                            beams: vec![(beam, 0.3 * long); 4],
                            hinged: vec![hinged; 4],
                            load: group::Load {
                                force: [load[0], load[1]],
                                down: load[2],
                                moment: [load[3], load[4], 0.0],
                            },
                        });
                    }
                }
            }
        }
    }
    out
}

impl Piles {
    /// Of the worst of its piles, over all loads: see [`unbalance`].
    fn unbalance(&self, fine: Fine) -> Option<[f64; 2]> {
        let b = bend_in(&self.group, &self.load, &self.beams, &self.hinged, fine).ok()?;
        let of = |v: &[f64]| v.iter().map(|v| v * v).sum::<f64>().sqrt();
        let size = of(&self.load.force) + of(&self.load.moment) + 1e-3 * self.load.down.abs();
        let mut out = [0.0; 2];
        for (k, ((beam, bond), (s, heads))) in self.beams.iter().zip(&b.piles).enumerate() {
            let push = b.shares.piles[k].max(0.0);
            let long = beam.length();
            let down = |z: f64| push * ((long - z) / (long - bond)).min(1.0);
            let off = unbalance(beam, &down, s, *heads, size);
            out = std::array::from_fn(|i| f64::max(out[i], off[i]));
        }
        Some(out)
    }

    fn ends(&self, fine: Fine) -> String {
        match bend_in(&self.group, &self.load, &self.beams, &self.hinged, fine) {
            Ok(b) => format!(
                "shift {:.4} m",
                b.shares.movement[0].hypot(b.shares.movement[1])
            ),
            Err(e) => format!("{e:?}"),
        }
    }
}

/// Finer divisions of piles under a pad, and what they hold against their own
/// balance.
fn of_piles(kind: &str) {
    let start = Instant::now();
    let steps = steps();
    let whole: Vec<Piles> = (groups().into_iter())
        .filter(|p| p.name.starts_with(kind))
        .collect();
    let seen = spread(&whole, |p| {
        let took = Instant::now();
        let k = p.holds(Fine::RULE);
        let own = p.times(k * (1.0 - 1e-3)).unbalance(Fine::RULE);
        let mut lines = Vec::new();
        for share in [0.98, 0.998] {
            let q = p.times(k * share);
            for fine in [
                Fine {
                    times: 4.0,
                    near: 1.0,
                },
                Fine {
                    times: 8.0,
                    near: 1.0,
                },
            ] {
                if q.seen(fine).is_none() {
                    lines.push(format!(
                        "    at {share}, elements × {}: {}",
                        fine.times,
                        q.ends(fine)
                    ));
                }
            }
        }
        if !lines.is_empty() {
            lines.push(format!(
                "    1 % more: {}",
                p.times(1.01 * k).ends(Fine::RULE)
            ));
        }
        let took = took.elapsed().as_secs_f64();
        if !lines.is_empty() || took > 5.0 {
            println!(
                "{}: holds {k:.4e}, its own balance off by {:.1?} millionths, {took:.1} s\n{}",
                p.name,
                own.unwrap_or([f64::NAN; 2]).map(|v| 1e6 * v),
                lines.join("\n")
            );
        }
        (k, own)
    });
    let mut t = Table::new(["force left", "moment left"], &[Fine::RULE]);
    for (p, (_, own)) in whole.iter().zip(&seen) {
        t.add(&p.name, &[*own], Some([0.0; 2]), [1.0; 2]);
    }
    t.say(&format!(
        "{kind}: right below what the piles hold, against their own balance"
    ));
    println!("{:.0} s", start.elapsed().as_secs_f64());
    for share in [0.3, 0.8, 0.98] {
        let loaded: Vec<Piles> = (whole.iter().zip(&seen))
            .filter(|(_, (k, _))| *k > 0.0)
            .map(|(p, (k, _))| p.times(share * k.min(1e4)))
            .collect();
        let seen = spread(&loaded, |p| {
            steps.iter().map(|f| p.seen(*f)).collect::<Vec<_>>()
        });
        let mut t = Table::new(OF_PILES, &steps);
        for (p, s) in loaded.iter().zip(&seen) {
            let over = s[5].map_or([0.0; 6], |b| b.map(f64::abs));
            t.add(&p.name, s, s[5], over);
        }
        t.say(&format!(
            "{kind}: piles under a pad at {share} of what they hold"
        ));
        println!("{:.0} s", start.elapsed().as_secs_f64());
    }
}

/// Studies, not checks: some minutes each.
#[test]
#[ignore = "a study: some minutes, run in release"]
fn study_of_cased_piles() {
    of_piles("cased 9 m");
}

#[test]
#[ignore = "a study: some minutes, run in release"]
fn study_of_long_bars() {
    of_piles("bar alone 20 m");
}

#[test]
#[ignore = "a study: some minutes, run in release"]
fn study_of_short_bars() {
    of_piles("bar alone 6 m");
}

struct Tied {
    name: String,
    frame: Frame,
    loads: [frame::Load; 4],
    base: Base,
}

const OF_FRAMES: [&str; 7] = [
    "moment, underside stretched",
    "moment, upper side stretched",
    "shear",
    "level moment",
    "settlement of a corner",
    "tilt of a corner",
    "push of a corner on its ground",
];

impl Tied {
    fn seen(&self, fine: Fine) -> Option<[f64; 7]> {
        let mut warm = self.frame.warm_in(fine).ok()?;
        let s = self
            .frame
            .solve_from(&mut warm, &self.loads, self.base)
            .ok()?;
        let beams = |f: &dyn Fn(&frame::Station) -> f64| {
            (s.beams.iter().flat_map(|b| &b.stations))
                .map(f)
                .fold(0.0, f64::max)
        };
        let corners =
            |f: &dyn Fn(&frame::Share) -> f64| s.corners.iter().map(f).fold(0.0, f64::max);
        Some([
            beams(&|s| s.moment),
            beams(&|s| 0.0 - s.moment),
            beams(&|s| s.shear.abs()),
            beams(&|s| s.level.abs()),
            corners(&|c| c.movement[2].abs()),
            corners(&|c| c.movement[3].hypot(c.movement[4])),
            corners(&|c| c.load.down.abs()),
        ])
    }
}

fn frames() -> Vec<Tied> {
    let mut out = Vec::new();
    // Under pads of 2 m: their modulus, the ground below the beams.
    for (ground, modulus) in [("soft clay", 8e6), ("sand", 80e6), ("rock", 8e9)] {
        for (size, wide, high) in [("0.3 × 0.3 m", 0.3, 0.3), ("0.5 × 0.9 m", 0.5, 0.9)] {
            for clear in [3.0, 8.0, 20.0] {
                for left in [1.0, 0.2] {
                    for (bed, on) in [
                        ("off the ground", 0),
                        ("on the ground", 1),
                        ("over the pads free", 2),
                        ("halves on their own ground", 3),
                    ] {
                        for (way, load) in [
                            ("tips", [-400e3, 700e3, 700e3, -400e3]),
                            ("corner down", [100e3, 100e3, 900e3, 100e3]),
                            ("pressed", [300e3; 4]),
                        ] {
                            for base in [Base::Slides, Base::Holds] {
                                let side = 2.0;
                                let concrete = 30e9 * left;
                                let springs = 1.1 * modulus * f64::sqrt(wide * clear) / clear;
                                let weight = wide * high * 24e3 + wide * 8e3;
                                let of = |from: f64, to: f64, springs: f64| Bed {
                                    from,
                                    to,
                                    springs,
                                    weight,
                                };
                                let beds = match on {
                                    0 => vec![of(0.0, clear, 0.0)],
                                    1 => vec![of(0.0, clear, springs)],
                                    2 => vec![
                                        of(0.0, 0.5, 0.0),
                                        of(0.5, clear - 0.5, springs),
                                        of(clear - 0.5, clear, 0.0),
                                    ],
                                    _ => vec![
                                        of(0.0, clear / 2.0, springs),
                                        of(clear / 2.0, clear, 0.05 * springs),
                                    ],
                                };
                                let beam = |ends, ahead| frame::Beam {
                                    ends,
                                    ahead,
                                    stiff: side / 2.0,
                                    height: 0.4,
                                    beds: beds.clone(),
                                    differ: on == 3,
                                    bending: [
                                        concrete * wide * high.powi(3) / 12.0,
                                        concrete * high * wide.powi(3) / 12.0,
                                    ],
                                    axial: concrete * wide * high,
                                    twist: if left < 1.0 {
                                        0.0
                                    } else {
                                        concrete / 2.0 * 0.15 * wide.powi(3) * high
                                    },
                                };
                                let h = (clear + side) / 2.0;
                                let corners =
                                    [[-h, -h], [h, -h], [h, h], [-h, h]].map(|at| Corner {
                                        at,
                                        sides: [side; 2],
                                        upright: 2.2 * modulus * side / 2.0 * 2.0,
                                        turning: [0.5 * modulus * side.powi(3); 2],
                                        weight: 250e3,
                                        holds: 700e3,
                                        carries: f64::INFINITY,
                                        depth: 2.0,
                                        pulled: if left < 1.0 {
                                            Pulled::Measured
                                        } else {
                                            Pulled::AsPressed
                                        },
                                        rough: 0.6,
                                        along: [1.8 * modulus * side; 2],
                                    });
                                out.push(Tied {
                                    name: format!(
                                        "{ground}, beams {size}, {clear} m clear, {left} of \
                                         their stiffness, {bed}, {way}, {base:?}"
                                    ),
                                    frame: Frame {
                                        corners,
                                        beams: vec![
                                            beam([0, 1], false),
                                            beam([1, 2], true),
                                            beam([3, 2], false),
                                            beam([0, 3], true),
                                        ],
                                    },
                                    loads: load.map(|down| frame::Load {
                                        force: [0.05 * down, 20e3],
                                        down,
                                        moment: [10e3, 20e3, 0.0],
                                    }),
                                    base,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// What the nodes of a frame alone would miss of the largest moment of one
/// sign, that, the largest of both, the sign, and whose, N·m.
type Missed<'a> = (f64, f64, f64, f64, &'a str);

/// How one of them is measured.
type By = fn(&Missed) -> f64;

/// A study, not a check: a minute.
#[test]
#[ignore = "a study: a minute, run in release"]
fn study_of_frames() {
    let start = Instant::now();
    let steps: Vec<Fine> = (TIMES.iter())
        .map(|times| Fine {
            times: *times,
            near: 1.0,
        })
        .chain([100.0, 10.0, 0.1, 0.01].map(|near| Fine { times: 1.0, near }))
        .collect();
    let all = frames();
    let seen = spread(&all, |p| {
        steps.iter().map(|f| p.seen(*f)).collect::<Vec<_>>()
    });
    let mut t = Table::new(OF_FRAMES, &steps);
    for (p, s) in all.iter().zip(&seen) {
        // (A moment of one sign over the largest of both.)
        let over = s[5].map_or([0.0; 7], |b| {
            let m = b[0].max(b[1]);
            let own = |v: f64| if v > 0.02 * m { v } else { 0.0 };
            // (Nor a level moment that is nothing beside the upright one.)
            let level = if b[3] > 0.02 * m { b[3] } else { 0.0 };
            [own(b[0]), own(b[1]), b[2], level, b[4], b[5], b[6]]
        });
        t.add(&p.name, s, s[5], over);
    }
    t.say("frames");
    // What the nodes alone would miss, in kN·m, beside the frame's largest.
    let mut missed: Vec<Missed> = Vec::new();
    for p in &all {
        let mut warm = p.frame.warm_in(Fine::RULE).unwrap();
        let Ok(s) = p.frame.solve_from(&mut warm, &p.loads, p.base) else {
            continue;
        };
        for sign in [1.0, -1.0] {
            let (mut at_nodes, mut most, mut any) = (0.0_f64, 0.0_f64, 0.0_f64);
            for (b, of) in p.frame.beams.iter().zip(&s.beams) {
                let mut nodes = vec![0.0];
                for bed in &b.beds {
                    let n = bed.parts(b, Fine::RULE);
                    let mut k = 1.0;
                    while k <= n {
                        nodes.push(bed.from + k / n * (bed.to - bed.from));
                        k += 1.0;
                    }
                }
                for s in &of.stations {
                    any = any.max(s.moment.abs());
                    most = most.max(sign * s.moment);
                    if nodes.iter().any(|z| (z - s.at).abs() < 1e-9) {
                        at_nodes = at_nodes.max(sign * s.moment);
                    }
                }
            }
            missed.push((most - at_nodes, most, any, sign, &p.name));
        }
    }
    let by: [(&str, By); 3] = [
        ("in kN·m", |m| m.0),
        ("over the largest of its sign", |m| m.0 / m.1.max(1.0)),
        ("over the frame's largest", |m| m.0 / m.2),
    ];
    for (how, of) in by {
        missed.sort_by(|a, b| of(b).total_cmp(&of(a)));
        println!("the most missed by the nodes alone, {how}:");
        for m in &missed[..8] {
            println!(
                "    {:.3} of {:.3} kN·m with the {} stretched, the largest of the frame {:.2}: {}",
                m.0 / 1e3,
                m.1 / 1e3,
                if m.3 > 0.0 { "underside" } else { "upper side" },
                m.2 / 1e3,
                m.4
            );
        }
    }
    println!("{:.0} s", start.elapsed().as_secs_f64());
}

/// How far the program's values may lie from those of twice and four times as
/// many elements: forces and moments, then movements.
const FORCES: f64 = 1e-3;
const MOVEMENTS: f64 = 5e-3;

/// `seen` at the program's division and finer; `forces`: which of the values
/// are, and how far off they may be; what is below a fiftieth of `over` is not looked at.
fn stays<const N: usize>(
    name: &str,
    seen: impl Fn(Fine) -> Option<[f64; N]>,
    (forces, most): ([bool; N], f64),
    over: impl Fn(&[f64; N], usize) -> f64,
) {
    let of = |times| {
        seen(Fine { times, near: 1.0 }).unwrap_or_else(|| panic!("{name}: no answer at {times}"))
    };
    let own = of(1.0);
    for times in [2.0, 4.0] {
        let finer = of(times);
        for i in 0..N {
            if finer[i].abs() < 0.02 * over(&finer, i) {
                continue;
            }
            let off = (own[i] / finer[i] - 1.0).abs();
            let most = if forces[i] { most } else { MOVEMENTS };
            assert!(
                off < most,
                "{name}: value {i} is {}, with {times} times the elements {}",
                own[i],
                finer[i]
            );
        }
    }
}

/// The worst of the poles of [`study_of_poles`]: a later change of how they
/// are divided cannot spoil them unseen.
#[test]
fn poles_divided_finer_hardly_change() {
    // (Close to what it holds, in a thin hard layer, the shear has 0.2 %.)
    let whole = poles();
    for (name, share, most) in [
        (
            "cased micropile 9 m, thin hard layer, arm 0 m, push 0",
            0.5,
            FORCES,
        ),
        (
            "cased micropile 9 m, thin hard layer, arm 0 m, push 0.8",
            0.9,
            2.0 * FORCES,
        ),
        (
            "concrete pole 0.5 m, 2.5 m deep, soft on rock, arm 0 m, push 0",
            0.9,
            FORCES,
        ),
        (
            "concrete pole 0.5 m, 2.5 m deep, soft on rock, arm 12 m, push 0",
            0.98,
            FORCES,
        ),
        (
            "steel pole 1 m, 6 m deep, thin hard layer, arm 12 m, push 0.3",
            0.9,
            FORCES,
        ),
        (
            "narrow steel pole 0.2 m, 6 m deep, thin soft layer, arm 12 m, push 0",
            0.5,
            FORCES,
        ),
    ] {
        let p = whole.iter().find(|p| p.name == name).unwrap();
        let p = p.times(share * p.holds(Fine::RULE));
        stays(
            name,
            |fine| p.seen(fine),
            ([false, false, true, true, true, false], most),
            |v, i| if i == 4 { v[3] } else { 0.0 },
        );
    }
}

#[test]
fn piles_under_a_pad_divided_finer_hardly_change() {
    let whole = groups();
    for (name, share) in [
        ("cased 9 m, rock, raked 15°, fixed, pressed", 0.8),
        ("cased 9 m, thin hard layer, raked 15°, fixed, pressed", 0.8),
        (
            "bar alone 6 m, thin hard layer, raked 0°, fixed, pressed",
            0.8,
        ),
    ] {
        let p = whole.iter().find(|p| p.name == name).unwrap();
        let p = p.times(share * p.holds(Fine::RULE));
        let forces = ([false, false, false, true, true, true], FORCES);
        stays(name, |fine| p.seen(fine), forces, |_, _| 0.0);
    }
}

#[test]
fn frames_divided_finer_hardly_change() {
    let whole = frames();
    for name in [
        "rock, beams 0.3 × 0.3 m, 20 m clear, 0.2 of their stiffness, over the pads free, \
         pressed, Holds",
        "rock, beams 0.3 × 0.3 m, 20 m clear, 1 of their stiffness, over the pads free, tips, \
         Slides",
        "sand, beams 0.3 × 0.3 m, 3 m clear, 0.2 of their stiffness, halves on their own ground, \
         pressed, Slides",
        "sand, beams 0.5 × 0.9 m, 8 m clear, 1 of their stiffness, on the ground, corner down, \
         Holds",
        "soft clay, beams 0.5 × 0.9 m, 20 m clear, 0.2 of their stiffness, off the ground, tips, \
         Slides",
    ] {
        let p = (whole.iter().find(|p| p.name == name)).unwrap_or_else(|| panic!("{name}"));
        stays(
            name,
            |fine| p.seen(fine),
            ([true, true, true, true, false, false, true], FORCES),
            |v, i| {
                if matches!(i, 0 | 1 | 3) {
                    v[0].max(v[1])
                } else {
                    0.0
                }
            },
        );
    }
}

/// Right below what the program says a pole holds, near the end where finer
/// divisions run out of digits: the pole balances its load, added up without
/// any elements, with no more than the ground takes.
#[test]
fn what_a_pole_holds_is_in_balance() {
    let whole = poles();
    for name in [
        "steel pole 1 m, 6 m deep, loose sand, arm 12 m, push 0",
        "concrete pole 0.5 m, 2.5 m deep, soft clay, arm 12 m, push 0",
        "concrete pole 0.5 m, 2.5 m deep, soft on rock, arm 0 m, push 0",
        "micropile 20 m, its bar alone, thin soft layer, arm 12 m, push 0.8",
    ] {
        let p = whole.iter().find(|p| p.name == name).unwrap();
        let k = p.holds(Fine::RULE);
        let [force, moment] = p.times(0.998 * k).unbalance(Fine::RULE).unwrap();
        assert!(force < 1e-2 && moment < 1e-2, "{name}: {force} {moment}");
        // Nor more than a pole that does not bend, solved directly.
        if p.beam.down == 0.0 {
            let stiff = p.stiff_holds(0.1 * p.beam.length());
            assert!(k < 1.0005 * stiff, "{name}: {k} over {stiff}");
        }
    }
}

/// A short pole in clay, B. B. Broms 1964: nothing down to 1.5 d, 9 c d below;
/// the moment is largest f below that, H = 9 c d f, and 2.25 d g² c = H (e +
/// 1.5 d + f / 2) with g the rest of the length.
#[test]
fn a_short_pole_in_clay_holds_what_broms_says() {
    let (d, long, c, arm): (f64, f64, f64, f64) = (0.5, 2.5, 15e3, 12.0);
    let free = 1.5 * d;
    // With g = L − 1.5 d − f: f² + 2 (2 (e + 1.5 d) + L − 1.5 d) f = (L − 1.5
    // d)².
    let left = long - free;
    let half = 2.0 * (arm + free) + left;
    let f = (half * half + left * left).sqrt() - half;
    near(
        2.25 * d * (left - f).powi(2) * c,
        9.0 * c * d * f * (arm + free + 0.5 * f),
        1e-9,
    );
    let broms = 9.0 * c * d * f;
    let whole = poles();
    let p = (whole.iter())
        .find(|p| p.name == "concrete pole 0.5 m, 2.5 m deep, soft clay, arm 12 m, push 0")
        .unwrap();
    // (Its load is 1 kN.)
    near(1e3 * p.beam.holds(p.head), broms, 1e-9);
    let at = |k: f64| {
        p.times(k * broms / 1e3)
            .beam
            .solve_yielding([p.times(k * broms / 1e3).head, NONE])
    };
    let s = at(0.98).unwrap();
    let head = p.times(0.98 * broms / 1e3).head;
    let f = head.force / (9.0 * c * d);
    let (depth, most) = s.largest(|z| s.at(z, head).moment);
    near(most, head.force * (arm + free + 0.5 * f), 1e-3);
    near(depth, free + f, 1e-2);
    assert!(at(1.0001).is_err());
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
}
