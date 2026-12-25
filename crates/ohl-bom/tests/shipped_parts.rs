// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The parts library shipped to start from (`libraries/parts`): it reads,
//! every string it lists is among the shipped ones, and its parts weigh
//! what the string does.

use std::path::Path;

use ohl_bom::parts::PartsLibrary;
use ohl_structures::InsulatorLibrary;

#[test]
fn the_shipped_parts_make_the_shipped_strings() {
    let libraries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries");
    let parts = PartsLibrary::load(&libraries.join("parts")).unwrap();
    let strings = InsulatorLibrary::load_dir(&libraries.join("insulators")).unwrap();
    let mut listed = 0;
    for (id, (of, _)) in &parts.insulators {
        let string = strings.get(id).unwrap_or_else(|| panic!("no string {id}"));
        let mass: f64 = (of.items.iter())
            .map(|i| {
                let (part, _) = &parts.parts[i.part.as_deref().unwrap()];
                part.mass_kg.unwrap() * i.quantity
            })
            .sum();
        let left = string.weight.si() / 9.80665 - mass;
        // The strings of bells: without their hook and clamp, which the
        // source does not list.
        let most = if id.starts_with("us-tension-") {
            0.5
        } else {
            7.0
        };
        assert!((-0.5..most).contains(&left), "{id}: {left} kg not listed");
        listed += 1;
    }
    assert_eq!(listed, 19);
}
