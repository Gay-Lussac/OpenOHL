// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A ground where its line says the structure stands: the terrain's surface,
//! round it too, and its boreholes by coordinates.

use std::borrow::Cow;

use ohl_core::units::Angle;
use ohl_foundation_model::boreholes::Site;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::relief::Relief;
use ohl_structure_loads::{PlacedFoundation, PlacedSurface, PlacedTerrain};

/// Where a slope is from that the line's terrain gives.
pub const BY_TERRAIN: &str = "the line's terrain";

/// `ground` at `site`, with the line's terrain for its surface where the
/// file says none, and the `terrain` round it for the slope as a whole.
pub fn on_terrain<'g>(
    ground: &'g GroundProfile,
    site: Option<&Site>,
    surface: Option<&PlacedSurface>,
    terrain: Option<&PlacedTerrain>,
) -> Cow<'g, GroundProfile> {
    let falls = surface.and_then(|s| {
        let [slope, way] = [s.slope_deg, s.falls_to_deg].map(|d| Angle::from_si(d.to_radians()));
        ground.on_surface(slope, way, BY_TERRAIN)
    });
    let there = falls.map_or(Cow::Borrowed(ground), Cow::Owned);
    let there = match there.boreholes.is_empty() {
        true => there,
        false => Cow::Owned(there.at_site(site)),
    };
    match (terrain.and_then(relief_of), site) {
        (Some(r), Some(site)) => Cow::Owned(there.on_relief(r, site)),
        _ => there,
    }
}

/// The heights of the line's `terrain` round a structure (none: there is no
/// height in its middle).
pub fn relief_of(terrain: &PlacedTerrain) -> Option<Relief> {
    Relief::new(
        terrain.step,
        terrain.half,
        terrain.apart,
        terrain.heights.clone(),
        terrain.bridged.clone(),
    )
}

/// [`on_terrain`] by what a line-values file says of the structure.
pub fn on_line<'g>(
    ground: &'g GroundProfile,
    line: Option<&PlacedFoundation>,
) -> Cow<'g, GroundProfile> {
    let site = line.map(site);
    let surface = line.and_then(|l| l.surface.as_ref());
    let terrain = line.and_then(|l| l.terrain.as_ref());
    on_terrain(ground, site.as_ref(), surface, terrain)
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
