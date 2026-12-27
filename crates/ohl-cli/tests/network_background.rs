// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl network background`: invented pictures and heights around the
//! example line made into a server's background file; said first and
//! nothing written with --dry-run; the second time nothing left to do.

mod common;
use common::{ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn a_background_is_made_from_files_on_the_disk() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-network-background-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("photos")).unwrap();
    let line =
        ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json"))
            .unwrap();
    ohl_session::Session::open(&dir.join("line.ohl"))
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    // The line's own extent and 300 m around, in pictures of 512 pixels of
    // 1 m, their world files beside them.
    let at = |k: usize, high: bool| {
        let v = line.structures.iter().map(|s| s.position[k]);
        if high {
            v.fold(f64::MIN, f64::max) + 300.0
        } else {
            v.fold(f64::MAX, f64::min) - 300.0
        }
    };
    let (west, north) = (at(0, false).floor(), at(1, true).ceil());
    let across = ((at(0, true) - west) / 512.0).ceil() as u32;
    let down = ((north - at(1, false)) / 512.0).ceil() as u32;
    for c in 0..across {
        for r in 0..down {
            let img = image::RgbImage::from_fn(512, 512, |x, y| {
                image::Rgb([(x / 3) as u8 + 20, (y / 3) as u8 + 20, 90])
            });
            let name = dir.join(format!("photos/p{c}_{r}.png"));
            img.save(&name).unwrap();
            let (x, y) = (
                west + 512.0 * f64::from(c) + 0.5,
                north - 512.0 * f64::from(r) - 0.5,
            );
            std::fs::write(
                name.with_extension("pgw"),
                format!("1\n0\n0\n-1\n{x}\n{y}\n"),
            )
            .unwrap();
        }
    }
    let mut t = format!(
        "ncols 300\nnrows 300\nxllcorner {west}\nyllcorner {}\ncellsize 10\nNODATA_value -9999\n",
        north - 3000.0
    );
    for r in 0..300 {
        let row: Vec<String> = (0..300).map(|c| format!("{}", 400 + r + c / 10)).collect();
        t += &row.join(" ");
        t.push('\n');
    }
    std::fs::write(dir.join("heights.asc"), t).unwrap();
    let run = |args: &[&str]| {
        let mut all = vec!["network", "background"];
        all.extend(args);
        let out = ohl_in(&dir, &all);
        (out.status.success(), text(&out))
    };
    let import = [
        "import",
        "country.ohlbg",
        "--photos",
        "photos",
        "--heights",
        "heights.asc",
        "--along",
        "line.ohl",
        "--corridor",
        "0.2",
        "--beyond",
        "4",
        "--photo-credit",
        "An invented office",
    ];
    let file = dir.join("country.ohlbg");
    let dry: Vec<&str> = import.iter().copied().chain(["--dry-run"]).collect();
    let (ok, t) = run(&dry);
    assert!(
        ok && t.contains("nothing written") && t.contains("on this computer"),
        "{t}"
    );
    assert!(!file.exists(), "--dry-run writes nothing");
    let (ok, t) = run(&import);
    assert!(
        ok && t.contains("photos: ") && t.contains("heights: "),
        "{t}"
    );
    let (ok, t) = run(&["show", "country.ohlbg"]);
    assert!(ok, "{t}");
    for want in [
        "full detail within 100 m of the lines",
        "pixels of 1 m:",
        "pixels of 4 m:",
        "photos by: An invented office",
        "heights: every 10 m",
    ] {
        assert!(t.contains(want), "{want}: {t}");
    }
    assert!(!t.contains("not finished"), "{t}");
    let photos_only: Vec<&str> = import
        .iter()
        .copied()
        .filter(|a| !["--heights", "heights.asc"].contains(a))
        .collect();
    let (ok, t) = run(&photos_only);
    assert!(ok && t.contains("nothing left to do"), "{t}");
    for (args, why) in [
        (
            &[
                "import", "x.ohlbg", "--photos", "nothing", "--along", "line.ohl",
            ][..],
            "no pictures",
        ),
        (&["show", "x.ohlbg"][..], "no such file"),
        (
            &["import", "x.ohlbg", "--along", "line.ohl"][..],
            "--heights",
        ),
    ] {
        let (ok, t) = run(args);
        assert!(!ok && t.contains(why), "{args:?}: {t}");
    }
    let (ok, t) = run(&["remove", "country.ohlbg", "--photos"]);
    assert!(ok && t.contains("photos: removed"), "{t}");
    let (_, t) = run(&["show", "country.ohlbg"]);
    assert!(
        t.contains("photos: none") && t.contains("heights: every"),
        "{t}"
    );
}
