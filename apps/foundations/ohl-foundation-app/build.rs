// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The build id `ohl-foundations --version` prints (`OHL_BUILD_ID`): the
//! programs that start this one compare it with their own.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    build_id();
}

// The build id (`OHL_BUILD_ID`), as the other applications'.
include!("../../../tools/build_id.rs");
