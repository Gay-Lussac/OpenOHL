// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;

fn line() -> ohl_line::Line {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    ohl_line::Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap()
}

/// Every point of the strip is one piece's own, whatever the squares; and
/// once a section is finished every point as near to its spans as the strip
/// is wide lies in the pieces done, however the strips overlap.
#[test]
fn a_finished_section_has_every_point_near_it_in_the_pieces_done() {
    let line = line();
    let width = 60.0;
    let whole = Corridor::along_spans(&line, width);
    let (lo, hi) = whole.bounds().unwrap();
    let chords = Corridor::chords(&line);
    let sections: Vec<(&str, Corridor)> = (line.sections.iter().zip(&chords))
        .map(|(s, c)| (s.id.as_str(), Corridor::new(std::slice::from_ref(c), width)))
        .collect();
    for side in [150.0, 300.0, 700.0, PIECE] {
        let pieces = Pieces::along(&line, width, side);
        assert!(side == PIECE || pieces.count() > 1, "{side}");
        let n = pieces.count();
        assert!(sections.iter().all(|s| pieces.finished(s.0, n)));
        assert!(sections.iter().all(|s| !pieces.finished(s.0, 0)));
        assert!(!pieces.finished("no such section", n - 1));
        let mut inside = 0;
        let mut p = [lo[0] - 5.0, lo[1] - 5.0];
        while p[0] < hi[0] + 5.0 {
            p[1] = lo[1] - 5.0;
            while p[1] < hi[1] + 5.0 {
                let own: Vec<usize> = (0..n)
                    .filter(|&k| pieces.areas[k].contains(p[0], p[1]))
                    .filter(|&k| pieces.owns(k, p[0], p[1]))
                    .collect();
                let there = whole.contains(p[0], p[1]);
                assert_eq!(own.len(), usize::from(there), "{side} {p:?}");
                inside += own.len();
                for (id, near) in &sections {
                    if near.contains(p[0], p[1]) {
                        // Finished with `done` pieces: this point is in them.
                        assert!((0..=own[0]).all(|done| !pieces.finished(id, done)));
                    }
                }
                p[1] += 7.3;
            }
            p[0] += 7.3;
        }
        assert!(inside > 1000, "{inside}");
    }
}

/// The time estimated follows from the share done; nothing done says
/// nothing, and a share next to nothing no nonsense.
#[test]
fn the_time_is_estimated_from_the_share_done() {
    let s = Duration::from_secs;
    assert_eq!(estimate(0.0, s(5)), None);
    assert_eq!(estimate(0.25, s(5)), Some(s(20)));
    assert_eq!(estimate(1.0, s(5)), Some(s(5)));
    assert_eq!(estimate(1e-300, s(5)), Some(s(1_000_000_000)));
}
