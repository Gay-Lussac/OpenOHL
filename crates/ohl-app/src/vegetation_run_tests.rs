// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;

const MINUTE: Duration = Duration::from_secs(60);

/// Three times the time estimated, at least an hour; as it is from a tenth
/// of the points on.
#[test]
fn the_limit_follows_the_estimate_until_a_tenth_is_checked() {
    let limit = How::now().limit(CancelToken::new());
    assert_eq!(limit(0.0, Duration::ZERO), LIMIT);
    // A minute for a hundredth: 100 minutes in all.
    assert_eq!(limit(0.01, MINUTE), 300 * MINUTE);
    // Quicker since: 10 minutes in all, so the hour.
    assert_eq!(limit(0.05, MINUTE / 2), LIMIT);
    assert_eq!(limit(0.1, 5 * MINUTE), 150 * MINUTE);
    // Slower and slower: it stays.
    assert_eq!(limit(0.2, 100 * MINUTE), 150 * MINUTE);
    assert_eq!(limit(0.21, 149 * MINUTE), 150 * MINUTE);
}

#[test]
fn a_number_of_points_in_words() {
    assert_eq!(rough(8300), "8300");
    assert_eq!(rough(120_400), "120 thousand");
    assert_eq!(rough(12_340_000), "12.3 million");
}
