// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A section too slack for its suspension clamps has no stringing chart and no
//! clipping offsets: its solve lost some of its wire (2026-12-29; before, the
//! tensions and sags of the wire left were given).

use std::path::Path;

use ohl_construction::chart::{Chart, ChartOptions, ChartState, chart};
use ohl_construction::pull::{PullOptions, pull};
use ohl_line::{InTheBlocks, Line, Stringing};

/// S1 of the INVENTED example, strung with 2 000 N.
#[test]
fn nothing_is_given_for_less_wire_than_strung() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
    let example = root.join("examples/synthetic-line/synthetic-line.ohl.json");
    let mut line = Line::load(&example).unwrap();
    line.sections[0].stringing = Stringing::tension(2000.0, 15.0);
    let ids = ["S1".to_owned(), "S3".to_owned()];
    let made = |line: &Line, state: ChartState| -> Chart {
        let options = ChartOptions {
            temperatures: vec![-20.0, 40.0],
            states: vec![state],
            waves: [3, 5],
        };
        chart(line, &library, &ids, &options, &Default::default())
    };
    let offsets = |line: &Line| {
        let options = PullOptions {
            sag_temperature: 15.0,
            clip_temperature: 35.0,
        };
        pull(line, &library, &ids[..1], &options, None)
    };
    for state in [ChartState::Blocks, ChartState::Initial] {
        // (S3 is made as before.)
        let failures = made(&line, state).failures();
        assert_eq!(failures.len(), 1, "{failures:?}");
        let said = &failures[0];
        assert!(said.starts_with("section S1"), "{said}");
        assert!(said.contains("of wire are missing in it"), "{said}");
        assert!(said.contains("Simplified (equal H) solves it"), "{said}");
    }
    let e = offsets(&line).expect_err("lost wire");
    assert!(e.starts_with("section S1: no usable solution"), "{e}");

    line.solver.blocks = InTheBlocks::EqualH;
    for state in [ChartState::Blocks, ChartState::Initial] {
        assert!(made(&line, state).failures().is_empty());
    }
    assert!(offsets(&line).is_ok());
}
