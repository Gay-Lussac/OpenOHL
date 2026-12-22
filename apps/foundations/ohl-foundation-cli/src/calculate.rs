// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-foundation calculate`: a foundation in its ground under a
//! structure's loads.

use std::path::{Path, PathBuf};

use clap::Args;
use ohl_foundation_calc::report::{NOT_CHECKED, document, summary};
use ohl_foundation_calc::{Input, RotationLimit, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::SupportLoads;

use crate::files;

#[derive(Args)]
pub struct CalculateArgs {
    /// Foundation (.ohlfo).
    #[arg(short, long)]
    foundation: PathBuf,
    /// Ground (.ohlgr).
    #[arg(short, long)]
    ground: PathBuf,
    /// Loads (.json, as `ohl-foundation loads` writes them).
    #[arg(short, long)]
    loads: PathBuf,
    /// The largest rotation (its tangent) the project or its norm allows:
    /// rotations get a ratio to it. There is no default.
    #[arg(long)]
    rotation_limit: Option<f64>,
    /// Where that value is from, in words, for the report.
    #[arg(long, requires = "rotation_limit", default_value = "given by the user")]
    rotation_limit_source: String,
    /// Write the results (.json).
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Write the report, one printable page (.html).
    #[arg(short, long)]
    report: Option<PathBuf>,
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("→ {}", path.display());
    Ok(())
}

/// Today (UTC), as 2026-12-22.
fn today() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86400);
    let (y, m, d) = ohl_core::time::civil_from_days(i64::try_from(days).unwrap_or(0));
    format!("{y}-{m:02}-{d:02}")
}

pub fn run(args: &CalculateArgs) -> Result<(), String> {
    let foundation = files::read(&args.foundation, FoundationType::parse)?;
    let ground = files::read(&args.ground, GroundProfile::parse)?;
    let loads = files::read(&args.loads, SupportLoads::parse)?;
    let limit = args.rotation_limit.map(|tan| RotationLimit {
        tan,
        source: args.rotation_limit_source.clone(),
    });
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: limit.as_ref(),
        software: &crate::software(),
    };
    let results = calculate(&input)?;
    for line in summary(&results) {
        println!("{line}");
    }
    for line in results.notes.iter().chain(&results.not_calculated) {
        println!("{line}");
    }
    for line in &results.to_confirm {
        println!("to confirm: {line}");
    }
    println!("{NOT_CHECKED}");
    if let Some(p) = &args.output {
        let text = serde_json::to_string_pretty(&results).map_err(|e| e.to_string())?;
        write(p, &(text + "\n"))?;
    }
    if let Some(p) = &args.report {
        write(p, &document(&input, &results, &today()).html())?;
    }
    Ok(())
}
