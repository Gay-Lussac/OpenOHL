// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The member wind of one load case on a lattice tower of 178 members
//! whose drag nobody gave: a line runs it per structure and load case.

use std::hint::black_box;
use std::path::Path;

use criterion::{Criterion, criterion_group, criterion_main};
use ohl_sections::SectionLibrary;
use ohl_structures_fe::Model;
use ohl_structures_fe::wind::MemberWindSetup;
use ohl_structures_fe::wind_law::{
    Curve, ForceCoefficient, ReferenceWidth, ShaftCoefficient, WindValues,
};

include!("../test-data/wind_values.rs");

fn wind(c: &mut Criterion) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(
        root.join("examples/synthetic-line/Structures/type-02-model.ohlfe"),
    )
    .unwrap()
    .replace("\ndrag = 1.8\n", "\n");
    // The example's legs, braces and arms as invented library profiles.
    let sections = SectionLibrary::parse(
        "[[material]]\nid = \"s\"\nelasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n\
         [[section]]\nid = \"leg\"\nshape = \"equal_angle\"\nmaterial = \"s\"\nh = \"120 mm\"\nt = \"12 mm\"\n\
         [[section]]\nid = \"brace\"\nshape = \"round_bar\"\nmaterial = \"s\"\nd = \"50 mm\"\n\
         [[section]]\nid = \"arm\"\nshape = \"equal_angle\"\nmaterial = \"s\"\nh = \"90 mm\"\nt = \"8 mm\"\n",
    )
    .unwrap();
    let values = wind_values_for_tests();
    let model = Model::parse_with(&text, &sections).unwrap();
    c.bench_function("wind/tower_one_case", |b| {
        b.iter(|| {
            MemberWindSetup::new(black_box(&model), None, Ok(&values))
                .wind(black_box(873.0), [0.6, 0.8, 0.0])
        })
    });
}

criterion_group!(benches, wind);
criterion_main!(benches);
