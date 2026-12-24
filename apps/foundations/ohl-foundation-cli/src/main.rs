// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-foundation` — the foundations of a structure from the command
//! line. In active development: a calculator, no verdict and no value of a
//! standard in it.
//!
//! ```bash
//! ohl-foundation loads examples/tutorial-structures/tutorial-pole.ohls -o pole-loads.json
//! ohl-foundation check site.ohlgr block.ohlfo pole-loads.json
//! ohl-foundation calculate --foundation block.ohlfo --ground site.ohlgr --loads pole-loads.json -r report.html
//! ```
//!
//! - `loads`: what a structure puts on its foundations, per load case and
//!   foot (`ohl-support-loads`, JSON).
//! - `calculate`: resistances and rotations by published methods.
//! - `check`: whether files of ground (`.ohlgr`), of foundations
//!   (`.ohlfo`), of parts (`.ohlfparts`) and of loads (`.json`) read, and
//!   what has still to be confirmed at the site.
//! - `parts`: the entries of libraries of foundation parts.

mod calculate;
mod files;
mod loads;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// The foundations of a structure: a calculator, no verdict.
#[derive(Parser)]
#[command(name = "ohl-foundation", version)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// What a structure (.ohls) puts on its foundations, per load case.
    Loads(loads::LoadsArgs),
    /// Resistances and rotations of a foundation by published methods; no
    /// verdict.
    Calculate(calculate::CalculateArgs),
    /// Reads files of ground (.ohlgr), foundations (.ohlfo), parts
    /// (.ohlfparts) and loads (.json) and says what is wrong or to be
    /// confirmed.
    Check(files::CheckArgs),
    /// The entries of libraries of foundation parts (.ohlfparts), and what
    /// is wrong with them.
    Parts(files::ListArgs),
}

/// The tool and its version, as its files name it.
fn software() -> String {
    format!("ohl-foundation {}", env!("CARGO_PKG_VERSION"))
}

fn main() -> ExitCode {
    let done = match Args::parse().command {
        Command::Loads(a) => loads::run(&a),
        Command::Calculate(a) => calculate::run(&a),
        Command::Check(a) => files::run(&a),
        Command::Parts(a) => files::list(&a),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
