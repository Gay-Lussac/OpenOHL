// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-foundations` — OHL-Foundations, the foundation application of
//! OpenOHL: what a structure stands on, in a window of its own. The
//! foundation and the ground are picked, made and edited here, calculated
//! under the structure's own load cases and checked by a design code's
//! plugin. The structure is read, never written.
//!
//! ```bash
//! ohl-foundations examples/synthetic-line/Structures/type-02.ohls
//! ```
//!
//! OHL-Design and OHL-Structure start it on a structure. On a placed
//! structure they hand over that place, whose loads reach the foundation by
//! themselves:
//!
//! ```bash
//! ohl-foundations Structures/type-02.ohls --structure T2 \
//!     --line-values Structures/type-02.T2.line-values.json --sections Sections
//! ```
//!
//! On a whole line OHL-Design hands over the file of all its structures: the
//! window then opens with their table ([`mod@line`]):
//!
//! ```bash
//! ohl-foundations Structures/north.line-structures.jsonl
//! ```
//!
//! The command line `ohl-foundation` calculates the same without a window.

mod app;
mod help;
mod line;
mod opened;
#[cfg(test)]
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
#[cfg(test)]
mod tests;
mod view;

use std::path::PathBuf;

use clap::Parser;
use eframe::egui;

/// The application's name, as the window title shows it, and the name its
/// settings are kept under.
pub const APP_NAME: &str = "OHL-Foundations";

/// Its icon.
const APP_ICON: &[u8] = include_bytes!("../../../../assets/brand/ohl-foundations-icon.svg");

/// The version `--version` prints: the workspace version and the build id
/// (the git commit built from).
pub const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (build ",
    env!("OHL_BUILD_ID"),
    ")"
);

/// OHL-Foundations, the foundation application of OpenOHL: what a structure
/// stands on, calculated under the structure's own load cases and checked.
#[derive(Parser)]
#[command(name = "ohl-foundations", version = VERSION)]
struct Args {
    /// Structure file (.ohls) or the file of a line's structures
    /// (.line-structures.jsonl, written by OHL-Design), read only; none: open
    /// one from the window.
    file: Option<PathBuf>,
    /// Opens the library of foundation parts beside the structures in this
    /// folder.
    #[arg(long, value_name = "DIR", conflicts_with = "file")]
    parts: Option<PathBuf>,
    /// Insulator library folder (the assemblies strings may take);
    /// default: the folder of the file and its Insulators folder.
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// The plan angle that means ahead along the line, degrees (the
    /// compass).
    #[arg(long, default_value_t = 0.0)]
    ahead: f64,
    /// The placed structure whose loads and foundation these are.
    #[arg(long)]
    structure: Option<String>,
    /// The line's values at the placed structure (a line-values file,
    /// JSON, written by OHL-Design); read again when it changes.
    #[arg(long, value_name = "FILE")]
    line_values: Option<PathBuf>,
    /// Section library (a .ohlsec file or a folder of them); default: the
    /// Sections folder beside the file.
    #[arg(long, value_name = "FILE|DIR")]
    sections: Option<PathBuf>,
}

fn main() -> std::process::ExitCode {
    env_logger::Builder::from_env(
        env_logger::Env::default()
            .default_filter_or("info,wgpu=warn,naga=warn,eframe=warn,egui_wgpu=warn"),
    )
    .init();
    let args = Args::parse();
    if args.file.is_none() && (args.structure.is_some() || args.line_values.is_some()) {
        eprintln!("error: --structure and --line-values need the structure file");
        return std::process::ExitCode::from(2);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([1300.0, 900.0])
            .with_icon(ohl_ui::icons::window_icon(APP_ICON)),
        wgpu_options: ohl_ui::graphics::options(),
        ..Default::default()
    };
    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            let mut app = app::FoundationsApp::new(cc.wgpu_render_state.clone(), cc.storage);
            if let Some(file) = args.file {
                app.go_to(opened::Place {
                    file,
                    placed: args.structure,
                    line_values: args.line_values,
                    insulators: args.insulators,
                    sections: args.sections,
                });
                app.ahead = args.ahead;
            } else if let Some(dir) = &args.parts {
                app.open_parts(dir, None);
            }
            if let Err(e) = ohl_structure_link::plugin_check::check_bundled() {
                log::error!("{e}");
                app.message = Some((e, true));
            }
            Ok(Box::new(app))
        }),
    );
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
