// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl surface contours` (O37 part 2): the example survey's contour
//! lines written as DXF and as a zipped shapefile, read back; and the
//! measurement on a surface of a million points of the synthetic
//! country's ground (ignored: `--ignored`, release build).

mod common;
use common::{ohl, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn contours_are_written_as_dxf_and_shapefile() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-contours-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let project = dir.join("p.ohl");
    let s = ohl_session::Session::open(&project).unwrap();
    s.set_user("ann", "ann", ohl_session::Role::Admin).unwrap();
    drop(s);
    let survey = root().join("examples/synthetic-line/synthetic-survey.csv");
    let p = project.to_str().unwrap();
    let out = ohl(&[
        "surface",
        "import",
        survey.to_str().unwrap(),
        "--into",
        p,
        "--user",
        "ann",
        "--name",
        "survey",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let dxf = dir.join("c.dxf");
    let out = ohl(&[
        "surface",
        "contours",
        p,
        "survey",
        dxf.to_str().unwrap(),
        "--interval",
        "0.5",
        "--index",
        "4",
    ]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("contour lines every 0.5 m"), "{said}");
    let d = ohl_background::dxf::read_dxf(&std::fs::read(&dxf).unwrap()).unwrap();
    assert!(!d.lines.is_empty());
    // Every vertex at a multiple of the interval, index lines at 2 m.
    for l in &d.lines {
        let z = l.points[0][2];
        assert!(l.points.iter().all(|p| p[2] == z));
        assert!(((z / 0.5).round() * 0.5 - z).abs() < 1e-9, "{z}");
        let index = d.layers[l.layer as usize].name == "CONTOUR_INDEX";
        assert_eq!(index, ((z / 2.0).round() * 2.0 - z).abs() < 1e-9, "{z}");
    }
    // The heights where the lines lie are the surface's own (the file's
    // places rounded to 0.1 mm: within a millimetre on these slopes).
    let s = ohl_session::Session::open(&project).unwrap();
    let (pts, tris) = s.surface("survey").unwrap();
    let t = ohl_terrain::Terrain::from_mesh(pts, tris).unwrap();
    for l in d.lines.iter().take(50) {
        for p in &l.points {
            let h = t.height(p[0], p[1]).unwrap();
            assert!((h - p[2]).abs() < 1e-3, "{h} at a line of {}", p[2]);
        }
    }
    let zip = dir.join("c.zip");
    let out = ohl(&["surface", "contours", p, "survey", zip.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("no .prj written"));
    let bad = ohl(&[
        "surface",
        "contours",
        p,
        "survey",
        dxf.to_str().unwrap(),
        "--interval",
        "0",
    ]);
    assert!(!bad.status.success());
    std::fs::remove_dir_all(&dir).ok();
}

/// The measurement (performance.md, O37 part 2): a 2 km × 2 km surface of
/// the synthetic country's ground (seed 1) on a 2 m grid, 1 002 001
/// points; the contours at several intervals and their files.
#[test]
#[ignore = "measurement: cargo test --release -p ohl-cli --test contours -- --ignored --nocapture"]
fn contours_of_a_million_points_measured() {
    let n = 1001;
    let (x0, y0) = (
        ohl_synth::ORIGIN[0] + 40_000.0,
        ohl_synth::ORIGIN[1] + 30_000.0,
    );
    let mut pts = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            let (x, y) = (x0 + 2.0 * i as f64, y0 + 2.0 * j as f64);
            pts.push([x, y, ohl_synth::ground(1, x, y)]);
        }
    }
    let t0 = std::time::Instant::now();
    let t = ohl_terrain::Terrain::from_xyz(&pts, None).unwrap();
    let (lo, hi) = t.bounds().unwrap();
    println!(
        "surface: {} points, {} triangles, heights {:.1}–{:.1} m, triangulated in {:.2} s",
        t.num_points(),
        t.num_triangles(),
        lo[2],
        hi[2],
        t0.elapsed().as_secs_f64()
    );
    for (interval, index) in [(5.0, 5), (1.0, 5), (0.5, 10), (0.25, 4)] {
        let t0 = std::time::Instant::now();
        let c = t.contours(interval, index).unwrap();
        let made = t0.elapsed().as_secs_f64();
        let points: usize = c.iter().map(|l| l.points.len()).sum();
        let t1 = std::time::Instant::now();
        let dxf = ohl_io::contours::dxf(&c);
        let dxf_s = t1.elapsed().as_secs_f64();
        let t2 = std::time::Instant::now();
        let (zip, _) = ohl_io::contours::shapefile_zip(&c, "EPSG:2056").unwrap();
        let shp_s = t2.elapsed().as_secs_f64();
        println!(
            "interval {interval} m: {} lines, {points} points, made in {made:.3} s; DXF {:.1} MB \
             in {dxf_s:.2} s; shapefile zip {:.1} MB in {shp_s:.2} s",
            c.len(),
            dxf.len() as f64 / 1e6,
            zip.len() as f64 / 1e6
        );
    }
}
