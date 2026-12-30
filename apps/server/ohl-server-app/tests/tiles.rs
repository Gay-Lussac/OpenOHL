// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Terrain background window in host mode, on invented pictures around
//! an invented country's first structure: looked at, stopped, run beside
//! the hosted server, and the server handing the file out.
//!
//! With `OHL_RENDER_PNG` set, the user guide's pictures are made.

mod common;

use std::path::Path;

use common::{TestNet, click, harness, network, shot, shown, shown_part, until, until_shown};
use egui_kittest::Harness;
use ohl_background::photo::{Credit, PhotoStore};
use ohl_server_app::App;

/// `across` × `across` pictures of `side` pixels of 1 m around `at`.
fn pictures(dir: &Path, at: [f64; 2], across: u32, side: u32) {
    std::fs::create_dir_all(dir).unwrap();
    let wide = f64::from(side);
    let half = f64::from(across) * wide / 2.0;
    let (west, north) = ((at[0] - half).floor(), (at[1] + half).floor());
    for c in 0..across {
        for r in 0..across {
            let img = image::RgbImage::from_fn(side, side, |x, y| {
                let grain = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) >> 27;
                let field = 40 + 50 * ((x / 90 + y / 70) % 3) + grain;
                image::Rgb([field as u8, (field + 30) as u8, (field / 2) as u8])
            });
            let name = dir.join(format!("photo_{c}_{r}.png"));
            img.save(&name).unwrap();
            let x = west + wide * f64::from(c) + 0.5;
            let y = north - wide * f64::from(r) - 0.5;
            std::fs::write(
                name.with_extension("pgw"),
                format!("1\n0\n0\n-1\n{x}\n{y}\n"),
            )
            .unwrap();
        }
    }
}

fn first_structure(t: &TestNet) -> [f64; 2] {
    let net = ohl_store_pg::Network::connect(&t.url).unwrap();
    net.plan_lines().unwrap()[0].structures[0]
}

fn hosting(t: &TestNet) -> Harness<'static, App> {
    let mut app = App::new();
    app.host_form.database = t.url.clone();
    app.host_form.bind = "127.0.0.1:0".into();
    app.host_form.user = "admin".into();
    let mut h = harness(app);
    click(&mut h, "Host");
    until(&mut h, "the hosted server's overview", |a| {
        a.hosted.is_some() && a.conn.as_ref().is_some_and(|c| c.data.overview.is_some())
    });
    h
}

#[test]
fn tiles_are_looked_at_made_and_stopped_beside_the_hosted_server() {
    let Some(t) = network("app-tiles", 60) else {
        return;
    };
    let photos = t.dir.join("photos");
    pictures(&photos, first_structure(&t), 4, 1024);
    let file = t.dir.join("country.ohlbg");
    let mut h = hosting(&t);
    click(&mut h, "Terrain background…");
    assert!(shown(&h, "Make the terrain background"));
    assert!(!h.state().tiles.busy());
    {
        let f = &mut h.state_mut().tiles.form;
        f.file = file.display().to_string();
        f.photos = vec![photos.clone()];
        f.corridor = 0.6;
        f.beyond = 8.0;
        f.photo_credit = "Invented Survey".into();
    }
    h.run_steps(2);
    click(&mut h, "Look at the files");
    until(&mut h, "what was found", |a| a.tiles.found().is_some());
    assert!(shown_part(&h, "more in the file"));
    assert!(!file.exists(), "nothing is written before Run");
    let form = h.state().tiles.form.clone();

    // Another wish: looked at anew.
    h.state_mut().tiles.form.corridor = 0.8;
    h.run_steps(2);
    assert!(h.state().tiles.found().is_none() && shown(&h, "Look at the files"));
    h.state_mut().tiles.form = form;
    click(&mut h, "Look at the files");
    until(&mut h, "what was found", |a| a.tiles.found().is_some());
    click(&mut h, "Run");
    until(&mut h, "the end", |a| a.tiles.ended().is_some());
    let made = h.state().tiles.ended().unwrap().clone().unwrap();
    assert_eq!(made.wrong(), None);
    assert!(made.photos.unwrap().bytes > 0);
    assert!(shown(&h, "Done."));
    assert!(shown_part(&h, "started without this file"));
    let store = PhotoStore::read_only(&file).unwrap().unwrap();
    assert_eq!(store.credit(Credit::Photo).unwrap(), "Invented Survey");
    assert_eq!(h.state().host_form.background, file.display().to_string());

    // Again: nothing left to do, but a word about who made them.
    h.state_mut().tiles.form.photo_credit.clear();
    click(&mut h, "Look at the files");
    until_shown(&mut h, "in the file already");
    click(&mut h, "Cancel");
    assert!(!h.state().tiles.shown && !h.state().tiles.busy());
    h.state_mut().stop_server();
}

/// Stop while the tiles are made: soon, said, and kept as far as it was.
#[test]
fn stop_ends_the_work_soon_and_the_next_run_goes_on() {
    let Some(t) = network("app-tiles-stop", 60) else {
        return;
    };
    let photos = t.dir.join("photos");
    pictures(&photos, first_structure(&t), 6, 1600);
    let mut app = App::new();
    app.host_form.database = t.url.clone();
    let mut h = harness(app);
    click(&mut h, "Make…");
    {
        let f = &mut h.state_mut().tiles.form;
        f.file = t.dir.join("country.ohlbg").display().to_string();
        f.photos = vec![photos.clone()];
        f.everywhere = true;
    }
    h.run_steps(2);
    click(&mut h, "Look at the files");
    until(&mut h, "what was found", |a| a.tiles.found().is_some());
    let first = h.state().tiles.found().unwrap().photos.clone().unwrap();
    click(&mut h, "Run");
    until(&mut h, "some of it", |a| {
        a.tiles
            .short()
            .and_then(|s| s.rsplit(' ').nth(1)?.parse::<u32>().ok())
            .is_some_and(|percent| percent >= 50)
            || a.tiles.ended().is_some()
    });
    assert!(h.state().tiles.ended().is_none(), "still being made");
    h.state_mut().request_close();
    h.run_steps(2);
    assert!(shown(&h, "Stop making the terrain background"));
    h.state_mut().closing = false;
    h.run_steps(2);
    let asked = std::time::Instant::now();
    click(&mut h, "Stop");
    until(&mut h, "the end", |a| a.tiles.ended().is_some());
    let took = asked.elapsed();
    println!("stopped in {took:?}");
    let made = h.state().tiles.ended().unwrap().clone().unwrap();
    assert!(made.wrong().unwrap().starts_with("stopped"), "{made:?}");
    assert!(shown_part(&h, "the next import goes on"));
    click(&mut h, "Look at the files");
    until(&mut h, "what was found", |a| a.tiles.found().is_some());
    let left = h.state().tiles.found().unwrap().photos.clone().unwrap();
    // What was finished is kept. (A finished picture is read once more where a
    // tile lies on it and on an unfinished one, so how many are read depends
    // on which were under way: all 36 on a busy computer, 2026-12-30.)
    assert!(left.kept > 0, "{left:?}");
    assert!(left.near.0 < first.near.0, "{left:?} {first:?}");
    click(&mut h, "Run");
    until(&mut h, "the end", |a| a.tiles.ended().is_some());
    let made = h.state().tiles.ended().unwrap().clone().unwrap();
    assert_eq!(made.wrong(), None);
}

/// The guide's pictures: a wish with example paths, looked at and running.
#[test]
fn the_window_for_the_guide() {
    let Some(t) = network("app-tiles-shots", 60) else {
        return;
    };
    let photos = t.dir.join("photos");
    pictures(&photos, first_structure(&t), 6, 1600);
    let mut app = App::new();
    app.host_form.database = t.url.clone();
    let mut h = harness(app);
    click(&mut h, "Make…");
    // Example paths in the picture. (The other tests here name whole ones.)
    std::env::set_current_dir(&t.dir).unwrap();
    {
        let f = &mut h.state_mut().tiles.form;
        f.file = "country.ohlbg".into();
        f.photos = vec!["photos".into()];
        f.photo_credit = "Invented Survey".into();
    }
    h.run_steps(2);
    click(&mut h, "Look at the files");
    until(&mut h, "what was found", |a| a.tiles.found().is_some());
    // The start page behind it, without the test's own database.
    h.state_mut().host_form.database.clear();
    h.run_steps(2);
    shot(&mut h, "ohl-server-tiles.png");
    click(&mut h, "Run");
    until(&mut h, "some of it", |a| {
        a.tiles
            .short()
            .is_some_and(|s| !s.ends_with(" 0 %") && s.ends_with('%'))
            || a.tiles.ended().is_some()
    });
    shot(&mut h, "ohl-server-tiles-running.png");
    until(&mut h, "the end", |a| a.tiles.ended().is_some());
    shot(&mut h, "ohl-server-tiles-done.png");
}
