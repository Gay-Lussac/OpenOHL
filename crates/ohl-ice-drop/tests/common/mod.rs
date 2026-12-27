// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Chains of invented spans for the tests.
#![allow(dead_code)]

use ohl_cables::Library;
use ohl_core::budget::Budget;
use ohl_core::units::{ForcePerLength, Temperature};
use ohl_ice_drop::chain::{Bar, Chain, Node, V3};
use ohl_ice_drop::follow::{NoResult, Ready};
use ohl_ice_drop::law::Law;
use ohl_line::solve::SpanCases;
use ohl_line::{Line, Section};
use ohl_weather::WeatherCase;
use std::path::Path;

pub const G: f64 = 9.80665;

pub fn fixed(at: V3) -> Node {
    Node {
        at,
        mass: 0.0,
        load: [0.0; 3],
        fixed: true,
    }
}

pub fn free(at: V3, mass: f64, load: V3) -> Node {
    Node {
        at,
        mass,
        load,
        fixed: false,
    }
}

/// Level spans of one wire hung on plumb strings, both ends held; iced as
/// given at rest (`pull`: the bare horizontal pull).
#[derive(Clone)]
pub struct Spans {
    pub spans: Vec<f64>,
    /// The bare wire's horizontal pull, N.
    pub pull: f64,
    /// kg/m.
    pub mass: f64,
    /// EA, N.
    pub stiffness: f64,
    /// Ice, N/m.
    pub ice: f64,
    pub shed: Vec<usize>,
}

impl Spans {
    pub fn new(spans: &[f64], pull: f64, ice: f64, shed: &[usize]) -> Self {
        Self {
            spans: spans.to_vec(),
            pull,
            mass: 1.6,
            stiffness: 30e6,
            ice,
            shed: shed.to_vec(),
        }
    }

    /// Bare at rest, iced at rest, ready to be let go; and the bare rest.
    pub fn ready(&self, bars: usize) -> Result<(Ready, Vec<V3>), NoResult> {
        const STRING: f64 = 2.5;
        const STRING_MASS: f64 = 60.0;
        let budget = Budget::new();
        let wire = |k: usize, iced: bool| {
            self.mass
                + if iced || !self.shed.contains(&k) {
                    self.ice / G
                } else {
                    0.0
                }
        };
        let c = self.pull / (self.mass * G);
        let (mut at, mut lengths, mut groups) = (vec![[0.0; 3]], Vec::new(), Vec::new());
        let mut clamps = vec![0];
        let mut x = 0.0;
        for &s in &self.spans {
            let first = at.len() - 1;
            for i in 1..=bars {
                let t = s * i as f64 / bars as f64;
                let z = c * ((t - s / 2.0) / c).cosh() - c * (s / 2.0 / c).cosh();
                let last = *at.last().unwrap();
                let p = [x + t, 0.0, z];
                let l = (p[0] - last[0]).hypot(p[2] - last[2]);
                // At the catenary's own pull there.
                let mid = c * ((t - s / 2.0 - s / bars as f64 / 2.0) / c).cosh();
                lengths.push(l / (1.0 + mid * self.mass * G / self.stiffness));
                at.push(p);
            }
            groups.push((first..=first + bars).collect::<Vec<_>>());
            clamps.push(at.len() - 1);
            x += s;
        }
        let wires = at.len();
        let mut chain = Chain {
            laws: vec![
                Law::straight(self.stiffness, false),
                Law::straight(30e6, false),
            ],
            ..Default::default()
        };
        // The strings' tops listed last (held: not in the band).
        let inner = &clamps[1..clamps.len() - 1];
        for (i, l) in lengths.iter().enumerate() {
            chain.bars.push(Bar {
                i,
                j: i + 1,
                length: *l,
                law: 0,
            });
        }
        for (i, &k) in inner.iter().enumerate() {
            chain.bars.push(Bar {
                i: wires + i,
                j: k,
                length: STRING,
                law: 1,
            });
        }
        let nodes = |iced: bool| {
            let mut mass = vec![0.0; wires];
            for (i, l) in lengths.iter().enumerate() {
                let m = wire(i / bars, iced) * l / 2.0;
                mass[i] += m;
                mass[i + 1] += m;
            }
            for &k in inner {
                mass[k] += STRING_MASS / 2.0;
            }
            let mut nodes: Vec<Node> = at
                .iter()
                .zip(&mass)
                .map(|(&p, &m)| free(p, m, [0.0, 0.0, -m * G]))
                .collect();
            nodes[0].fixed = true;
            nodes[wires - 1].fixed = true;
            nodes.extend(
                inner
                    .iter()
                    .map(|&k| fixed([at[k][0], 0.0, at[k][2] + STRING])),
            );
            nodes
        };
        chain.nodes = nodes(true);
        let start = chain.at_rest(&budget)?;
        chain.nodes = nodes(false);
        let mut from = chain.clone();
        for (n, &p) in from.nodes.iter_mut().zip(&start) {
            n.at = p;
        }
        let rest = from.at_rest(&budget)?;
        let period = self
            .spans
            .iter()
            .map(|s| 2.0 * s * ((self.mass + self.ice / G) / self.pull).sqrt())
            .fold(0.0, f64::max);
        let mut pulls: Vec<Vec<usize>> = (0..self.spans.len())
            .map(|s| (s * bars..(s + 1) * bars).collect())
            .collect();
        pulls.extend((0..inner.len()).map(|i| vec![lengths.len() + i]));
        Ok((
            Ready {
                chain,
                start,
                rises: groups,
                pulls,
                period,
            },
            rest,
        ))
    }

    /// The rise at rest in the middle of span `s`, m.
    pub fn rise(&self, s: usize, bars: usize) -> f64 {
        let (r, rest) = self.ready(bars).unwrap();
        let k = r.rises[s][bars / 2];
        rest[k][2] - r.start[k][2]
    }
}

pub fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn library() -> Library {
    Library::load(&root().join("libraries/cables")).unwrap()
}

pub fn example() -> Line {
    Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap()
}

pub fn section<'a>(line: &'a Line, id: &str) -> &'a Section {
    line.sections.iter().find(|s| s.id == id).unwrap()
}

/// `load` N/m of ice on every span, gone from the spans `shed`.
pub fn drop_of(load: f64, spans: usize, shed: &[usize]) -> (SpanCases, SpanCases) {
    let mut ice = WeatherCase::still("ice", Temperature::from_celsius(-5.0));
    ice.ice_load = Some(ForcePerLength::from_si(load));
    let bare = ice.without_ice();
    let iced = SpanCases::uniform(ice);
    let after = shed
        .iter()
        .filter(|s| **s < spans)
        .fold(iced.clone(), |c, &s| c.with_span(s, bare.clone()));
    (iced, after)
}
