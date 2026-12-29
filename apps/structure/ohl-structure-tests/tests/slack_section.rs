// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What OHL-Structure is sent of a section whose solve lost some of its wire
//! (2026-12-29): no value of it, and why, at each structure it is on. S1 of the
//! INVENTED example (T1 to T5), strung with 2 000 N.

use std::path::Path;

use ohl_line::{Line, Stringing};
use ohl_loads::LoadCase;

#[test]
fn it_is_sent_as_missing_and_why() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
    let example = root.join("examples/synthetic-line/synthetic-line.ohl.json");
    let weather = "[[case]]\nname = \"still\"\ntemperature = \"15 °C\"\n";
    let weather = ohl_weather::WeatherCases::parse(weather).unwrap().cases;
    let mut line = Line::load(&example).unwrap();
    let sent = |line: &Line| {
        let cases = [LoadCase::from_weather("still")];
        let budget = ohl_loads::default_budget();
        let loads = ohl_loads::structure_loads(line, &library, &weather, &cases, &budget).unwrap();
        ohl_structure_link::placed_values(&loads, line, "T2", "example")
    };
    let sound = sent(&line);
    assert!(sound.missing.is_empty() && sound.note.is_none());
    line.sections[0].stringing = Stringing::tension(2000.0, 15.0);
    let slack = sent(&line);
    let missing: Vec<&str> = slack.missing.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(missing, ["S1"]);
    let why = &slack.missing[0].reason;
    assert!(why.contains("of wire are missing in it"), "{why}");
    assert!(why.contains("Simplified (equal H) solves it"), "{why}");
    let note = slack.note.expect("said");
    assert!(note.contains("S1: "), "{note}");
}
