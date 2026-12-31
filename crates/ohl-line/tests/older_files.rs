// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Files of older versions read as the current one: the example lines as
//! they were written in version 2 (`tests/data/*-v2.ohl.json`) give the
//! same line as the examples, written in the current version.

use std::path::Path;

#[test]
fn version_2_examples_read_as_the_current_ones() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in ["synthetic-line", "synthetic-line-typed", "crossing-line"] {
        let old = ohl_line::Line::load(&here.join(format!("tests/data/{f}-v2.ohl.json"))).unwrap();
        let mut new =
            ohl_line::Line::load(&here.join(format!("../../examples/synthetic-line/{f}.ohl.json")))
                .unwrap();
        assert_eq!(new.version, ohl_line::LINE_FILE_VERSION, "{f}");
        // The creep case the example lines name since 2026-12-07
        // (`creep_stretch`, version 6), which version 2 did not have.
        new.creep_stretch = Default::default();
        // The branch jumper of the example, longer since 2026-12-31 (it was
        // too short in the high wind from the left).
        for j in new.jumpers.iter_mut().filter(|j| j.sag == Some(3.5)) {
            j.sag = Some(1.5);
        }
        assert_eq!(old, new, "{f}");
    }
}
