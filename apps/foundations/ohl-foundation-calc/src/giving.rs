// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a foundation moves under the loads on it, for the calculation of the
//! structure standing on it: the tilt of the rotation methods as
//! a turn of the structure's foot.
//!
//! Between a ground that gives as much as it can and one that gives as little
//! lies the real one, another under each foot: [`states`] are the ends to
//! calculate. In both a foot's movement is its own load's alone; what the
//! feet settle each other by evens them out, and is left out.

use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

use crate::methods;
use crate::result::Kind;
use crate::site::Site;
use crate::{Input, sites, water_down};

/// How a foot moves: shifted, m, and turned, rad, along x, y, z (x right of
/// the line, y ahead, z up).
pub type Movement = [f64; 6];

/// What the solves of a structure on giving feet begin with in the loads.
pub const ON_GIVING: &str = "on giving feet";

/// Up to that many feet every state is calculated, 16 for four.
pub const EVERY_STATE: usize = 4;

/// The states of `feet` feet to calculate, each foot soft (true) or stiff:
/// up to [`EVERY_STATE`] all of them; for more all soft, all stiff, each foot
/// soft among stiff ones and each stiff among soft ones (not every end:
/// [`NOT_EVERY_STATE`]). One foot: soft, as stiff ground only brings it
/// nearer to standing upright, which is calculated anyway.
pub fn states(feet: usize) -> Vec<Vec<bool>> {
    if feet == 1 {
        return vec![vec![true]];
    }
    if feet <= EVERY_STATE {
        return (0..1_usize << feet)
            .rev()
            .map(|s| (0..feet).map(|k| s >> k & 1 == 1).collect())
            .collect();
    }
    let but = |one: usize, soft: bool| (0..feet).map(|k| (k == one) != soft).collect();
    [vec![true; feet], vec![false; feet]]
        .into_iter()
        .chain((0..feet).map(|k| but(k, false)))
        .chain((0..feet).map(|k| but(k, true)))
        .collect()
}

/// Said for a structure on more feet than [`EVERY_STATE`].
pub const NOT_EVERY_STATE: &str = "NOT ON THE SAFE SIDE: of the ways in which the ground can be \
     soft under some feet and stiff under others only these are calculated: all soft, all stiff, \
     each foot soft among stiff ones, each stiff among soft ones; two or more feet between can \
     strain a member more; safe once those are calculated too, or with every foot on ground of \
     the same stiffness";

/// How a structure's foundation moves under the loads on all its feet.
pub struct Law<'a> {
    foundation: &'a FoundationType,
    ground: &'a GroundProfile,
    /// The pole or the block, and its loads file with the one foot.
    site: Box<Site<'a>>,
    file: SupportLoads,
}

/// What a law says for one set of loads.
pub struct Moved {
    /// Per foot.
    pub feet: Vec<Movement>,
    /// A foot is loaded beyond what its ground holds: the movements go on
    /// as if it held, and are no answer.
    pub beyond: Option<String>,
}

/// Hands the law of `foundation` in `ground` under `feet` to `f`. The error
/// says what is missing, or that such a foundation is not calculated yet.
pub fn with_law<T>(
    foundation: &FoundationType,
    ground: &GroundProfile,
    feet: &[Foot],
    f: impl FnOnce(&Law) -> T,
) -> Result<T, String> {
    foundation.check()?;
    ground.check()?;
    let id = &foundation.id;
    let later = |what: &str| {
        Err(format!(
            "foundation {id}: how {what} gives is not yet handed to the structure's calculation; \
             solve the structure on feet that do not move"
        ))
    };
    if foundation.slab.is_some() {
        return later("a slab under all legs");
    }
    if foundation.footing.is_some() {
        return later("a footing under each leg");
    }
    let loads = SupportLoads {
        format: String::new(),
        version: 0,
        software: String::new(),
        structure: String::new(),
        feet: feet.to_vec(),
        cases: vec![CaseLoads {
            case: String::new(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: vec![FootLoad::default(); feet.len()],
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    };
    let input = Input {
        foundation,
        ground,
        loads: &loads,
        rotation_limit: None,
        software: "",
    };
    let low = water_down(&input);
    let mut sites = sites(&input, low.as_ref())?;
    let site = sites.pop().filter(|_| sites.is_empty()).ok_or_else(|| {
        format!(
            "foundation {id} takes one foot, and the structure stands on {}",
            feet.len()
        )
    })?;
    Ok(f(&Law {
        foundation,
        ground,
        site: Box::new(site),
        file: loads.clone(),
    }))
}

impl Law<'_> {
    /// Whether every foot has a highest stiffness of its ground; without one
    /// a stiff foot does not move at all.
    pub fn stiffest_given(&self) -> bool {
        true
    }

    /// How the feet move under `loads`, those `soft` on ground that gives as
    /// much as it can, the others on ground that gives as little.
    pub fn moves(&self, _soft: &[bool], loads: &[FootLoad]) -> Result<Moved, String> {
        let mut file = self.file.clone();
        file.cases[0].feet = loads.to_vec();
        let input = Input {
            foundation: self.foundation,
            ground: self.ground,
            loads: &file,
            rotation_limit: None,
            software: "",
        };
        Ok(Moved {
            feet: vec![leans(&self.site, &input)?],
            beyond: None,
        })
    }

    /// What it takes for granted.
    pub fn taken(&self) -> Vec<&'static str> {
        vec![LEANS]
    }
}

const LEANS: &str = "the foundation leans by the largest tilt its methods give for these loads, \
     put the way the overturning moment acts (safe side): the pole that bends in ground that gives \
     way, the stiff body on springs, a block as published too. How far it shifts sideways or \
     settles does nothing to a structure on one foot, and is left out";

/// The tilt of a pole or a block: the largest of its methods', the way the
/// overturning moment acts.
fn leans(site: &Site, input: &Input) -> Result<Movement, String> {
    let load = input.loads.cases[0].feet[0];
    let [x, y] = site.moment_at(&load, site.depth);
    if x.hypot(y) == 0.0 {
        return Ok([0.0; 6]);
    }
    let mut largest: Option<f64> = None;
    let mut missing = Vec::new();
    for m in methods::rotations(site, input) {
        debug_assert_eq!(m.kind, Kind::Rotation);
        missing.extend(m.missing.iter().cloned());
        let Some(c) = m.cases.first() else { continue };
        if c.no_resistance {
            return Err(format!(
                "the ground does not hold the foundation under the loads of the leaning structure \
                 ({})",
                c.notes.last().map_or(m.title, |n| n.as_str())
            ));
        }
        largest = largest.into_iter().chain(c.tilt()).reduce(f64::max);
    }
    let tilt = largest.ok_or_else(|| {
        format!(
            "how far it leans is not known: missing {}",
            missing.join(", ")
        )
    })?;
    let by = tilt / x.hypot(y);
    Ok([0.0, 0.0, 0.0, x * by, y * by, 0.0])
}
