// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Somebody else's edit of LiDAR points arrives over the server while the
//! ground is being made of them (2026-12-28): nobody at this screen did
//! anything, and nothing is computed with the ground of before.

use std::time::{Duration, Instant};

use super::joined_writes::{joined, serve};
use super::plugins_hosting::run_until;
use crate::lidar_tests::project_with_cloud;
use crate::revision::Uses;
use ohl_session::points::{CloudPoint, PointChange};

#[test]
fn ground_points_edited_by_somebody_else_while_the_ground_is_made() {
    let (file, _) = project_with_cloud("joined-points", 30);
    let server = serve(&file);
    let mut a = joined(&server, "joined-points", "tester");
    let mut b = joined(&server, "joined-points", "ben");
    for h in [&mut a, &mut b] {
        run_until(h, |x| {
            x.ready().is_some_and(|r| {
                r.model.checks_wait().is_none()
                    && r.model.ground.is_some()
                    && !r.lidar_ground.running()
            })
        });
    }
    // At b a ground is being made (of other routes, say), held back.
    let ctx = b.ctx.clone();
    let (go, held) = std::sync::mpsc::channel::<()>();
    let (old, was) = {
        let r = b.state_mut().ready().unwrap();
        let old = r.model.ground.clone().unwrap();
        let of = old.clone();
        r.lidar_ground.start(&ctx, move || {
            let _ = held.recv();
            Ok(crate::lidar_edit::GroundMade::of(of))
        });
        r.model.ground_wait = Some(crate::model::GroundWait::Making);
        r.clearances.rules = Some(Ok(ohl_clearance::RuleSet::ground(100.0).rules));
        (old, r.model.revision())
    };
    // a puts a ground point 1.5 m lower (the ground takes the lowest of a
    // cell).
    let r = a.state_mut().ready().unwrap();
    let copy = r.model.sources.file.clone();
    let o = r.model.origin;
    // (One the ground is made of: it ends beside the span.)
    let used = old.points()[old.points().len() / 2];
    let is_it =
        |q: &[i32; 3]| (0..3).all(|k| (o[k] + f64::from(q[k]) / 1000.0 - used[k]).abs() < 0.002);
    let p = *(r.model.points.iter())
        .find(|p| p.1 == 2 && is_it(&p.0))
        .unwrap();
    let at = [0, 1, 2].map(|k| o[k] + f64::from(p.0[k]) / 1000.0);
    let store = ohl_pointcloud::Store::open(&copy).unwrap();
    let (found, index) = store.find_point("c", at, Some(2), 0.01).unwrap().unwrap();
    drop(store);
    let from = CloudPoint::of(&found, Some(index));
    let to = CloudPoint {
        xyz: [from.xyz[0], from.xyz[1], from.xyz[2] - 1500],
        index: None,
        ..from
    };
    let command = ohl_session::Command::ChangePoints {
        cloud: "c".into(),
        points: vec![PointChange { from, to }],
    };
    r.model.apply("a ground point lowered", command).unwrap();
    let lowered = |r: &crate::app::Ready| {
        let z = p.0[2] - 1500;
        r.model.points.contains(&([p.0[0], p.0[1], z], 2))
    };
    run_until(&mut b, |x| x.ready().is_some_and(|r| lowered(r)));
    let r = b.state_mut().ready().unwrap();
    let changed = was.changed(&r.model.revision(), Uses::LINE_GROUND);
    assert_eq!(changed.as_deref(), Some("the ground"));
    // The ground begun before arrives: no frame where anything may compute
    // with it, until that of the points now is there.
    go.send(()).unwrap();
    let t = Instant::now();
    loop {
        b.step();
        let r = b.state_mut().ready().unwrap();
        let of_before = std::sync::Arc::ptr_eq(r.model.ground.as_ref().unwrap(), &old);
        if !of_before && r.model.checks_wait().is_none() {
            break;
        }
        let why = r.model.checks_wait();
        assert!(why.is_some(), "a check may run on the ground of before");
        assert!(r.model.ground_waits().is_some());
        crate::app::start_clearance_check(&ctx, r);
        assert!(!r.clearances.running());
        assert!(t.elapsed() < Duration::from_secs(120), "{why:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
    let r = b.state_mut().ready().unwrap();
    let own = r.model.ground.clone().unwrap();
    // Its ground has the point where it was put, that of before does not.
    let has = |g: &ohl_terrain::Terrain| {
        let to = [at[0], at[1], at[2] - 1.5];
        let near = |p: &[f64; 3]| (0..3).all(|k| (p[k] - to[k]).abs() < 0.002);
        g.points().iter().any(near)
    };
    assert!(has(&own));
    assert!(!has(&old));
    // (At a, whose own edit it is, the same.)
    run_until(&mut a, |x| {
        x.ready().is_some_and(|r| {
            r.model.checks_wait().is_none() && !r.lidar_ground.running() && !r.lidar_ground_again
        })
    });
    let at_a = a.state_mut().ready().unwrap();
    assert_eq!(own.points(), at_a.model.ground.as_ref().unwrap().points());
    drop((a, b));
    server.stop();
}
