// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of the height model: fixtures written here (float and integer
//! GeoTIFFs, ESRI ASCII grids), imported, read back.

use std::path::{Path, PathBuf};

use crate::height::*;

fn scratch(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-height-{name}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A smooth hill with a cliff: heights at (x, y).
pub(crate) fn ground(x: f64, y: f64) -> f64 {
    500.0
        + 40.0 * ((x - 2_600_000.0) / 300.0).sin() * ((y - 1_200_000.0) / 200.0).cos()
        + if x > 2_600_700.0 { 25.0 } else { 0.0 }
}

/// Writes a GeoTIFF of `cols` × `rows` samples `s` apart, its north-west
/// corner at (`x0`, `y0`), EPSG `epsg`; -9999 where `hole`; 16-bit
/// integers or 32-bit floats.
pub(crate) fn write_tif(
    path: &Path,
    (x0, y0, s): (f64, f64, f64),
    (cols, rows): (u32, u32),
    epsg: u16,
    hole: impl Fn(u32, u32) -> bool,
    int16: bool,
) {
    use tiff::encoder::{Compression, TiffEncoder, colortype};
    use tiff::tags::Tag;
    let file = std::fs::File::create(path).unwrap();
    let mut enc = TiffEncoder::new(file)
        .unwrap()
        .with_compression(Compression::Deflate(Default::default()));
    let mut v = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let x = x0 + (f64::from(c) + 0.5) * s;
            let y = y0 - (f64::from(r) + 0.5) * s;
            v.push(if hole(c, r) { -9999.0 } else { ground(x, y) });
        }
    }
    macro_rules! tags {
        ($img:expr) => {
            $img.encoder()
                .write_tag(Tag::ModelPixelScaleTag, &[s, s, 0.0][..])
                .unwrap();
            $img.encoder()
                .write_tag(Tag::ModelTiepointTag, &[0.0f64, 0.0, 0.0, x0, y0, 0.0][..])
                .unwrap();
            $img.encoder()
                .write_tag(
                    Tag::GeoKeyDirectoryTag,
                    &[1u16, 1, 0, 2, 1025, 0, 1, 1, 3072, 0, 1, epsg][..],
                )
                .unwrap();
            $img.encoder().write_tag(Tag::GdalNodata, "-9999").unwrap();
        };
    }
    if int16 {
        let mut img = enc.new_image::<colortype::GrayI16>(cols, rows).unwrap();
        tags!(img);
        let d: Vec<i16> = v.iter().map(|h| h.round() as i16).collect();
        img.write_data(&d).unwrap();
    } else {
        let mut img = enc.new_image::<colortype::Gray32Float>(cols, rows).unwrap();
        tags!(img);
        let d: Vec<f32> = v.iter().map(|h| *h as f32).collect();
        img.write_data(&d).unwrap();
    }
}

/// Writes an ESRI ASCII grid (corner form) with a `.prj` naming `epsg`.
fn write_asc(path: &Path, (x0, y0, s): (f64, f64, f64), (cols, rows): (u32, u32), epsg: u16) {
    let mut t = format!(
        "ncols {cols}\nnrows {rows}\nxllcorner {x0}\nyllcorner {}\ncellsize {s}\n\
         NODATA_value -9999\n",
        y0 - f64::from(rows) * s
    );
    for r in 0..rows {
        for c in 0..cols {
            let x = x0 + (f64::from(c) + 0.5) * s;
            let y = y0 - (f64::from(r) + 0.5) * s;
            t.push_str(&format!("{:.3} ", ground(x, y)));
        }
        t.push('\n');
    }
    std::fs::write(path, t).unwrap();
    std::fs::write(
        path.with_extension("prj"),
        format!(
            "PROJCS[\"x\",GEOGCS[\"y\",AUTHORITY[\"EPSG\",\"4150\"]],AUTHORITY[\"EPSG\",\"{epsg}\"]]"
        ),
    )
    .unwrap();
}

/// Four 400 × 300 float tiles (2 m) side by side, a gap in the last.
pub(crate) fn four_tiles(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (k, (dx, dy)) in [(0.0, 0.0), (800.0, 0.0), (0.0, -600.0), (800.0, -600.0)]
        .into_iter()
        .enumerate()
    {
        let p = dir.join(format!("h{k}.tif"));
        write_tif(
            &p,
            (2_600_000.0 + dx, 1_200_000.0 + dy, 2.0),
            (400, 300),
            2056,
            |c, r| k == 3 && (100..120).contains(&c) && (50..60).contains(&r),
            false,
        );
        out.push(p);
    }
    out
}

fn watch_run<T>(f: impl FnOnce(&Watch<'_>) -> T) -> T {
    let stage = |_: &str, _: &'static str, _: u64| {};
    let done = |_: u64| {};
    let never = || false;
    let keeping = || true;
    f(&Watch {
        stage: &stage,
        done: &done,
        stopped: &never,
        keeping: &keeping,
        threads: 0,
    })
}

fn everywhere() -> Extent {
    Extent {
        near: f64::INFINITY,
        far_level: 0,
        far: f64::INFINITY,
    }
}

#[test]
fn tiles_round_trip_at_one_centimetre() {
    let mut h: Vec<f32> = (0..SIDE * SIDE)
        .map(|i| (1234.567 + (i % 300) as f64 * 0.137 - (i / SIDE) as f64 * 0.4) as f32)
        .collect();
    h[17] = f32::NAN;
    h[SIDE * SIDE - 1] = f32::NAN;
    let back = decode(&encode(&h)).unwrap();
    for (a, b) in h.iter().zip(&back) {
        if a.is_nan() {
            assert!(b.is_nan());
        } else {
            assert!((a - b).abs() <= 0.005 + 1e-4, "{a} {b}");
        }
    }
    // A plane: the residuals vanish, the tile is small.
    let plane: Vec<f32> = (0..SIDE * SIDE)
        .map(|i| 400.0 + (i % SIDE) as f32 * 0.5 + (i / SIDE) as f32 * 0.25)
        .collect();
    assert!(encode(&plane).len() < 2_000, "{}", encode(&plane).len());
    assert_eq!(deviation(&plane), 0.0);
}

/// Packed for browsers: the same bytes inside, holes and all; a damaged
/// tile refused, never a panic.
#[test]
fn a_tile_for_browsers_holds_the_same_bytes() {
    let unpack = |z: &[u8]| {
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(z), &mut out).unwrap();
        out
    };
    let len = |d: &[u8]| u32::from_le_bytes(d[2..6].try_into().unwrap()) as usize;
    let mut h: Vec<f32> = (0..SIDE * SIDE).map(|i| (i % 977) as f32 * 0.31).collect();
    for hole in [false, true] {
        if hole {
            h[5] = f32::NAN;
        }
        let kept = encode(&h);
        let web = for_browsers(&kept).unwrap();
        assert_eq!(kept[..2], web[..2]);
        let (k, w) = (len(&kept), len(&web));
        let plain = zstd::bulk::decompress(&kept[6..6 + k], 4 * SIDE * SIDE).unwrap();
        assert!(unpack(&web[6..6 + w]) == plain);
        assert_eq!(web.len() > 6 + w, hole);
        if hole {
            let most = (SIDE * SIDE).div_ceil(8);
            let mask = zstd::bulk::decompress(&kept[6 + k..], most).unwrap();
            assert!(unpack(&web[6 + w..]) == mask);
        }
        for cut in [0, 1, 5, 6, 40, kept.len() / 2] {
            assert!(for_browsers(&kept[..cut]).is_err() && decode(&kept[..cut]).is_err());
        }
    }
    let mut long = encode(&h);
    long[2..6].fill(0xff);
    assert!(for_browsers(&long).is_err());
}

/// What packing a tile for a browser takes
/// (docs/development/performance.md): `cargo test --release -p
/// ohl-background --lib browser_packing -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, in release"]
fn browser_packing_rate() {
    // Hills with a grain of some decimetres, as a survey's ground has.
    let h: Vec<f32> = (0..SIDE * SIDE)
        .map(|k| {
            let (x, y) = ((k % SIDE) as f64, (k / SIDE) as f64);
            let grain = (k.wrapping_mul(2_654_435_761) >> 13) % 40;
            (600.0 + 80.0 * (x / 60.0).sin() * (y / 75.0).cos() + grain as f64 * 0.01) as f32
        })
        .collect();
    let kept = encode(&h);
    let started = std::time::Instant::now();
    let mut web = Vec::new();
    for _ in 0..200 {
        web = for_browsers(&kept).unwrap();
    }
    let each = started.elapsed().as_secs_f64() * 1e3 / 200.0;
    println!(
        "kept {} bytes, for a browser {} bytes, {each:.2} ms each",
        kept.len(),
        web.len()
    );
}

/// The deviation is measured from the triangles the coarser level is
/// drawn with: z = x·y is bilinear (a bilinear measure would see none),
/// but the coarse cell's diagonal misses its centre.
#[test]
fn the_deviation_is_measured_from_the_triangles_drawn() {
    let h: Vec<f32> = (0..SIDE * SIDE)
        .map(|k| ((k % SIDE) * (k / SIDE)) as f32 * 0.01)
        .collect();
    // At each coarse cell's centre: i·j against ((i+1)(j−1) +
    // (i−1)(j+1)) / 2 = i·j − 1 (× 0.01 m).
    assert!((deviation(&h) - 0.01).abs() < 1e-3, "{}", deviation(&h));
}

#[test]
fn a_folder_of_geotiffs_is_kept_as_a_pyramid_around_the_line() {
    let dir = scratch("import");
    let files = four_tiles(&dir);
    assert_eq!(height_files(std::slice::from_ref(&dir)), files);
    let sources: Vec<Source> = files.iter().map(|f| scan(f).unwrap()).collect();
    assert_eq!(sources[0].epsg, Some(2056));
    assert_eq!((sources[0].x, sources[0].y), (2_600_001.0, 1_199_999.0));
    // A line along the north edge; full detail within 100 m, coarser
    // (level 2) within 700 m.
    let line = vec![vec![[2_600_000.0, 1_199_950.0], [2_601_600.0, 1_199_950.0]]];
    let extent = Extent {
        near: 100.0,
        far_level: 2,
        far: 700.0,
    };
    let p = plan(&sources, "EPSG:2056", &line, extent).unwrap();
    assert_eq!((p.model.cols, p.model.rows), (800, 600));
    // Level 0: one row of tiles (512 m) along the line, 4 across.
    assert_eq!(p.tiles[0].len(), 4);
    assert!(p.tiles[0].iter().all(|t| t.1 == 0));
    let (bytes, took) = p.estimate(&sources);
    assert!(bytes > 0 && took > std::time::Duration::ZERO);
    let project = dir.join("p.ohl");
    let mut store = HeightStore::open(&project).unwrap();
    let done = watch_run(|w| store.import(&sources, &p, "tiles", w)).unwrap();
    assert_eq!(done.tiles[0], 4);
    let m = store.model().unwrap().unwrap();
    assert_eq!(m, done.model);
    assert!(m.lo > 400.0 && m.hi < 600.0);
    // Level 0 reads back the sources' heights to 1 cm.
    let t = store.tile(0, 1, 0).unwrap().unwrap();
    for (i, j) in [(0usize, 0usize), (37, 200), (256, 256), (128, 5)] {
        let x = m.x0 + (256.0 + i as f64) * 2.0;
        let y = m.y0 - j as f64 * 2.0;
        let want = ground(x, y) as f32;
        assert!((t.h[j * SIDE + i] - want).abs() < 0.006, "{i} {j}");
    }
    // Level 2 samples are level 0's samples.
    let t2 = store.tile(2, 0, 0).unwrap().unwrap();
    let x = m.x0 + 8.0 * 3.0;
    let y = m.y0 - 8.0 * 5.0;
    assert!((t2.h[5 * SIDE + 3] - ground(x, y) as f32).abs() < 0.006);
    assert!(t2.dev > 0.0, "the hill bends between the coarse samples");
    let index = store.index().unwrap();
    assert!(!index.contains_key(&(0, 0, 1)), "beyond full detail");
    assert!(index.contains_key(&(2, 0, 0)));
    assert!(store.bytes().unwrap() > 0);
    // A new import replaces it; deleting removes it.
    let again = watch_run(|w| store.import(&sources, &p, "again", w)).unwrap();
    assert_eq!(again.model.source, "again");
    assert!(store.delete().unwrap());
    assert!(store.model().unwrap().is_none());
    assert!(HeightStore::read_only(&project).unwrap().is_none());
}

#[test]
fn the_gap_in_a_file_stays_no_data() {
    let dir = scratch("gap");
    let files = four_tiles(&dir);
    let sources: Vec<Source> = files.iter().map(|f| scan(f).unwrap()).collect();
    let p = plan(&sources, "", &[], everywhere()).unwrap();
    let mut store = HeightStore::open(&dir.join("p.ohl")).unwrap();
    watch_run(|w| store.import(&sources, &p, "all", w)).unwrap();
    // File 3's gap: columns 100–119, rows 50–59 of the file at (400, 300)
    // on the grid → tile (1, 1), sample (400 + 110 − 256, 300 + 55 − 256).
    let t = store.tile(0, 1, 1).unwrap().unwrap();
    assert!(t.h[(55 + 44) * SIDE + 254].is_nan());
    assert!(!t.h[(70 + 44) * SIDE + 254].is_nan());
}

#[test]
fn a_stopped_import_keeps_nothing() {
    let dir = scratch("stop");
    let files = four_tiles(&dir);
    let sources: Vec<Source> = files.iter().map(|f| scan(f).unwrap()).collect();
    let p = plan(&sources, "", &[], everywhere()).unwrap();
    let mut store = HeightStore::open(&dir.join("p.ohl")).unwrap();
    watch_run(|w| store.import(&sources, &p, "first", w)).unwrap();
    let before = store.index().unwrap();
    let stage = |_: &str, _: &'static str, _: u64| {};
    let n = std::sync::atomic::AtomicU64::new(0);
    let done = |_: u64| {
        n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    };
    let stopped = || n.load(std::sync::atomic::Ordering::Relaxed) >= 1;
    let keeping = || true;
    let w = Watch {
        stage: &stage,
        done: &done,
        stopped: &stopped,
        keeping: &keeping,
        threads: 0,
    };
    let e = store.import(&sources, &p, "second", &w).unwrap_err();
    assert_eq!(e, STOPPED);
    assert_eq!(store.model().unwrap().unwrap().source, "first");
    assert_eq!(store.index().unwrap(), before);
}

#[test]
fn grids_and_systems_must_agree() {
    let dir = scratch("refuse");
    let a = dir.join("a.tif");
    let b = dir.join("b.tif");
    let flat = |_: u32, _: u32| false;
    write_tif(
        &a,
        (2_600_000.0, 1_200_000.0, 2.0),
        (10, 10),
        2056,
        flat,
        false,
    );
    // Shifted by half a sample.
    write_tif(
        &b,
        (2_600_021.0, 1_200_000.0, 2.0),
        (10, 10),
        2056,
        flat,
        false,
    );
    let s = [scan(&a).unwrap(), scan(&b).unwrap()];
    assert!(
        common_grid(&s)
            .unwrap_err()
            .contains("not on the other files' grid")
    );
    write_tif(
        &b,
        (2_600_020.0, 1_200_000.0, 1.0),
        (10, 10),
        2056,
        flat,
        false,
    );
    let s = [scan(&a).unwrap(), scan(&b).unwrap()];
    let e = common_grid(&s).unwrap_err();
    assert!(e.contains("one spacing only"), "{e}");
    write_tif(
        &b,
        (2_600_020.0, 1_200_000.0, 2.0),
        (10, 10),
        32632,
        flat,
        false,
    );
    let s = [scan(&a).unwrap(), scan(&b).unwrap()];
    assert!(common_grid(&s).unwrap_err().contains("different systems"));
}

#[test]
fn ascii_grids_and_integer_tiffs_are_read() {
    let dir = scratch("asc");
    let a = dir.join("a.asc");
    write_asc(&a, (2_600_000.0, 1_200_000.0, 5.0), (40, 30), 2056);
    let s = scan(&a).unwrap();
    assert_eq!(s.epsg, Some(2056));
    assert_eq!(
        (s.x, s.y, s.cols, s.rows),
        (2_600_002.5, 1_199_997.5, 40, 30)
    );
    let h = read_heights(&s).unwrap();
    assert!((f64::from(h[41]) - ground(2_600_007.5, 1_199_992.5)).abs() < 1e-3);
    let i = dir.join("i.tif");
    write_tif(
        &i,
        (2_600_000.0, 1_200_000.0, 5.0),
        (40, 30),
        2056,
        |c, _| c == 0,
        true,
    );
    let si = scan(&i).unwrap();
    let hi = read_heights(&si).unwrap();
    assert!(hi[0].is_nan());
    assert!((f64::from(hi[41]) - ground(2_600_007.5, 1_199_992.5)).abs() <= 0.5);
    // Both on one grid: the integer file, later by name, wins where both are.
    let both = [s, si];
    let p = plan(&both, "EPSG:2056", &[], everywhere()).unwrap();
    let mut store = HeightStore::open(&dir.join("p.ohl")).unwrap();
    watch_run(|w| store.import(&both, &p, "asc", w)).unwrap();
    let t = store.tile(0, 0, 0).unwrap().unwrap();
    assert_eq!(t.h[SIDE + 1], hi[41]);
    // Where the integer file has no data, the ASCII grid's height.
    assert!((t.h[SIDE] - h[40]).abs() < 0.006);
}

#[test]
fn tiles_far_from_the_line_are_left_out() {
    let lo = [0.0, 0.0];
    let hi = [10.0, 10.0];
    assert_eq!(
        rect_to_lines(lo, hi, &[vec![[-5.0, 5.0], [15.0, 5.0]]]),
        0.0
    );
    assert!((rect_to_lines(lo, hi, &[vec![[13.0, 14.0], [20.0, 20.0]]]) - 5.0).abs() < 1e-9);
    assert!((rect_to_lines(lo, hi, &[vec![[-3.0, 0.0], [-3.0, 10.0]]]) - 3.0).abs() < 1e-9);
    assert_eq!(rect_to_lines(lo, hi, &[]), f64::INFINITY);
}

/// The plainer codec the stored one was weighed against: 1 cm steps
/// above the tile's lowest, as 16-bit integers (two byte planes), Zstandard at
/// the same level; `None` where a tile spans more than 655 m.
fn encode_u16_offset(h: &[f32]) -> Option<Vec<u8>> {
    let q: Vec<i64> = h
        .iter()
        .map(|v| {
            if v.is_nan() {
                i64::MIN
            } else {
                (f64::from(*v) / STEP).round() as i64
            }
        })
        .collect();
    let lo = q.iter().copied().filter(|v| *v != i64::MIN).min()?;
    let hi = q.iter().copied().max()?;
    if hi - lo > 65_534 {
        return None;
    }
    let n = q.len();
    let mut planes = vec![0u8; 2 * n];
    for (k, v) in q.iter().enumerate() {
        // No data: 65 535.
        let u = if *v == i64::MIN {
            u16::MAX
        } else {
            (v - lo) as u16
        };
        planes[k] = u.to_le_bytes()[0];
        planes[n + k] = u.to_le_bytes()[1];
    }
    let mut out = lo.to_le_bytes().to_vec();
    out.extend(zstd::bulk::compress(&planes, 9).ok()?);
    Some(out)
}

/// Measures the stored codec against [`encode_u16_offset`] on every tile
/// of a project's height model (size and time):
/// `OHL_HEIGHT_BENCH_PROJECT=<copy.ohl> cargo test --release -p
/// ohl-background codec_comparison -- --ignored --nocapture`.
#[test]
#[ignore = "measurement on a project of your own"]
fn codec_comparison() {
    use std::time::{Duration, Instant};
    let Some(file) = std::env::var_os("OHL_HEIGHT_BENCH_PROJECT") else {
        return;
    };
    let store = HeightStore::read_only(Path::new(&file)).unwrap().unwrap();
    let index = store.index().unwrap();
    // Per level: tiles, stored bytes, encode and decode time; the
    // 16-bit codec's bytes, its encode and decode time, tiles it cannot
    // keep.
    type Row = (
        usize,
        usize,
        Duration,
        Duration,
        usize,
        Duration,
        Duration,
        usize,
    );
    let mut rows: std::collections::BTreeMap<u8, Row> = Default::default();
    for &(level, tx, ty) in index.keys() {
        let t = store.tile(level, tx, ty).unwrap().unwrap();
        let r = rows.entry(level).or_default();
        r.0 += 1;
        let at = Instant::now();
        let a = encode(&t.h);
        r.2 += at.elapsed();
        r.1 += a.len();
        let at = Instant::now();
        let back = decode(&a).unwrap();
        r.3 += at.elapsed();
        assert_eq!(back.len(), t.h.len());
        let at = Instant::now();
        match encode_u16_offset(&t.h) {
            Some(b) => {
                r.5 += at.elapsed();
                r.4 += b.len();
                let at = Instant::now();
                let planes = zstd::bulk::decompress(&b[8..], 2 * SIDE * SIDE).unwrap();
                let _: Vec<f32> = (0..SIDE * SIDE)
                    .map(|k| u16::from_le_bytes([planes[k], planes[SIDE * SIDE + k]]) as f32)
                    .collect();
                r.6 += at.elapsed();
            }
            None => r.7 += 1,
        }
    }
    println!("level tiles  stored_kB/tile enc_ms dec_ms  u16_kB/tile enc_ms dec_ms  u16_refused");
    for (level, r) in rows {
        let per = |b: usize, n: usize| b as f64 / n.max(1) as f64 / 1e3;
        let ms = |d: Duration, n: usize| d.as_secs_f64() * 1e3 / n.max(1) as f64;
        println!(
            "{level:>5} {:>6} {:>13.1} {:>6.2} {:>6.2} {:>12.1} {:>6.2} {:>6.2} {:>6}",
            r.0,
            per(r.1, r.0),
            ms(r.2, r.0),
            ms(r.3, r.0),
            per(r.4, r.0 - r.7),
            ms(r.5, r.0 - r.7),
            ms(r.6, r.0 - r.7),
            r.7
        );
    }
}

/// Measures an import (the times of each step, the tiles, the bytes):
/// `OHL_HEIGHT_BENCH_PROJECT=<copy.ohl> OHL_HEIGHT_BENCH_DIR=<folder>
/// OHL_HEIGHT_BENCH_LINE=<polylines.json> OHL_HEIGHT_BENCH_EXTENT=2,3,50`
/// (full detail within 2 km, level 3 beyond, to 50 km; `2,3,inf`:
/// everywhere; `estimate` after them: the estimate only) `cargo test
/// --release -p ohl-background import_measurement -- --ignored
/// --nocapture`, under `/usr/bin/time -l` for the peak memory.
#[test]
#[ignore = "measurement on a project of your own"]
fn import_measurement() {
    use std::time::Instant;
    let var = |k: &str| std::env::var(k).ok();
    let (Some(project), Some(dir)) = (var("OHL_HEIGHT_BENCH_PROJECT"), var("OHL_HEIGHT_BENCH_DIR"))
    else {
        return;
    };
    let lines: Vec<Vec<[f64; 2]>> = var("OHL_HEIGHT_BENCH_LINE")
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        .unwrap_or_default();
    let ext = var("OHL_HEIGHT_BENCH_EXTENT").unwrap_or_else(|| "2,3,50".into());
    let e: Vec<&str> = ext.split(',').collect();
    let km = |s: &str| {
        if s == "inf" {
            f64::INFINITY
        } else {
            s.parse::<f64>().unwrap() * 1000.0
        }
    };
    let extent = Extent {
        near: km(e[0]),
        far_level: e[1].parse().unwrap(),
        far: km(e[2]),
    };
    let t = Instant::now();
    let files = height_files(&[PathBuf::from(&dir)]);
    let sources: Vec<Source> = files.iter().map(|f| scan(f).unwrap()).collect();
    println!(
        "scan: {} files in {:.1} s",
        sources.len(),
        t.elapsed().as_secs_f64()
    );
    let t = Instant::now();
    let p = plan(&sources, "EPSG:2056", &lines, extent).unwrap();
    let (bytes, took) = p.estimate(&sources);
    println!(
        "plan: {:.2} s; tiles by level {:?}; {} files ({} MB) read; estimate {:.0} MB, {:.0} s",
        t.elapsed().as_secs_f64(),
        p.tiles.iter().map(Vec::len).collect::<Vec<_>>(),
        p.read.len(),
        p.source_bytes(&sources) / 1_000_000,
        bytes as f64 / 1e6,
        took.as_secs_f64()
    );
    if e.get(3) == Some(&"estimate") {
        return;
    }
    let before = std::fs::metadata(&project).unwrap().len();
    let mut store = HeightStore::open(Path::new(&project)).unwrap();
    let done = watch_run(|w| store.import(&sources, &p, &dir, w)).unwrap();
    drop(store);
    let after = std::fs::metadata(&project).unwrap().len();
    println!(
        "import: {:.1} s; tiles by level {:?}; tile bytes {:.1} MB ({:.0} B/tile); file {:+.1} MB",
        done.took.as_secs_f64(),
        done.tiles,
        done.bytes as f64 / 1e6,
        done.bytes as f64 / done.tiles.iter().sum::<usize>().max(1) as f64,
        (after as f64 - before as f64) / 1e6
    );
    let t = Instant::now();
    let s = HeightStore::read_only(Path::new(&project))
        .unwrap()
        .unwrap();
    let index = s.index().unwrap();
    println!(
        "open: model and index of {} tiles in {:.3} s",
        index.len(),
        t.elapsed().as_secs_f64()
    );
}

/// The lenient LZW reader against the tiff crate's on the files of a
/// folder: the same heights where the crate reads a file; the files only
/// it reads counted (and their samples left without data):
/// `OHL_HEIGHT_BENCH_DIR=<folder> cargo test --release -p ohl-background
/// lenient_lzw_on_a_folder -- --ignored --nocapture`.
#[test]
#[ignore = "measurement on files of your own"]
fn lenient_lzw_on_a_folder() {
    let Some(dir) = std::env::var_os("OHL_HEIGHT_BENCH_DIR") else {
        return;
    };
    let files = height_files(&[PathBuf::from(dir)]);
    let (mut same, mut only_lenient, mut gaps) = (0, Vec::new(), 0usize);
    for f in &files {
        let s = scan(f).unwrap();
        let mut d =
            tiff::decoder::Decoder::new(std::io::BufReader::new(std::fs::File::open(f).unwrap()))
                .unwrap();
        let strict = d.read_image().is_ok();
        let lenient = read_lzw_tiff(f, s.cols, s.rows, Some(-9999.0)).unwrap();
        if strict {
            let h = read_heights(&s).unwrap();
            let bad: Vec<(usize, f32, f32)> = h
                .iter()
                .zip(&lenient)
                .enumerate()
                .filter(|(_, (a, b))| !(a == b || (a.is_nan() && b.is_nan())))
                .map(|(i, (a, b))| (i, *a, *b))
                .collect();
            assert!(
                bad.is_empty(),
                "{}: {} differ, {:?}",
                f.display(),
                bad.len(),
                &bad[..bad.len().min(5)]
            );
            same += 1;
        } else {
            gaps += lenient.iter().filter(|v| v.is_nan()).count();
            only_lenient.push(f.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    println!(
        "{} files: {same} read alike by both, {} only by the lenient reader ({gaps} samples \
         without data in them): {:?}",
        files.len(),
        only_lenient.len(),
        &only_lenient[..only_lenient.len().min(10)]
    );
}

/// The lenient LZW reader reads what the tiff crate writes: floats
/// without predictor, 16-bit integers with the horizontal one.
#[test]
fn the_lenient_lzw_reader_reads_lzw_tiffs() {
    use tiff::encoder::{Compression, Predictor, TiffEncoder, colortype};
    let dir = scratch("lzw");
    let (cols, rows) = (300u32, 70u32);
    let v: Vec<f32> = (0..cols * rows)
        .map(|k| {
            ground(
                f64::from(k % cols) * 3.0 + 2_600_000.0,
                f64::from(k / cols) * 3.0 + 1_200_000.0,
            ) as f32
        })
        .collect();
    let a = dir.join("f.tif");
    let mut enc = TiffEncoder::new(std::fs::File::create(&a).unwrap())
        .unwrap()
        .with_compression(Compression::Lzw);
    enc.write_image::<colortype::Gray32Float>(cols, rows, &v)
        .unwrap();
    assert_eq!(read_lzw_tiff(&a, cols, rows, None).unwrap(), v);
    let b = dir.join("i.tif");
    let vi: Vec<i16> = v.iter().map(|h| (*h - 520.0).round() as i16).collect();
    let mut enc = TiffEncoder::new(std::fs::File::create(&b).unwrap())
        .unwrap()
        .with_compression(Compression::Lzw)
        .with_predictor(Predictor::Horizontal);
    enc.write_image::<colortype::GrayI16>(cols, rows, &vi)
        .unwrap();
    let back = read_lzw_tiff(&b, cols, rows, None).unwrap();
    assert!(back.iter().zip(&vi).all(|(a, b)| *a == f32::from(*b)));
}

/// One TIFF read leniently against the same file as an ESRI ASCII grid
/// written by another program: `OHL_HEIGHT_CMP=<tif>,<asc>`.
#[test]
#[ignore = "measurement on files of your own"]
fn lenient_lzw_against_an_ascii_grid() {
    let Some(pair) = std::env::var("OHL_HEIGHT_CMP").ok() else {
        return;
    };
    let (tif, asc) = pair.split_once(',').unwrap();
    let s = scan(Path::new(tif)).unwrap();
    let a = read_heights(&scan(Path::new(asc)).unwrap()).unwrap();
    let l = read_lzw_tiff(Path::new(tif), s.cols, s.rows, Some(-9999.0)).unwrap();
    let nan = l.iter().filter(|v| v.is_nan()).count();
    let first = l.iter().position(|v| v.is_nan());
    let worst = a
        .iter()
        .zip(&l)
        .filter(|(_, b)| !b.is_nan())
        .map(|(x, y)| (x - y).abs())
        .fold(0f32, f32::max);
    println!("{nan} without data (first at {first:?}), largest difference elsewhere {worst} m");
}

/// The tiles within a reach of the line, found by halves of the grid, are
/// those a look at every tile with every span finds.
#[test]
fn the_tiles_near_the_line_are_those_of_a_look_at_each() {
    let model = HeightModel {
        source: String::new(),
        crs: String::new(),
        x0: 2_600_000.0,
        y0: 1_200_000.0,
        spacing: 2.0,
        cols: 12_345,
        rows: 6_789,
        levels: grid_levels(12_345, 6_789),
        near: 0.0,
        far_level: 3,
        far: 0.0,
        lo: 0.0,
        hi: 0.0,
    };
    let mut seed = 7u64;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as f64 / f64::from(1u32 << 31)
    };
    let mut at = [2_601_000.0, 1_199_000.0];
    let mut lines = vec![Vec::new(), vec![[2_620_000.3, 1_190_000.7]]];
    for _ in 0..60 {
        lines[0].push(at);
        at = [
            at[0] + 700.0 * next() - 100.0,
            at[1] - 400.0 * next() + 80.0,
        ];
    }
    for level in 0..model.levels {
        let (nx, ny) = model.tiles(level);
        for reach in [0.0, 150.0, 2_000.0] {
            let mut got = Vec::new();
            let all = segments(&lines);
            tiles_near(&model, level, ([0, 0], [nx, ny]), &all, reach, &mut got);
            got.sort_unstable_by_key(|&(tx, ty)| (ty, tx));
            let each: Vec<(u32, u32)> = (0..ny)
                .flat_map(|ty| (0..nx).map(move |tx| (tx, ty)))
                .filter(|&(tx, ty)| {
                    let (lo, hi) = model.tile_bounds(level, tx, ty);
                    rect_to_lines(lo, hi, &lines) <= reach
                })
                .collect();
            assert!(!got.is_empty());
            assert_eq!(got, each, "level {level}, within {reach} m");
        }
    }
    // A span in line with an edge of a tile but beyond it does not touch it.
    let (lo, hi) = ([0.0, 0.0], [10.0, 10.0]);
    assert_eq!(
        rect_to_lines(lo, hi, &[vec![[20.0, 10.0], [30.0, 10.0]]]),
        10.0
    );
}

/// A little-endian TIFF of 4 × 4 floats in one LZW tile of `tile` samples
/// (its data one byte).
fn tiled(tile: (u32, u32)) -> Vec<u8> {
    let tags: [(u16, u32); 11] = [
        (256, 4),
        (257, 4),
        (258, 32),
        (259, 5),
        (262, 1),
        (277, 1),
        (322, tile.0),
        (323, tile.1),
        (324, 8),
        (325, 1),
        (339, 3),
    ];
    let mut out = b"II\x2a\x00".to_vec();
    out.extend(16u32.to_le_bytes());
    out.extend([0u8; 8]);
    out.extend((tags.len() as u16).to_le_bytes());
    for (tag, value) in tags {
        out.extend(tag.to_le_bytes());
        out.extend(4u16.to_le_bytes());
        out.extend(1u32.to_le_bytes());
        out.extend(value.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes());
    out
}

/// Sizes a file states are checked before memory is taken for them.
#[test]
fn a_height_file_of_impossible_sizes_is_refused() {
    let dir = scratch("sizes");
    let f = dir.join("t.tif");
    for tile in [(0, 0), (0, 16), (u32::MAX, u32::MAX), (1 << 20, 1 << 20)] {
        std::fs::write(&f, tiled(tile)).unwrap();
        assert!(read_lzw_tiff(&f, 4, 4, None).is_err(), "{tile:?}");
    }
    let e = read_lzw_tiff(&f, u32::MAX, u32::MAX, None).unwrap_err();
    assert!(!e.is_empty());
    let asc = dir.join("a.asc");
    let grid = |cols: &str, rows: &str, data: &str| {
        std::fs::write(
            &asc,
            format!("ncols {cols}\nnrows {rows}\nxllcorner 0\nyllcorner 0\ncellsize 1\n{data}\n"),
        )
        .unwrap();
        read_heights(&scan(&asc).unwrap())
    };
    assert_eq!(grid("2", "2", "1 2 3 4").unwrap().len(), 4);
    let e = grid("4000000000", "4000000000", "1 2 3 4").unwrap_err();
    assert!(e.contains("samples"), "{e}");
    assert!(grid("40000", "40000", "1 2 3 4").is_err());
    assert!(grid("2", "2", "1 2 3 4 5").is_err());
}

/// A height model whose numbers no import wrote is not reckoned with.
#[test]
fn a_height_model_no_import_wrote_is_refused() {
    let dir = scratch("model");
    let path = dir.join("p.ohl");
    drop(HeightStore::open(&path).unwrap());
    let put = |cols: i64, levels: i64, far_level: i64, spacing: f64| {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!(
            "DELETE FROM height_model;
             INSERT INTO height_model (id, source, x0, y0, spacing, cols, rows, levels, near,
                 far_level, far, lo, hi)
             VALUES (1, '', 0, 0, {spacing}, {cols}, 100, {levels}, 0, {far_level}, 0, 0, 1);"
        ))
        .unwrap();
        HeightStore::open(&path).unwrap().model()
    };
    assert!(put(100, 1, 0, 2.0).unwrap().is_some());
    for (cols, levels, far_level, spacing) in [
        (0, 1, 0, 2.0),
        (100, 0, 0, 2.0),
        (100, 200, 0, 2.0),
        (100, 2, 2, 2.0),
        (100, 1, 0, 0.0),
        (100, 1, 0, -1.0),
    ] {
        let e = put(cols, levels, far_level, spacing).unwrap_err();
        assert!(e.contains("not a height model"), "{e}");
    }
}
