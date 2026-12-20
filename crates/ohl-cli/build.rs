// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The code id (`OHL_CODE_ID`), which the caches on disk name, as
//! OHL-Design's.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    code_id();
}

include!("../../tools/code_id.rs");
