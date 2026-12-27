// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of the photo tiles: invented pictures whose colour follows from
//! the place, cut into tiles and read back at their places.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::corridor::Corridor;
use crate::height::{UNWATCHED, Watch};
use crate::make::{self, Progress, Wish};
use crate::photo::import::{Imported, PhotoFiles, STOPPED, Wanted, photo_files};
use crate::photo::*;

fn scratch(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-photo-{name}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The invented ground's colour at (x, y): it changes over some hundred
/// metres, so a tile at the wrong place shows and a JPEG keeps it.
fn colour(x: f64, y: f64) -> [u8; 3] {
    let c = |a: f64| (128.0 + 90.0 * a.sin()) as u8;
    [c(x / 130.0), c(y / 170.0), c((x + y) / 210.0)]
}

/// Writes an RGB GeoTIFF of `n` × `n` pixels of `px` m, its corner at `at`;
/// `paint` gives each pixel (column, row, its place's colour).
fn write(
    path: &Path,
    at: [f64; 2],
    px: f64,
    n: u32,
    epsg: u16,
    paint: impl Fn(u32, u32, [u8; 3]) -> [u8; 3],
) {
    use tiff::encoder::{Compression, TiffEncoder, colortype};
    use tiff::tags::Tag;
    let mut enc = TiffEncoder::new(std::fs::File::create(path).unwrap())
        .unwrap()
        .with_compression(Compression::Deflate(Default::default()));
    let mut img = enc.new_image::<colortype::RGB8>(n, n).unwrap();
    let e = img.encoder();
    e.write_tag(Tag::ModelPixelScaleTag, &[px, px, 0.0][..])
        .unwrap();
    e.write_tag(
        Tag::ModelTiepointTag,
        &[0.0f64, 0.0, 0.0, at[0], at[1], 0.0][..],
    )
    .unwrap();
    e.write_tag(
        Tag::GeoKeyDirectoryTag,
        &[1u16, 1, 0, 2, 1025, 0, 1, 1, 3072, 0, 1, epsg][..],
    )
    .unwrap();
    e.write_tag(Tag::GdalNodata, "7").unwrap();
    let mut v = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let x = at[0] + (f64::from(c) + 0.5) * px;
            let y = at[1] - (f64::from(r) + 0.5) * px;
            v.extend(paint(c, r, colour(x, y)));
        }
    }
    img.write_data(&v).unwrap();
}

const X: f64 = 2_600_000.0;
const Y: f64 = 1_200_000.0;

fn plain(_: u32, _: u32, c: [u8; 3]) -> [u8; 3] {
    c
}

/// Twelve pictures of 300 m side by side (4 × 3), pixels of 0.5 m, and two
/// coarse ones of 1 200 m with pixels of 4 m that also reach south of them.
fn country(dir: &Path) {
    for r in 0..3 {
        for c in 0..4 {
            let at = [X + 300.0 * f64::from(c), Y - 300.0 * f64::from(r)];
            write(
                &dir.join(format!("fine_{r}{c}.tif")),
                at,
                0.5,
                600,
                2056,
                plain,
            );
        }
    }
    for r in 0..2 {
        let at = [X, Y - 1200.0 * f64::from(r)];
        write(
            &dir.join(format!("coarse_{r}.tif")),
            at,
            4.0,
            300,
            2056,
            plain,
        );
    }
}

/// Along the north edge of the pictures, 100 m inside.
fn line() -> Vec<Vec<[f64; 2]>> {
    vec![vec![[X, Y - 100.0], [X + 1200.0, Y - 100.0]]]
}

fn wanted(reach: f64) -> Wanted {
    Wanted {
        lines: line(),
        reach,
        far_px: 4.0,
        quality: 90,
    }
}

fn run(store: &mut PhotoStore, dir: &Path, want: &Wanted, stop_after: u64) -> Imported {
    let set =
        PhotoFiles::scan(&photo_files(&[dir.to_path_buf()]), "EPSG:2056", &UNWATCHED).unwrap();
    let plan = set
        .plan(Some(store), "EPSG:2056", want, &UNWATCHED)
        .unwrap();
    let n = AtomicU64::new(0);
    let watch = Watch {
        stage: &|_, _, _| {},
        done: &|_| {
            n.fetch_add(1, Ordering::Relaxed);
        },
        stopped: &|| n.load(Ordering::Relaxed) >= stop_after,
        keeping: &|| true,
        threads: 0,
    };
    store.import(&plan, &watch).unwrap()
}

/// Every tile kept.
fn tiles(store: &PhotoStore) -> BTreeMap<Key, Vec<u8>> {
    let mut st = store
        .conn
        .prepare("SELECT level, tx, ty, data FROM photo_tile")
        .unwrap();
    st.query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Every pixel that shows a picture is its place's colour, and there is one
/// wherever `shown` says; returns the pixels looked at.
fn check(store: &PhotoStore, off: i32, shown: impl Fn(f64, f64) -> bool) -> usize {
    let m = store.model().unwrap().unwrap();
    let mut n = 0;
    for (k, data) in tiles(store) {
        let t = decode(&data).unwrap();
        let ((x0, _), (_, y1)) = {
            let (lo, hi) = m.tile_bounds(k);
            ((lo[0], lo[1]), (hi[0], hi[1]))
        };
        let step = m.px_of(k.0);
        for r in (3..256).step_by(17) {
            for c in (3..256).step_by(17) {
                let x = x0 + (c as f64 + 0.5) * step;
                let y = y1 - (r as f64 + 0.5) * step;
                let at = r * 256 + c;
                if t.gap(at) {
                    assert!(!shown(x, y), "nothing at {x}, {y} in {k:?}");
                    continue;
                }
                n += 1;
                for (a, b) in t.rgb[3 * at..3 * at + 3].iter().zip(colour(x, y)) {
                    let d = (i32::from(*a) - i32::from(b)).abs();
                    assert!(d <= off, "{k:?} at {x}, {y}: {a} for {b}");
                }
            }
        }
    }
    n
}

#[test]
fn a_tile_keeps_its_picture_and_where_there_is_none() {
    let mut p = Picture::empty(256, 256);
    assert_eq!(encode(&p, 85).unwrap(), None, "no picture: not kept");
    for r in 0..256 {
        for c in 0..256 {
            if c > r {
                let k = r * 256 + c;
                p.rgb[3 * k..3 * k + 3].copy_from_slice(&[200, 90, 40]);
                p.gaps.as_mut().unwrap()[k] = 0;
            }
        }
    }
    let data = encode(&p, 85).unwrap().unwrap();
    let back = decode(&data).unwrap();
    assert_eq!(back.gaps, p.gaps, "to the pixel");
    for k in (0..256 * 256).filter(|k| !p.gap(*k)) {
        for (a, b) in back.rgb[3 * k..3 * k + 3].iter().zip([200, 90, 40]) {
            assert!((i32::from(*a) - b).abs() < 6);
        }
    }
    // Black or white all over is how producers fill what they have no
    // picture of.
    for v in [0u8, 255] {
        let fill = Picture {
            w: 256,
            h: 256,
            rgb: vec![v; 3 * 256 * 256],
            gaps: None,
        };
        assert_eq!(encode(&fill, 85).unwrap(), None);
    }
    for bad in [&data[..1], &data[..5000], &[2, 0, 1][..], &[]] {
        assert!(decode(bad).is_err());
    }
    // Half: the mean of what shows a picture.
    let half = p.half();
    assert_eq!((half.w, half.h), (128, 128));
    assert_eq!(&half.rgb[3 * 5..3 * 5 + 3], &[200, 90, 40]);
    assert!(half.gap(128 * 100 + 3) && !half.gap(128 * 100 + 100));
}

#[test]
fn full_detail_near_the_line_and_coarse_everywhere() {
    let dir = scratch("corridor");
    country(&dir);
    let mut store = PhotoStore::open(&dir.join("server.ohlbg")).unwrap();
    let done = run(&mut store, &dir, &wanted(60.0), u64::MAX);
    assert_eq!((done.stopped, done.failed), (None, Vec::new()));
    // The line lies in the north row of squares of 512 m (the last level
    // before the far one): in full detail whole, on two rows of pictures.
    assert_eq!(done.files, 8 + 2);
    let m = store.model().unwrap().unwrap();
    assert_eq!((m.px, m.finest, m.far_level), (0.5, 0, 3));
    let kept = tiles(&store);
    let fine: Vec<&Key> = kept.keys().filter(|k| k.0 == 0).collect();
    assert_eq!(fine.len(), 10 * 4);
    assert!(fine.iter().all(|k| k.2 < 4));
    // No tile on the pictures has an empty part: the corridor's edge is
    // never inside one.
    for (k, data) in kept.iter().filter(|(k, _)| k.0 < 3) {
        let (lo, hi) = m.tile_bounds(*k);
        if lo[0] >= X && hi[0] <= X + 1200.0 && hi[1] <= Y && lo[1] >= Y - 900.0 {
            assert!(decode(data).unwrap().gaps.is_none(), "{k:?}");
        }
    }
    // Everywhere the pictures reach, at the far level.
    let far = kept.keys().filter(|k| k.0 == 3).count();
    assert_eq!(far, 2 * 3, "1 200 × 2 400 m in tiles of 1 024 m");
    assert!(kept.keys().filter(|k| k.0 == m.coarsest).count() <= 4);
    assert!(kept.keys().all(|k| k.0 >= m.finest && k.0 <= m.coarsest));
    assert_eq!(store.todo().unwrap(), 0);
    let whole = |x: f64, y: f64| x > X && x < X + 1200.0 && y < Y && y > Y - 2400.0;
    let looked = check(&store, 8, |x, y| {
        // The finer levels show the corridor only.
        whole(x, y) && (y > Y - 160.0)
    });
    assert!(looked > 3000, "{looked}");
    // The same again: nothing to do.
    let set = PhotoFiles::scan(
        &photo_files(std::slice::from_ref(&dir)),
        "EPSG:2056",
        &UNWATCHED,
    )
    .unwrap();
    let again = set
        .plan(Some(&store), "EPSG:2056", &wanted(60.0), &UNWATCHED)
        .unwrap();
    assert!(again.nothing_to_do(), "{again:?}");
    // Its level by the screen's pixel.
    assert_eq!(
        (m.level_for(0.1), m.level_for(1.0), m.level_for(1e6)),
        (0, 1, m.coarsest)
    );
}

#[test]
fn the_coarse_tiles_do_not_tell_where_the_lines_run() {
    let dir = scratch("tell");
    country(&dir);
    // A coarse set of another year: its colour is not the fine one's.
    let grey = |_, _, _| [120, 120, 120];
    for r in 0..2 {
        let at = [X, Y - 1200.0 * f64::from(r)];
        let name = format!("coarse_{r}.tif");
        write(&dir.join(name), at, 4.0, 300, 2056, grey);
    }
    let coarse = |name: &str, y: f64| {
        let mut store = PhotoStore::open(&dir.join(name)).unwrap();
        let want = Wanted {
            lines: vec![vec![[X, Y - y], [X + 1200.0, Y - y]]],
            ..wanted(60.0)
        };
        run(&mut store, &dir, &want, u64::MAX);
        let far = store.model().unwrap().unwrap().far_level;
        let mut all = tiles(&store);
        let fine = all.len();
        all.retain(|k, _| k.0 >= far);
        assert!(all.len() < fine && !all.is_empty());
        all
    };
    let north = coarse("north.ohlbg", 100.0);
    assert!(north == coarse("south.ohlbg", 700.0));
    for data in north.values() {
        let t = decode(data).unwrap();
        let shown = (0..256 * 256).filter(|k| !t.gap(*k));
        assert!(
            shown
                .flat_map(|k| &t.rgb[3 * k..3 * k + 3])
                .all(|v| v.abs_diff(120) < 4)
        );
    }
}

#[test]
fn a_stopped_import_goes_on_where_it_was() {
    let dir = scratch("stop");
    country(&dir);
    let mut whole = PhotoStore::open(&dir.join("whole.ohlbg")).unwrap();
    let all = run(&mut whole, &dir, &wanted(f64::INFINITY), u64::MAX);
    assert_eq!(all.files, 14);
    let mut broken = PhotoStore::open(&dir.join("broken.ohlbg")).unwrap();
    let first = run(&mut broken, &dir, &wanted(f64::INFINITY), 3);
    assert_eq!(first.stopped.as_deref(), Some(STOPPED));
    assert!(first.files >= 3 && !tiles(&broken).is_empty());
    let recorded = broken.files().unwrap();
    let set = PhotoFiles::scan(
        &photo_files(std::slice::from_ref(&dir)),
        "EPSG:2056",
        &UNWATCHED,
    )
    .unwrap();
    let plan = set
        .plan(
            Some(&broken),
            "EPSG:2056",
            &wanted(f64::INFINITY),
            &UNWATCHED,
        )
        .unwrap();
    assert!(!plan.nothing_to_do());
    assert_eq!(plan.kept as u64, recorded);
    drop(plan);
    // Stopped among the coarser levels too, then left alone.
    run(&mut broken, &dir, &wanted(f64::INFINITY), 12);
    let last = run(&mut broken, &dir, &wanted(f64::INFINITY), u64::MAX);
    assert_eq!(last.stopped, None);
    assert_eq!(broken.model().unwrap(), whole.model().unwrap());
    let (a, b) = (tiles(&whole), tiles(&broken));
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    assert!(a.iter().filter(|(k, _)| k.0 < 3).all(|(k, d)| b[k] == *d));
    check(&broken, 8, |_, _| false);
}

#[test]
fn a_further_line_reads_only_what_it_needs() {
    let dir = scratch("further");
    country(&dir);
    let mut store = PhotoStore::open(&dir.join("s.ohlbg")).unwrap();
    run(&mut store, &dir, &wanted(60.0), u64::MAX);
    let before = tiles(&store);
    let mut want = wanted(60.0);
    // Along the south row of the fine pictures.
    want.lines
        .push(vec![[X, Y - 800.0], [X + 1200.0, Y - 800.0]]);
    let more = run(&mut store, &dir, &want, u64::MAX);
    // The south row, and the row between, on which the squares lie too.
    assert!(more.files < 14 && more.files >= 4, "{}", more.files);
    let after = tiles(&store);
    assert!(before.keys().all(|k| after.contains_key(k)));
    assert!(after.contains_key(&(0, 3, 6)) && !before.contains_key(&(0, 3, 6)));
    check(&store, 9, |_, _| false);
}

#[test]
fn a_newer_picture_takes_the_place_of_the_older() {
    let dir = scratch("newer");
    write(&dir.join("photo_2020.tif"), [X, Y], 0.5, 600, 2056, plain);
    let red = |_, _, _| [250, 10, 10];
    write(&dir.join("photo_2023.tif"), [X, Y], 0.5, 600, 2056, red);
    let set = PhotoFiles::scan(&photo_files(std::slice::from_ref(&dir)), "", &UNWATCHED).unwrap();
    assert_eq!((set.files.len(), set.older), (1, 1));
    let mut store = PhotoStore::open(&dir.join("s.ohlbg")).unwrap();
    let all = wanted(f64::INFINITY);
    run(&mut store, &dir, &all, u64::MAX);
    let is = |store: &PhotoStore, rgb: [i32; 3]| {
        let t = store.tile((0, 1, 1)).unwrap().unwrap();
        let k = 3 * (40 * 256 + 40);
        (0..3).all(|c| (i32::from(t.rgb[k + c]) - rgb[c]).abs() < 8)
    };
    assert!(is(&store, [250, 10, 10]));
    // One of the next year.
    let blue = |_, _, _| [10, 10, 250];
    write(&dir.join("photo_2026.tif"), [X, Y], 0.5, 600, 2056, blue);
    let done = run(&mut store, &dir, &all, u64::MAX);
    assert_eq!(done.files, 1);
    assert!(is(&store, [10, 10, 250]));
}

#[test]
fn pictures_off_the_grid_and_with_holes() {
    let dir = scratch("holes");
    write(&dir.join("a.tif"), [X, Y], 0.5, 600, 2056, plain);
    // Shifted by a third of a pixel, pixels of 0.6 m, a hole of the value
    // the file names.
    let hole = |c: u32, r: u32, v: [u8; 3]| {
        if (100..200).contains(&c) && (100..200).contains(&r) {
            [7, 7, 7]
        } else {
            v
        }
    };
    let at = [X + 300.0 + 0.17, Y];
    write(&dir.join("b.tif"), at, 0.6, 500, 2056, hole);
    let mut store = PhotoStore::open(&dir.join("s.ohlbg")).unwrap();
    run(&mut store, &dir, &wanted(f64::INFINITY), u64::MAX);
    let in_hole = |x: f64, y: f64| {
        let (c, r) = ((x - at[0]) / 0.6, (at[1] - y) / 0.6);
        (95.0..205.0).contains(&c) && (95.0..205.0).contains(&r)
    };
    let looked = check(&store, 9, |x, y| {
        x > X && x < X + 599.0 && y < Y - 1.0 && y > Y - 299.0 && !in_hole(x, y)
    });
    assert!(looked > 1000);
    let m = store.model().unwrap().unwrap();
    // The middle of the hole.
    let (x, y) = (at[0] + 150.0 * 0.6, at[1] - 150.0 * 0.6);
    let (from, _) = m.tiles_on(0, ([x, y], [x, y]));
    let key = (0, from[0] as i32, from[1] as i32);
    let (lo, hi) = m.tile_bounds(key);
    let k = ((hi[1] - y) / 0.5) as usize * 256 + ((x - lo[0]) / 0.5) as usize;
    assert!(store.tile(key).unwrap().unwrap().gap(k));
}

#[test]
fn what_cannot_be_read_is_said_and_tried_again() {
    let dir = scratch("failed");
    country(&dir);
    let bad = dir.join("fine_01.tif");
    let good = std::fs::read(&bad).unwrap();
    // Its data overwritten, its place still read.
    let mut torn = good.clone();
    let n = torn.len();
    torn[200..n / 2].fill(0xAB);
    std::fs::write(&bad, &torn).unwrap();
    let mut store = PhotoStore::open(&dir.join("s.ohlbg")).unwrap();
    let paths = photo_files(std::slice::from_ref(&dir));
    if PhotoFiles::scan(&paths, "EPSG:2056", &UNWATCHED).is_err() {
        // (The encoder put its tags first: then the header is what tears.)
        torn = good.clone();
        torn[8..n / 3].fill(0xAB);
        std::fs::write(&bad, &torn).unwrap();
    }
    let done = run(&mut store, &dir, &wanted(60.0), u64::MAX);
    assert_eq!(done.failed.len(), 1, "{:?}", done.failed);
    assert_eq!(done.failed[0].0, "fine_01.tif");
    assert!(done.stopped.is_none());
    std::fs::write(&bad, &good).unwrap();
    let done = run(&mut store, &dir, &wanted(60.0), u64::MAX);
    assert!(done.failed.is_empty());
    assert!((1..=6).contains(&done.files), "{}", done.files);
    check(&store, 9, |x, y| {
        x > X && x < X + 1200.0 && y < Y && y > Y - 160.0
    });
}

#[test]
fn what_does_not_agree_is_refused() {
    let dir = scratch("refused");
    write(&dir.join("a.tif"), [X, Y], 0.5, 64, 32632, plain);
    let paths = photo_files(std::slice::from_ref(&dir));
    let e = PhotoFiles::scan(&paths, "EPSG:2056", &UNWATCHED).unwrap_err();
    assert!(e.contains("EPSG:32632"), "{e}");
    assert!(PhotoFiles::scan(&[], "", &UNWATCHED).is_err());
    let set = PhotoFiles::scan(&paths, "EPSG:32632", &UNWATCHED).unwrap();
    for bad in [
        Wanted {
            reach: -1.0,
            ..wanted(1.0)
        },
        Wanted {
            far_px: 0.0,
            ..wanted(1.0)
        },
        Wanted {
            quality: 0,
            ..wanted(1.0)
        },
    ] {
        assert!(set.plan(None, "EPSG:32632", &bad, &UNWATCHED).is_err());
    }
    let mut store = PhotoStore::open(&dir.join("s.ohlbg")).unwrap();
    let plan = set
        .plan(
            Some(&store),
            "EPSG:32632",
            &wanted(f64::INFINITY),
            &UNWATCHED,
        )
        .unwrap();
    let watch = Watch {
        stage: &|_, _, _| {},
        done: &|_| {},
        stopped: &|| false,
        keeping: &|| true,
        threads: 0,
    };
    store.import(&plan, &watch).unwrap();
    let e = set
        .plan(Some(&store), "EPSG:2056", &wanted(1.0), &UNWATCHED)
        .unwrap_err();
    assert!(e.contains("make a new background file"), "{e}");
    store
        .set_credit(Credit::Photo, " An invented office ")
        .unwrap();
    assert_eq!(store.credit(Credit::Photo).unwrap(), "An invented office");
    assert!(store.delete().unwrap());
    assert!(
        PhotoStore::read_only(&dir.join("s.ohlbg"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn the_estimate_is_near_what_is_made() {
    let dir = scratch("estimate");
    country(&dir);
    let set = PhotoFiles::scan(
        &photo_files(std::slice::from_ref(&dir)),
        "EPSG:2056",
        &UNWATCHED,
    )
    .unwrap();
    let mut store = PhotoStore::open(&dir.join("s.ohlbg")).unwrap();
    let want = wanted(f64::INFINITY);
    let (said, tiles) = {
        let plan = set
            .plan(Some(&store), "EPSG:2056", &want, &UNWATCHED)
            .unwrap();
        let (near, far) = plan.tiles();
        (
            plan.estimate(&UNWATCHED).unwrap(),
            near + far + plan.coarser(),
        )
    };
    let done = run(&mut store, &dir, &want, u64::MAX);
    let made: u64 = done.tiles.values().sum();
    assert!(made <= tiles + 6 && made + 6 >= tiles, "{made} for {tiles}");
    let grown = std::fs::metadata(dir.join("s.ohlbg")).unwrap().len();
    let ratio = said.bytes as f64 / grown as f64;
    assert!((0.6..1.7).contains(&ratio), "{said:?} for {grown}");
    assert!(said.sampled > 0 && !said.time.is_zero());
}

/// Invented ground with detail at every size, from fields to single
/// pixels, so that a tile costs about what an aerial photo's does.
fn texture(x: f64, y: f64) -> [u8; 3] {
    let at = |i: i64, j: i64, o: u64| {
        let mut z = (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ (j as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
            ^ o.wrapping_mul(0x1656_67b1_9e37_79f9);
        z = (z ^ (z >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        ((z ^ (z >> 32)) & 0xffff) as f64 / 65_535.0 - 0.5
    };
    let noise = |size: f64, o: u64| {
        let (u, v) = (x / size, y / size);
        let (i, j) = (u.floor(), v.floor());
        let (s, t) = (u - i, v - j);
        let (i, j) = (i as i64, j as i64);
        (at(i, j, o) * (1.0 - s) + at(i + 1, j, o) * s) * (1.0 - t)
            + (at(i, j + 1, o) * (1.0 - s) + at(i + 1, j + 1, o) * s) * t
    };
    let light: f64 = [
        (90.0, 70.0),
        (23.0, 50.0),
        (6.1, 40.0),
        (1.7, 32.0),
        (0.45, 26.0),
    ]
    .iter()
    .enumerate()
    .map(|(o, (size, high))| high * noise(*size, o as u64))
    .sum::<f64>()
        + 14.0 * at((x * 10.0) as i64, (y * 10.0) as i64, 9);
    let hue = 40.0 * noise(37.0, 7);
    let c = |v: f64| v.clamp(1.0, 254.0) as u8;
    [
        c(112.0 + light + hue),
        c(122.0 + light),
        c(96.0 + light - hue),
    ]
}

/// The rates of an import of pictures of the size producers deliver
/// (10 000 × 10 000 pixels of 0.1 m), the estimate beside what was made:
/// `cargo test --release -p ohl-background -- --ignored --nocapture
/// photo_rates`. Two gigabytes of pictures are made first.
#[test]
#[ignore = "a measurement: some minutes, 4 GB of disk"]
fn photo_rates() {
    let dir = scratch("rates");
    std::thread::scope(|s| {
        for c in 0..4 {
            for r in 0..2 {
                let dir = &dir;
                s.spawn(move || {
                    let at = [X + 1000.0 * f64::from(c), Y - 1000.0 * f64::from(r)];
                    let paint = |i: u32, j: u32, _| {
                        texture(
                            1000.0 * f64::from(c) + f64::from(i) * 0.1,
                            1000.0 * f64::from(r) + f64::from(j) * 0.1,
                        )
                    };
                    let name = format!("p{c}{r}.tif");
                    write(&dir.join(name), at, 0.1, 10_000, 2056, paint);
                });
            }
        }
    });
    let set = PhotoFiles::scan(
        &photo_files(std::slice::from_ref(&dir)),
        "EPSG:2056",
        &UNWATCHED,
    )
    .unwrap();
    let on_disk: u64 = set.files.iter().map(|f| f.bytes).sum();
    let mid = vec![vec![[X, Y - 1000.0], [X + 4000.0, Y - 1000.0]]];
    for (name, reach) in [("corridor of 1 km", 500.0), ("everywhere", f64::INFINITY)] {
        let want = Wanted {
            lines: mid.clone(),
            reach,
            far_px: 2.0,
            quality: crate::QUALITY,
        };
        let path = dir.join(format!("{reach}.ohlbg"));
        let mut store = PhotoStore::open(&path).unwrap();
        let plan = set
            .plan(Some(&store), "EPSG:2056", &want, &UNWATCHED)
            .unwrap();
        let started = std::time::Instant::now();
        let e = plan.estimate(&UNWATCHED).unwrap();
        let asked = started.elapsed();
        let watch = Watch {
            stage: &|s, _, _| println!("  {s} at {:?}", started.elapsed()),
            done: &|_| {},
            stopped: &|| false,
            keeping: &|| true,
            threads: 0,
        };
        let done = store.import(&plan, &watch).unwrap();
        println!(
            "{name}: 8 pictures, {} on the disk; said {} in {:?} (asked for {asked:?}); made {} \
             in {:?}; {:?}; {} waited; file {}",
            crate::room::size(on_disk),
            crate::room::size(e.bytes),
            e.time,
            crate::room::size(done.bytes),
            done.took,
            store.sizes().unwrap(),
            done.waited,
            crate::room::size(std::fs::metadata(&path).unwrap().len()),
        );
    }
}

/// A background file made whole: said before anything is written, nothing
/// written without a yes or after an early Stop, stopped in the pictures and
/// gone on with.
#[test]
fn a_background_file_is_made_only_after_a_yes_and_goes_on_after_a_stop() {
    let dir = scratch("make");
    std::fs::create_dir_all(dir.join("photos")).unwrap();
    country(&dir.join("photos"));
    let wish = Wish {
        file: dir.join("country.ohlbg"),
        photos: vec![dir.join("photos")],
        corridor: Some(0.4),
        beyond: 4.0,
        photo_credit: Some("Invented Survey".into()),
        ..Wish::default()
    };
    let lines = || Corridor {
        lines: line(),
        beside: 0,
    };
    let make = |watch: &Watch<'_>, yes: bool| {
        let mut said = None;
        let made = make::make(&wish, "EPSG:2056", lines(), watch, &mut |f| {
            said = Some(f.clone());
            yes
        });
        (made, said)
    };
    let (made, said) = make(&UNWATCHED, false);
    let said = said.unwrap();
    assert!(made.unwrap().is_none() && !wish.file.exists());
    assert!(said.bytes() > 0 && said.time() > std::time::Duration::ZERO && !said.nothing_to_do());
    assert!(said.room.is_ok(), "{:?}", said.room);
    // Stopped while the pictures are looked at: no question, no file.
    let n = AtomicU64::new(0);
    let early = Watch {
        stopped: &|| n.fetch_add(1, Ordering::SeqCst) >= 3,
        ..UNWATCHED
    };
    let (made, said) = make(&early, true);
    assert_eq!(made.unwrap_err(), crate::photo::import::NOTHING_YET);
    assert!(said.is_none() && !wish.file.exists());
    // Stopped after the third picture read: what is made is kept.
    let (reading, read) = (AtomicU64::new(0), AtomicU64::new(0));
    let late = Watch {
        stage: &|name, _, _| {
            reading.store(u64::from(name.starts_with("reading")), Ordering::SeqCst)
        },
        done: &|_| {
            read.fetch_add(reading.load(Ordering::SeqCst), Ordering::SeqCst);
        },
        stopped: &|| read.load(Ordering::SeqCst) >= 3,
        keeping: &|| true,
        threads: 0,
    };
    let made = make(&late, true).0.unwrap().unwrap();
    assert_eq!(made.wrong().as_deref(), Some(STOPPED));
    let half = PhotoStore::read_only(&wish.file).unwrap().unwrap();
    assert!(half.files().unwrap() < 14 && half.model().unwrap().is_some());
    drop(half);
    let made = make(&UNWATCHED, true).0.unwrap().unwrap();
    assert_eq!(made.wrong(), None);
    let store = PhotoStore::read_only(&wish.file).unwrap().unwrap();
    assert_eq!(store.credit(Credit::Photo).unwrap(), "Invented Survey");
    assert_eq!(store.todo().unwrap(), 0);
    let (_, said) = make(&UNWATCHED, false);
    assert!(said.unwrap().nothing_to_do());
    // Without a line: no corridor, but everywhere is everywhere.
    let near = |corridor: Option<f64>| {
        let wish = Wish {
            file: dir.join("other.ohlbg"),
            corridor,
            ..wish.clone()
        };
        let mut near = 0;
        let none = Corridor::default();
        let made = make::make(&wish, "EPSG:2056", none, &UNWATCHED, &mut |f| {
            near = f.photos.as_ref().unwrap().near.0;
            false
        });
        assert!(made.unwrap().is_none());
        near
    };
    assert_eq!(near(Some(1.0)), 0);
    assert!(near(None) > 0);
}

#[test]
fn how_far_a_stage_is_in_words() {
    let mut p = Progress::new("reading the pictures", "bytes", 4_000_000);
    assert_eq!(p.words().unwrap(), "0.0 % (0 kB of 4.0 MB)");
    p.done = 4_000_000;
    let w = p.words().unwrap();
    assert!(w.starts_with("100.0 % (4.0 MB of 4.0 MB), about"), "{w}");
    assert_eq!(Progress::new("laying out the tiles", "", 0).words(), None);
}
