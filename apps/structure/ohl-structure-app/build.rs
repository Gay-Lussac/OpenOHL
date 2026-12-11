// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The build id `ohl-structure --version` prints (`OHL_BUILD_ID`): the
//! line application compares it with its own before it starts this one.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    build_id();
}

// The build id (`OHL_BUILD_ID`), as the line application's.
include!("../../../tools/build_id.rs");
