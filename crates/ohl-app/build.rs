// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The build id (`OHL_BUILD_ID`, compared with the structure
//! application's before it is started), the code id (`OHL_CODE_ID`, which
//! the caches on disk name, [`code_id`]) and, with the Python console, the
//! embedded interpreter's library directory as a run-time search path
//! (macOS and Linux), so the app finds libpython without environment
//! variables.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    build_id();
    code_id();
    #[cfg(feature = "python")]
    {
        let config = pyo3_build_config::get();
        if let Some(dir) = config.lib_dir()
            && std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os != "windows")
        {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{dir}");
        }
    }
}

// The build id (`OHL_BUILD_ID`), as the structure application's.
include!("../../tools/build_id.rs");

// The code id (`OHL_CODE_ID`), as `ohl`'s.
include!("../../tools/code_id.rs");
