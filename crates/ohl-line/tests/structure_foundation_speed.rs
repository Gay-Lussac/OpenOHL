// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What 50 000 structures cost to hold, read, write and fingerprint
//! (`cargo test --release -p ohl-line --test structure_foundation_speed --
//! --ignored --nocapture`). An invented line: the synthetic example's
//! structures copied beside each other, without wires.

use std::time::Instant;

use ohl_line::Line;

const MANY: usize = 50_000;

fn many() -> Line {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/synthetic-line/synthetic-line.ohl.json"
    ))
    .unwrap();
    let mut line = Line::from_json(&text).unwrap();
    let few = line.structures.clone();
    for k in few.len()..MANY {
        let old = &few[k % few.len()];
        let [x, y, z] = old.position;
        let mut s = old.moved_to([x, y + 1000.0 * (k / few.len()) as f64, z]);
        s.id = format!("K{k}");
        line.structures.push(s);
    }
    line
}

/// The best of five, ms.
fn best(what: &str, mut f: impl FnMut()) {
    let ms = (0..5)
        .map(|_| {
            let start = Instant::now();
            f();
            start.elapsed().as_secs_f64() * 1e3
        })
        .fold(f64::INFINITY, f64::min);
    println!("{what:<34} {ms:>8.1} ms");
}

#[test]
#[ignore = "a measurement"]
fn fifty_thousand_structures() {
    let line = many();
    let text = line.to_json();
    println!(
        "a structure {} B, the file {} B",
        size_of::<ohl_line::Structure>(),
        text.len()
    );
    best("read and checked", || {
        assert_eq!(Line::from_json(&text).unwrap().structures.len(), MANY);
    });
    best("written", || assert_eq!(line.to_json().len(), text.len()));
    best("reference fingerprint of the line", || {
        assert!(!ohl_line::reference::line_fingerprint(&line).is_empty());
    });
    let mut moved = line.clone();
    moved.structures[7].height_adjust += 1.0;
    best("which sections to solve again", || {
        ohl_line::diff::sections_to_solve_again(&line, &moved);
    });
}
