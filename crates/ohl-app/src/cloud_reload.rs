// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The LiDAR points read again after an import (decided 2026-11-14: the
//! whole project was opened again after every import): the point cloud
//! read on its own thread as the project's opening reads it
//! ([`crate::model::read_cloud`]), then put in the model in one frame —
//! the points, their classes, the class scheme — and the views told as
//! after an edit of points ([`crate::lidar_edit::frame`]: the points drawn
//! again, the profile, the cuts, the clearances out of date, the ground
//! built again from the ground classes where it comes from them). The
//! weather cases solved, the windows, the camera and the selection stay.

use std::collections::BTreeSet;

use eframe::egui;

use crate::app::Ready;
use crate::cloud_counts::CountsWait;
use crate::cloud_watch::PointsWritten;
use crate::model::CloudRead;
use crate::scene::Layer;

/// The point cloud and what was said reading it.
pub type Read = (CloudRead, Vec<String>);

/// Starts reading the project's point cloud again (an import done, or a
/// reading that failed asked for again).
pub fn start(ctx: &egui::Context, r: &mut Ready) {
    // One under way read what was there before this import: its answer is
    // not taken (2026-12-28: this one was not begun, and the points of the
    // second import never came).
    r.cloud_reload.stop();
    let sources = r.model.sources.clone();
    let line = r.model.line.clone();
    let origin = r.model.origin;
    r.status = Some(("reading the imported points…".into(), false));
    r.cloud_reload.start(ctx, move || {
        let mut log = Vec::new();
        // The ground: built again by the LiDAR ground's own run where it
        // comes from the points (lidar_edit::frame), not here.
        let read = crate::model::read_cloud(&sources, &line, origin, false, &mut |m| {
            log::info!("{m}");
            log.push(m);
        })?;
        Ok((read, log))
    });
    r.model.points_written = Some(PointsWritten::Reading);
}

/// Takes the points read, once they are; begins the reading *Read again*
/// asked for.
pub fn frame(ctx: &egui::Context, r: &mut Ready) {
    if let Some(CountsWait::NotRead { again, .. }) = &mut r.model.counts_wait
        && std::mem::take(again)
    {
        start(ctx, r);
        return;
    }
    let running = r.cloud_reload.running();
    r.cloud_reload.poll();
    if !running || r.cloud_reload.running() {
        return;
    }
    r.model.points_written = None;
    let answer = r.cloud_reload.result.take();
    match answer.unwrap_or_else(|| Err("the work stopped".into())) {
        Ok((read, log)) => apply(r, read, log),
        // The points here are of before the import: what was computed from
        // them is out of date, and no check runs on them.
        Err(e) => {
            let m = &mut r.model;
            m.counts_wait = Some(CountsWait::NotRead {
                why: e.clone(),
                again: false,
            });
            m.import_noticed();
            r.status = Some((format!("the LiDAR points were not read: {e}"), true));
        }
    }
}

/// Puts `read` in the model and tells the views.
pub fn apply(r: &mut Ready, read: CloudRead, log: Vec<String>) {
    let m = &mut r.model;
    // Every class there was or is: drawn again.
    // (Any of them where they are not counted yet.)
    let classes: BTreeSet<u8> = if m.counts_wait.is_some() || read.counts_wait.is_some() {
        (0..=u8::MAX).collect()
    } else {
        m.class_counts
            .iter()
            .chain(&read.class_counts)
            .map(|(c, _)| *c)
            .collect()
    };
    let n = read.points.len();
    m.cloud = read.cloud;
    m.points = read.points.into();
    m.class_counts = read.class_counts;
    m.withheld_counts = read.withheld_counts;
    // (A large cloud: counted again from now, [`crate::cloud_counts`].)
    m.counts_wait = read.counts_wait;
    m.cloud_points = read.cloud_points;
    m.scheme = read.scheme;
    m.scheme_failed = read.scheme_failed;
    m.log.extend(log);
    // The points are others: what was computed from them is out of date
    // (a new revision, never the one before).
    m.points_seen = Some(read.seen);
    m.import_noticed();
    m.points_changed = Some(crate::lidar_edit::PointsChanged {
        classes,
        moved: Vec::new(),
        gone: Vec::new(),
    });
    r.visible.insert(Layer::Points);
    r.status = Some((
        if m.counts_wait.is_some() {
            "the point cloud is read again, by place as it is drawn".to_owned()
        } else {
            format!("{n} points shown of the point cloud, read again")
        },
        false,
    ));
    if m.cloud.is_none() {
        // (The ground made of the points read before is not theirs now.)
        crate::lidar_edit::no_points_any_more(r);
        if let Some(why) = crate::cloud_choice::words(r.model.clouds_unchosen()) {
            r.status = Some((why, true));
        }
    }
}
