// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The example plugin (`plugins/examples/foundation-check-example`) in a
//! folder of a test's own. Without it built the tests that need it are
//! skipped; with `OHL_REQUIRE_PLUGIN_TESTS` set they fail instead.

use std::path::{Path, PathBuf};

use ohl_foundation_calc::{Input, calculate, within};
use ohl_foundation_link::Structure;
use ohl_foundation_link::check::{BESIDE, Checked, Inside, Norm, check};
use ohl_foundation_model::inside::Profiles;

#[path = "../../../../../tools/test_temp_dirs.rs"]
mod test_temp_dirs;
pub use test_temp_dirs::removed_at_end;

/// Its name.
pub const NAME: &str = "foundation-check-example";

/// A folder with the example plugin in `Plugins/`; none: it is not built.
pub fn folder(test: &str) -> Option<PathBuf> {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/examples")
        .join(NAME);
    let wasm = "target/wasm32-wasip2/release/foundation_check_example.wasm";
    if !from.join(wasm).is_file() {
        assert!(
            std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "plugins/examples/{NAME} not built"
        );
        eprintln!("skipping: plugins/examples/{NAME} not built");
        return None;
    }
    let name = format!("ohl-foundation-check-{test}-{}", std::process::id());
    let dir = removed_at_end(std::env::temp_dir().join(name));
    let to = dir.join(BESIDE).join(NAME);
    std::fs::create_dir_all(to.join(wasm).parent().unwrap()).unwrap();
    std::fs::copy(from.join("ohl-plugin.toml"), to.join("ohl-plugin.toml")).unwrap();
    std::fs::copy(from.join(wasm), to.join(wasm)).unwrap();
    Some(dir)
}

/// `input` judged by `norm`, with what is inside its concrete; `inside`: with
/// what (none: no profile is known, and no loads with a foot at its
/// resistance).
pub fn judged_by(
    norm: &Norm,
    input: &Input,
    structure: Option<&Structure>,
    inside: Option<Inside>,
) -> Checked {
    let profiles = Profiles::default();
    let inside = inside.unwrap_or(Inside {
        profiles: &profiles,
        at_limit: &[],
        slope: None,
    });
    let mut results = calculate(input).unwrap();
    within::add(&mut results, input, inside.profiles, inside.at_limit);
    check(norm, input, &results, structure, inside)
}
