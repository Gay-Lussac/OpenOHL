// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A section too slack for its suspension clamps is counted with all its wire
//! (2026-12-29; before, with what its solve had left).

use std::path::Path;

use ohl_line::{InTheBlocks, Line, Stringing};

/// S1 of the INVENTED example, strung with 2 000 N: 1 600 m of wire, of which
/// its solve kept 1 400 m.
#[test]
fn all_its_wire_is_counted() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
    let example = root.join("examples/synthetic-line/synthetic-line.ohl.json");
    let mut line = Line::load(&example).unwrap();
    let bill = |line: &Line| ohl_bom::bill_of_materials(line, &library, &Default::default());
    // Sound: as it was, and nothing said.
    let plain = bill(&line);
    assert_eq!(plain.sections[0].method, "stringing");
    assert!(!plain.notes.iter().any(|n| n.contains("too slack")));

    line.sections[0].stringing = Stringing::tension(2000.0, 15.0);
    let slack = bill(&line);
    let s1 = &slack.sections[0];
    assert_eq!(
        (s1.section.as_str(), s1.method.as_str()),
        ("S1", "simplified")
    );
    assert!((1590.0..1640.0).contains(&s1.length_per_wire_m), "{s1:?}");
    let said = |n: &&String| n.starts_with("section S1: too slack") && n.contains("equal H");
    assert_eq!(
        slack.notes.iter().filter(said).count(),
        1,
        "{:?}",
        slack.notes
    );

    line.solver.blocks = InTheBlocks::EqualH;
    let simplified = bill(&line);
    assert_eq!(simplified.sections[0].spans_m, s1.spans_m);
    let length = |b: &ohl_bom::Bom| b.cables.iter().map(|c| c.length_m).sum::<f64>();
    assert!((length(&simplified) - length(&slack)).abs() < 1e-6);
}
