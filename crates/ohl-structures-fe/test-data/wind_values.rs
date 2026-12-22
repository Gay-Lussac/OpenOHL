// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

// Tests only, included by this crate's tests and benchmarks, which run no
// plugin: the wind values the bundled plugin `sia263` gives (SIA 261:2014,
// `plugins/codes/sia263/src/sia261.rs`). `ohl-member-check`'s test
// `the_test_data_is_the_plugins` includes it too and holds it to the
// plugin's answer. The includer has the types of `wind_law` in scope.

fn wind_values_for_tests() -> WindValues {
    let coefficient = |shape: &str, coefficient, reference, source: &str| ForceCoefficient {
        shape: shape.into(),
        back_legs_up_to: None,
        coefficient,
        reference,
        source: format!("Tab. {source}"),
    };
    let extent = ReferenceWidth::LargerExtent;
    let angle = "71 (p. 109), angles: the largest c_f over the wind's angles, on the longer leg";
    let cross =
        "71 (p. 109), angles in a star (cross): the largest c_f, on the larger extent";
    let round = "72 (p. 110), bars and tubes: the largest c_f (d·√q_p0·(z/10)^α_r ≤ 0.07), on \
                 the diameter";
    let curve = |rows: &[[f64; 5]], profiles: &str, name: &str| Curve {
        angles: vec![0.0, 15.0, 30.0, 45.0, 60.0],
        rows: rows.iter().map(|r| r.to_vec()).collect(),
        table: "Tab. 74".into(),
        page: "p. 112".into(),
        profiles: profiles.into(),
        name: name.into(),
    };
    WindValues {
        standard: "SIA 261:2014".into(),
        coefficients: vec![
            coefficient("equal_angle", 2.1, extent, angle),
            coefficient("unequal_angle", 2.1, extent, angle),
            coefficient(
                "channel",
                2.05,
                extent,
                "71 (p. 109), channel: the largest c_f, on the larger of height and width",
            ),
            coefficient(
                "i_section",
                2.05,
                extent,
                "71 (p. 109), I sections: the largest c_f, on the larger of height and width",
            ),
            coefficient(
                "double_channel",
                2.2,
                extent,
                "71 (p. 109), not tabulated: the largest c_f of the I sections and the two \
                 channels, on the larger extent",
            ),
            coefficient(
                "rectangular_hollow",
                2.1,
                extent,
                "71 (p. 109), boxes: the largest c_f, on the longer side",
            ),
            coefficient(
                "polygonal_hollow",
                2.1,
                ReferenceWidth::AcrossCorners,
                "71 (p. 109), not tabulated: the boxes' largest c_f (an assumption), on the \
                 width across the corners",
            ),
            ForceCoefficient {
                back_legs_up_to: Some(0.5),
                ..coefficient(
                    "double_angle",
                    1.6,
                    extent,
                    "71 (p. 109), two angles back to back (T): the largest c_f, on the larger \
                     extent",
                )
            },
            coefficient(
                "double_angle",
                2.4,
                extent,
                "71 (p. 109), two angles back to back with long back legs: the largest c_f of \
                 the T shapes, on the larger extent",
            ),
            coefficient("star_angle", 1.75, extent, cross),
            coefficient("cross_angle", 1.75, extent, cross),
            coefficient("circular_hollow", 1.2, ReferenceWidth::Diameter, round),
            coefficient("round_bar", 1.2, ReferenceWidth::Diameter, round),
        ],
        plate: 2.0,
        sharp_edged: curve(
            &[[1.0, 0.98, 0.93, 0.88, 0.8]],
            "sharp-edged profiles",
            "c_red",
        ),
        round: curve(
            &[[1.2, 1.16, 1.04, 0.85, 0.6], [0.6, 0.58, 0.53, 0.42, 0.28]],
            "round bars",
            "c_β/c_β(0)",
        ),
        round_shaft: ShaftCoefficient {
            coefficient: 1.2,
            source: "Tab. 72, round bars and tubes, the largest".into(),
        },
        polygonal_shaft: ShaftCoefficient {
            coefficient: 2.1,
            source: "Tab. 71, boxes, the larger; not in the table: assumed, conservative".into(),
        },
    }
}
