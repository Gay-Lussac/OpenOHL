// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A ground where its line says the structure stands: the terrain's surface,
//! and its boreholes by coordinates.

use std::borrow::Cow;

use ohl_core::units::Angle;
use ohl_foundation_model::boreholes::Site;
use ohl_foundation_model::ground::GroundProfile;
use ohl_structure_loads::{PlacedFoundation, PlacedSurface};

/// Where a slope is from that the line's terrain gives.
pub const BY_TERRAIN: &str = "the line's terrain";

/// `ground` at `site`, with the line's terrain for its surface where the
/// file says none.
pub fn on_terrain<'g>(
    ground: &'g GroundProfile,
    site: Option<&Site>,
    surface: Option<&PlacedSurface>,
) -> Cow<'g, GroundProfile> {
    let falls = surface.and_then(|s| {
        let [slope, way] = [s.slope_deg, s.falls_to_deg].map(|d| Angle::from_si(d.to_radians()));
        ground.on_surface(slope, way, BY_TERRAIN)
    });
    let there = falls.map_or(Cow::Borrowed(ground), Cow::Owned);
    if there.boreholes.is_empty() {
        return there;
    }
    Cow::Owned(there.at_site(site))
}

/// The same by what a line-values file says of the structure.
pub fn on_line<'g>(
    ground: &'g GroundProfile,
    line: Option<&PlacedFoundation>,
) -> Cow<'g, GroundProfile> {
    let site = line.map(site);
    on_terrain(ground, site.as_ref(), line.and_then(|l| l.surface.as_ref()))
}

/// Where the structure stands.
fn site(p: &PlacedFoundation) -> Site {
    Site {
        at: p.at,
        crs: p.crs.clone(),
        right_deg: p.right_deg,
        up: p.surface.map_or(0.0, |s| s.up),
    }
}
