// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl pointcloud dedup`: duplicate points of a project's point cloud
//! (O41 phase 3, C1; [`ohl_pointcloud::dedup`]), reported per kind and
//! class with pairs to look at; the exact copies withheld (the first
//! imported kept) unless `--report-only`.

use std::path::Path;

use ohl_pointcloud::dedup::{Kind, NEAR, Report};
use ohl_session::points::{MAX_ACTION, PointChange};

/// The report as printed (also what OHL-Design's window counts).
pub fn report_text(r: &Report, cloud: &ohl_pointcloud::CloudInfo, examples: usize) -> String {
    let scheme = cloud
        .class_scheme
        .as_deref()
        .and_then(|t| ohl_lidar::ClassScheme::parse(t).ok())
        .unwrap_or_else(ohl_lidar::ClassScheme::asprs);
    let class = |c: u8| {
        scheme
            .class(c)
            .map_or_else(|| "(not in the scheme)".to_owned(), |d| d.name.clone())
    };
    let mut out = String::new();
    for kind in [Kind::Exact, Kind::OtherClass, Kind::Near] {
        let n = r.total(kind);
        let head = match kind {
            Kind::Exact => format!(
                "  {}: {n} copies at {} places (the first imported of each kept)",
                kind.name(),
                r.exact_places
            ),
            Kind::OtherClass => format!("  {}: {n} points (reported only)", kind.name()),
            Kind::Near => format!(
                "  {} within {:.0} mm: {n} points (reported only)",
                kind.name(),
                r.tolerance * 1000.0
            ),
        };
        out.push_str(&head);
        out.push('\n');
        for (c, k) in r.of(kind) {
            out.push_str(&format!("  {c:>5} {k:>12}  {}\n", class(*c)));
        }
    }
    if examples > 0 && !r.examples.is_empty() {
        out.push_str("  pairs to look at (x, y, z m; class):\n");
        let mut shown: std::collections::BTreeMap<(Kind, u8), usize> = Default::default();
        for e in &r.examples {
            let n = shown.entry((e.kind, e.a.class)).or_default();
            if *n >= examples {
                continue;
            }
            *n += 1;
            let at = |p: &ohl_pointcloud::edit::StoredPoint| {
                let q = p.position(cloud);
                format!("{:.3}, {:.3}, {:.3} ({})", q[0], q[1], q[2], p.class)
            };
            out.push_str(&format!(
                "    {:<26} {}  –  {}  ({:.1} mm)\n",
                e.kind.name(),
                at(&e.a),
                at(&e.b),
                e.distance(cloud) * 1000.0
            ));
        }
    }
    out
}

/// Runs `ohl pointcloud dedup`.
pub fn run(
    file: &Path,
    name: Option<&str>,
    report_only: bool,
    user: Option<String>,
    examples: usize,
) -> Result<(), String> {
    let started = std::time::Instant::now();
    let store = match report_only {
        true => ohl_pointcloud::Store::open_read_only(file),
        false => ohl_pointcloud::Store::open(file),
    }
    .map_err(|e| e.to_string())?;
    let cloud = store.cloud(name).map_err(|e| e.to_string())?;
    let (report, picked) = store
        .duplicates(&cloud.name, NEAR, !report_only, None)
        .map_err(|e| e.to_string())?;
    if report_only {
        store.unchanged().map_err(|e| e.to_string())?;
    }
    println!(
        "\"{}\": {} points looked at in {} chunks ({} near a chunk's edge compared across it) in {:.1?}",
        cloud.name,
        report.points,
        report.chunks,
        report.border,
        started.elapsed()
    );
    print!("{}", report_text(&report, &cloud, examples));
    let copies = report.total(Kind::Exact) as usize;
    if report_only || copies == 0 {
        println!(
            "  nothing withheld{}",
            if report_only { " (--report-only)" } else { "" }
        );
        return Ok(());
    }
    if copies > MAX_ACTION {
        return Err(format!(
            "{copies} copies: more than {MAX_ACTION} in one action — withhold them in OHL-Design \
             (Edit LiDAR points › Clean: split by area) or report only"
        ));
    }
    let changes: Vec<PointChange> = picked
        .iter()
        .flat_map(|p| {
            p.points
                .iter()
                .rev()
                .map(|(i, sp)| PointChange::withhold(sp, Some(*i)))
        })
        .collect();
    let what = format!(
        "withheld {copies} exact duplicate LiDAR points of {} (the first imported of each place kept)",
        cloud.name
    );
    drop(store);
    // Logged as one undo step when the project has a line (the
    // session's log); else changed in the cloud alone.
    let session = ohl_session::Session::open(file)
        .ok()
        .filter(|s| s.has_line());
    if let Some(mut s) = session {
        let user = user.unwrap_or_else(|| {
            std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .unwrap_or_else(|_| "user".into())
        });
        let command = ohl_session::points::action(&cloud.name, changes)?;
        s.apply(&user, command).map_err(|e| e.to_string())?;
        println!("  {what}: one undo step (Edit › Undo in OHL-Design restores them)");
    } else {
        let stored: Vec<ohl_pointcloud::edit::PointChange> = picked
            .iter()
            .flat_map(|p| {
                p.points
                    .iter()
                    .rev()
                    .map(|(i, sp)| ohl_pointcloud::edit::PointChange {
                        from: *sp,
                        from_index: Some(*i),
                        to: ohl_pointcloud::edit::StoredPoint {
                            withheld: true,
                            ..*sp
                        },
                        to_index: None,
                    })
            })
            .collect();
        let mut store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
        store
            .change_points(&cloud.name, &stored)
            .map_err(|e| e.to_string())?;
        println!(
            "  {what} (the project has no line: not logged; Edit LiDAR points › restore withheld \
             brings them back)"
        );
    }
    Ok(())
}
