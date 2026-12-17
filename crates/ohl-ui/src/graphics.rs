// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How the applications open their window's graphics: eframe's own options,
//! with the interfaces [`ohl_render::backends()`] names (on Windows DirectX 12,
//! then OpenGL).

use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup};

/// The `wgpu_options` of every application's `NativeOptions`.
pub fn options() -> WgpuConfiguration {
    let mut o = eframe::NativeOptions::default().wgpu_options;
    if let WgpuSetup::CreateNew(setup) = &mut o.wgpu_setup {
        let d = &mut setup.instance_descriptor;
        d.backends = ohl_render::backends(d.backends);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_options_carry_the_interfaces() {
        let default = eframe::NativeOptions::default().wgpu_options;
        let WgpuSetup::CreateNew(before) = default.wgpu_setup else {
            panic!("eframe makes its own device");
        };
        let WgpuSetup::CreateNew(after) = options().wgpu_setup else {
            panic!("as before");
        };
        assert_eq!(
            after.instance_descriptor.backends,
            ohl_render::backends(before.instance_descriptor.backends)
        );
    }
}
