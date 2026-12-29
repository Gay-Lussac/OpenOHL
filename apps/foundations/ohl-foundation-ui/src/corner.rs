// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation of wide beams as it is edited: its file has the corner under
//! each leg and the beams apart, but the corner is as wide, as high and as deep
//! as the beam. So it goes with the beam ([`follow`]) until somebody makes it
//! wider ([`is_wider`]).

use std::collections::BTreeSet;

use ohl_core::units::Length;
use ohl_foundation_model::corner::Corners;
use toml_edit::DocumentMut;

use crate::forms::AS_THE_BEAM;
use crate::picked::{Looked, at, bare};
use crate::tree;

/// The value at `way` in m (none: not there, or no length).
pub(crate) fn metres(values: &toml::Table, way: &str) -> Option<f64> {
    match bare(at(values, way)?)? {
        toml::Value::String(s) => s.parse::<Length>().ok().map(Length::si),
        v => v.as_float().or(v.as_integer().map(|i| i as f64)),
    }
}

/// Whether two values are the same length, or both not there.
fn same(a: (&toml::Table, &str), b: (&toml::Table, &str)) -> bool {
    match (metres(a.0, a.1), metres(b.0, b.1)) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-6,
        // (One that is no length is the same as itself alone.)
        _ => at(a.0, a.1).and_then(bare) == at(b.0, b.1).and_then(bare),
    }
}

/// Whether `values` are of a foundation its beams alone bear
/// ([`by_its_beams`]), one with measures still missing too.
///
/// [`by_its_beams`]: ohl_foundation_model::foundation::FoundationType::by_its_beams
pub(crate) fn by_beams(values: &toml::Table) -> bool {
    let table = |k: &str| values.get(k).and_then(toml::Value::as_table);
    let (Some(beam), Some(_)) = (table("frame"), table("footing")) else {
        return false;
    };
    let chimney = (metres(values, "footing.chimney_width"))
        .or_else(|| metres(values, "footing.chimney_diameter"));
    // (Narrow beams between wider pads, but not a beam still being typed.)
    let narrow = (metres(values, "frame.width").zip(chimney))
        .is_some_and(|(b, c)| b <= c + 1e-6 && is_wider(values));
    beam.get("on_ground").and_then(toml::Value::as_bool) == Some(true)
        && AS_THE_BEAM[2..]
            .iter()
            .all(|[foot, of]| same((values, foot), (values, of)))
        && !narrow
}

/// Whether the corner is not as wide as the beam in `values`.
pub(crate) fn is_wider(values: &toml::Table) -> bool {
    AS_THE_BEAM[..2]
        .iter()
        .any(|[foot, beam]| !same((values, foot), (values, beam)))
}

/// What of `values` is missing and wrong, said of corners; one that only waits
/// for its beam is not missing.
pub(crate) fn in_words(l: &mut Looked, values: &toml::Table) {
    let lacks: BTreeSet<String> = l.missing.iter().map(|m| m.0.clone()).collect();
    l.missing.retain(|(way, _)| {
        let mut pairs = AS_THE_BEAM.iter();
        !pairs.any(|[foot, beam]| way == foot && lacks.contains(*beam))
    });
    let say = Corners::when(true).keeping(values);
    for (_, name) in &mut l.missing {
        *name = say.said(name);
    }
    for p in &mut l.problems {
        p.text = say.said(&p.text);
    }
}

/// Takes the corner along where the beam of `d` was changed and the corner was
/// as the beam in the values `before`.
pub(crate) fn follow(d: &mut DocumentMut, before: &toml::Table) -> Result<(), String> {
    if !by_beams(before) {
        return Ok(());
    }
    let Ok(now) = d.to_string().parse::<toml::Table>() else {
        return Ok(());
    };
    if !["frame", "footing"].iter().all(|k| now.contains_key(*k)) {
        return Ok(());
    }
    for [foot, beam] in AS_THE_BEAM {
        let was = (before, beam);
        if same(was, (&now, beam)) || !same(was, (before, foot)) || !same(was, (&now, foot)) {
            continue;
        }
        match at(&now, beam) {
            Some(_) => tree::copy(d, beam, foot)?,
            None => tree::remove(d, foot),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: &str = "[footing]\nlength = \"2.4 m\" # as the beam\nwidth = \"2400 \
        mm\"\npad_height = 1\ndepth = \"3.5 m\"\nchimney_width = \"0.7 m\"\n[frame]\nwidth = \"2.4 \
        m\"\nheight = \"1 m\"\nunderside = \"3.5 m\"\non_ground = true\n";

    fn values(text: &str) -> toml::Table {
        text.parse().unwrap()
    }

    #[test]
    fn a_frame_on_the_ground_is_told_from_pads_with_beams() {
        assert!(by_beams(&values(FRAME)) && !is_wider(&values(FRAME)));
        let wider = FRAME.replace("\"2400 mm\"", "\"3 m\"");
        assert!(by_beams(&values(&wider)) && is_wider(&values(&wider)));
        // Nothing given yet, and a beam of which the first digit is typed.
        assert!(by_beams(&values("[footing]\n[frame]\non_ground = true\n")));
        let typed = (FRAME.replace("2.4 m", "0 m")).replace("2400 mm", "0 m");
        assert!(by_beams(&values(&typed)));
        for (from, to) in [
            ("on_ground = true", "on_ground = false"),
            ("height = \"1 m\"", "height = \"0.6 m\""),
            ("[frame]\nwidth = \"2.4 m\"", "[frame]\nwidth = \"0.5 m\""),
        ] {
            assert!(!by_beams(&values(&FRAME.replace(from, to))), "{to}");
        }
    }

    /// The beam is typed once; a wider corner stays as wide.
    #[test]
    fn the_corner_goes_with_its_beam() {
        let change = |text: &str, way: &str, to: Option<&str>| {
            let mut d: DocumentMut = text.parse().unwrap();
            match to {
                Some(v) => tree::set(&mut d, way, v.into()).unwrap(),
                None => tree::remove(&mut d, way),
            }
            follow(&mut d, &values(text)).unwrap();
            d.to_string()
        };
        let of = |text: &str, way: &str| metres(&values(text), way);
        let wide = change(FRAME, "frame.width", Some("2.6 m"));
        assert_eq!(of(&wide, "footing.width"), Some(2.6));
        assert_eq!(of(&wide, "footing.length"), Some(2.6));
        assert!(wide.contains("# as the beam"));
        let deep = change(&wide, "frame.underside", Some("4 m"));
        assert_eq!(of(&deep, "footing.depth"), Some(4.0));
        // Emptied, and typed anew.
        let none = change(&deep, "frame.height", None);
        assert_eq!(of(&none, "footing.pad_height"), None);
        let high = change(&none, "frame.height", Some("1.2 m"));
        assert_eq!(of(&high, "footing.pad_height"), Some(1.2));
        // One side made wider: the other still goes with the beam.
        let one = change(&high, "footing.length", Some("3 m"));
        assert_eq!(of(&one, "frame.width"), Some(2.6));
        let one = change(&one, "frame.width", Some("2.5 m"));
        assert_eq!(of(&one, "footing.length"), Some(3.0));
        assert_eq!(of(&one, "footing.width"), Some(2.5));
        // What cannot be read is not written over.
        let odd = wide.replacen("2.6 m", "2.6 yd", 1);
        assert!(odd.contains("yd") && change(&odd, "frame.width", Some("3 m")).contains("yd"));
        // Pads with beams between them: each its own.
        let pads = FRAME.replace("on_ground = true", "on_ground = false");
        let pads = change(&pads, "frame.height", Some("0.8 m"));
        assert_eq!(of(&pads, "footing.pad_height"), Some(1.0));
    }
}
