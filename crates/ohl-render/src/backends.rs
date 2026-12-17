// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Which graphics interfaces are tried.
//!
//! On Windows, DirectX 12 and then OpenGL, never Vulkan on its own: merely
//! asking a Vulkan driver what it offers runs the driver's code, and a faulty
//! one ends the program there without a message (2026-12-17: an integrated
//! graphics chip whose DirectX 12 and OpenGL work). `WGPU_BACKEND`
//! (`dx12`, `vulkan`, `gl`, a list with commas) decides where it is set.

use wgpu::Backends;

/// The interfaces to try on this system, `default` those wgpu would.
pub fn backends(default: Backends) -> Backends {
    chosen(cfg!(windows), Backends::from_env(), default)
}

/// [`backends`] for a system and a value of `WGPU_BACKEND`. A value that
/// names none (a typing error) counts as not set.
fn chosen(windows: bool, asked: Option<Backends>, default: Backends) -> Backends {
    match asked.filter(|b| !b.is_empty()) {
        Some(b) => b,
        None if windows => Backends::DX12 | Backends::GL,
        None => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_never_tries_vulkan_unasked() {
        let all = Backends::all();
        let b = chosen(true, None, all);
        assert_eq!(b, Backends::DX12 | Backends::GL);
        assert!(!b.contains(Backends::VULKAN));
        // A typing error in the variable does not bring it back.
        let typo = Backends::from_comma_list("dx13");
        assert_eq!(chosen(true, Some(typo), all), b);
    }

    #[test]
    fn the_variable_decides_and_other_systems_stay() {
        let all = Backends::all();
        for windows in [true, false] {
            for (name, b) in [
                ("vulkan", Backends::VULKAN),
                ("dx12", Backends::DX12),
                ("gl", Backends::GL),
                ("gl, dx12", Backends::GL | Backends::DX12),
            ] {
                let asked = Some(Backends::from_comma_list(name));
                assert_eq!(chosen(windows, asked, all), b, "{name}");
            }
        }
        assert_eq!(chosen(false, None, all), all);
        assert_eq!(chosen(false, None, Backends::PRIMARY), Backends::PRIMARY);
    }
}
