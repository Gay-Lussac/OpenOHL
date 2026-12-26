// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What stands under the structures of a line, by geometry from the
//! project's foundation files: their bodies in the 3D view (a display
//! option), and what the bill of foundations counts
//! ([`crate::foundation_bill`]). **Nothing is calculated here**: no load, no
//! ground and no design code is looked at beyond how the surface falls, which
//! makes the chimneys down a slope longer, as OHL-Foundations has them.

use std::collections::HashMap;
use std::sync::Arc;

use ohl_foundation_link::steel::feet_higher;
use ohl_foundation_model::bodies::Body;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_line::Structure;
use ohl_loads::route_types::TypeVersions;
use ohl_structure_edit::geometry::{feet_of, geometry_placed};
use ohl_structures::structures::to_global;
use ohl_structures::{InsulatorLibrary, LegChoice, PoleRef, StructureLibrary};
use ohl_terrain::Terrain;

use crate::model::Model;
use crate::scene::{Prim, grow, type_origin};
use crate::stands_on::{Library, placed_one, surface};

/// How round a round body is drawn.
const SIDES: usize = 12;

/// A structure type as it stands somewhere: its name, its extension, its
/// legs chosen one by one.
pub type Standing = (String, Option<String>, LegChoice);

/// The structure type `s` stands as, its route's version of it (none: it has
/// no type).
pub fn standing(s: &Structure, versions: &TypeVersions) -> Option<Standing> {
    Some((
        versions.type_of(s)?.to_owned(),
        s.extension.clone(),
        s.legs.clone(),
    ))
}

/// Where a structure type meets its foundations.
#[derive(Debug, Clone, PartialEq)]
pub struct Feet {
    /// Its feet in its own axes (right, ahead, up), m.
    pub at: Vec<[f64; 3]>,
    /// The diameter of its pole there, m.
    pub pole: Option<f64>,
}

impl Feet {
    /// Those of `of`, or why there are none.
    pub fn of(types: Option<&StructureLibrary>, of: &Standing) -> Result<Self, String> {
        let (id, extension, legs) = of;
        let t = (types.and_then(|t| t.get(id)))
            .ok_or_else(|| format!("structure type {id} is not in the library"))?;
        let none = InsulatorLibrary::default();
        let g = geometry_placed(t, &none, extension.as_deref(), legs);
        let at = feet_of(t, &g);
        if at.is_empty() {
            return Err(format!(
                "structure type {id} has no supports: nothing says where its foundations are"
            ));
        }
        let pole = match &t.pole {
            Some(PoleRef::Inline(p)) => p.diameter_at(t.foot_level()),
            _ => None,
        };
        Ok(Self { at, pole })
    }

    /// The longest way between two of them in plan, m.
    fn across(&self) -> f64 {
        let mut out = 0.0_f64;
        for a in &self.at {
            for b in &self.at {
                out = out.max((a[0] - b[0]).hypot(a[1] - b[1]));
            }
        }
        out
    }
}

/// How much more each foot of `s` stands above its surface than its
/// foundation `f` says, m: on the ground of its file, with the line's terrain
/// where that says no slope. As OHL-Foundations has it from the same line.
/// Also what is not in it, where nothing says how the surface falls.
pub fn higher(
    s: &Structure,
    f: &FoundationType,
    ground: Option<&GroundProfile>,
    feet: &Feet,
    crs: Option<&str>,
    terrain: Option<&Terrain>,
) -> (Vec<f64>, Option<&'static str>) {
    // (Beams or a slab tie them: all as given, so no terrain is looked at.)
    if f.frame.is_some() || f.slab.is_some() || feet.at.len() < 2 {
        return (vec![0.0; feet.at.len()], None);
    }
    let there = ground.map(|g| {
        let mut p = placed_one(s, crs);
        p.surface = terrain.and_then(|t| surface(t, s));
        ohl_foundation_link::on_line(g, Some(&p)).into_owned()
    });
    let level = match &there {
        None => Some(NO_GROUND),
        Some(g) => (feet.at.iter())
            .any(|p| g.surface_at([p[0], p[1]]).is_none())
            .then_some(NO_SLOPE),
    };
    (feet_higher(f, there.as_ref(), &feet.at), level)
}

/// Said where the surface is taken as level under separate footings.
const NO_GROUND: &str = "longer chimneys down a slope: the structure has no ground";
const NO_SLOPE: &str = "longer chimneys down a slope: neither the ground's file nor the line's \
     terrain says how the surface falls";

/// A foundation under a structure type: the same for every structure alike.
#[derive(Debug)]
struct Alike {
    feet: Feet,
    foundation: FoundationType,
    /// What it lies within on level ground, in the structure's axes.
    within: Option<ohl_render::Bounds>,
}

/// One structure's.
#[derive(Debug, Clone)]
struct Under {
    of: Arc<Alike>,
    /// The id of its ground.
    ground: Option<String>,
}

/// The foundations drawn: what is alike once, each one's bodies made only
/// where it is drawn ([`Drawn::make`]).
#[derive(Debug, Default)]
pub struct Drawn {
    under: HashMap<u32, Under>,
    library: Option<Arc<Library>>,
}

impl Drawn {
    /// Those of the structures of `line` that `wanted` wants; what does not
    /// read is left out (the structure's window and the bill say why).
    ///
    /// Expected cost: one look at each structure, and each different pair of
    /// a structure type and a foundation read once.
    pub fn of(model: &Model, line: &ohl_line::Line, wanted: impl Fn(&Structure) -> bool) -> Self {
        let mut out = Self::default();
        let mut alike: HashMap<(Standing, String), Option<Arc<Alike>>> = HashMap::new();
        let versions = crate::scene::versions_of(model, line);
        for (k, s) in line.structures.iter().enumerate() {
            let Some(f) = s.foundation.as_deref() else {
                continue;
            };
            let (Some(id), Some(stands)) = (&f.foundation_type, standing(s, &versions)) else {
                continue;
            };
            if !wanted(s) {
                continue;
            }
            let library = out.library.get_or_insert_with(|| model.foundations_read());
            let made = alike
                .entry((stands, id.clone()))
                .or_insert_with_key(|(stands, id)| {
                    let foundation = library.foundation(id).ok()?.clone();
                    let feet = Feet::of(model.types.as_ref().map(|t| &t.0), stands).ok()?;
                    let mut within = None;
                    for b in foundation.bodies(&feet.at, feet.pole) {
                        for p in b.shape.faces(4).iter().flat_map(|f| &f.corners) {
                            grow(&mut within, *p);
                        }
                    }
                    Some(Arc::new(Alike {
                        feet,
                        foundation,
                        within,
                    }))
                });
            if let Some(of) = made {
                let under = Under {
                    of: of.clone(),
                    ground: f.ground.clone(),
                };
                out.under.insert(k as u32, under);
            }
        }
        out
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.under.is_empty()
    }

    /// Grows `b` by what the foundation of structure `k` lies within, down a
    /// slope of up to 45° too.
    pub fn reach(&self, k: u32, s: &Structure, b: &mut Option<ohl_render::Bounds>) {
        let Some((u, w)) = self.under.get(&k).and_then(|u| Some((u, u.of.within?))) else {
            return;
        };
        let lower = if u.ground.is_some() {
            u.of.feet.across()
        } else {
            0.0
        };
        let at = type_origin(s);
        for x in [w.min[0], w.max[0]] {
            for y in [w.min[1], w.max[1]] {
                for z in [w.min[2] - lower, w.max[2]] {
                    grow(b, to_global(at, s.orientation_deg, [x, y, z]));
                }
            }
        }
    }

    /// The bodies under structure `k`, in the structure's axes.
    fn bodies(
        &self,
        k: u32,
        s: &Structure,
        crs: Option<&str>,
        terrain: Option<&Terrain>,
    ) -> Vec<Body> {
        let Some(u) = self.under.get(&k) else {
            return Vec::new();
        };
        let ground =
            (u.ground.as_deref().zip(self.library.as_ref())).and_then(|(id, l)| l.ground(id).ok());
        let Alike {
            feet, foundation, ..
        } = &*u.of;
        let (higher, _) = higher(s, foundation, ground, feet, crs, terrain);
        foundation.bodies_higher(&feet.at, &higher, feet.pole)
    }

    /// Where the ray from `from` along the unit direction `along` first meets
    /// the foundation of structure `k` as it is drawn, m from `from`; only
    /// points `shows` says are drawn (a cut's slab).
    ///
    /// Expected cost: a box; its bodies made only where the ray meets that.
    #[allow(clippy::too_many_arguments)]
    pub fn hit(
        &self,
        k: u32,
        s: &Structure,
        crs: Option<&str>,
        terrain: Option<&Terrain>,
        from: [f64; 3],
        along: [f64; 3],
        shows: &dyn Fn([f64; 3]) -> bool,
    ) -> Option<f64> {
        let mut lies = None;
        self.reach(k, s, &mut lies);
        if !meets_box(&lies?, from, along) {
            return None;
        }
        let origin = type_origin(s);
        let mut first: Option<f64> = None;
        for b in self.bodies(k, s, crs, terrain) {
            for f in b.shape.faces(SIDES) {
                for t in f.triangles() {
                    let t = t.map(|p| to_global(origin, s.orientation_deg, p));
                    if let Some(d) = meets_triangle(&t, from, along)
                        && first.is_none_or(|x| d < x)
                        && shows([0, 1, 2].map(|i| from[i] + d * along[i]))
                    {
                        first = Some(d);
                    }
                }
            }
        }
        first
    }

    /// The foundation of structure `k` as it is drawn: filled, one of each
    /// colour, within the solids distance only.
    pub fn make(
        &self,
        k: u32,
        s: &Structure,
        crs: Option<&str>,
        terrain: Option<&Terrain>,
        out: &mut Vec<Prim>,
    ) {
        let origin = type_origin(s);
        let mut by_colour: Vec<([u8; 4], Vec<[f64; 3]>)> = Vec::new();
        for b in self.bodies(k, s, crs, terrain) {
            // (Seen through in OHL-Foundations; here one solid among many.)
            let [r, g, blue, _] = b.part.colour();
            let colour = [r, g, blue, 255];
            let at = match by_colour.iter().position(|c| c.0 == colour) {
                Some(at) => at,
                None => {
                    by_colour.push((colour, Vec::new()));
                    by_colour.len() - 1
                }
            };
            let all = &mut by_colour[at].1;
            for f in b.shape.faces(SIDES) {
                for t in f.triangles() {
                    all.extend(t.map(|p| to_global(origin, s.orientation_deg, p)));
                }
            }
        }
        out.extend(by_colour.into_iter().map(|(colour, points)| {
            let mut p = Prim::new(s.position, points, colour, 0.0).at(0, 0);
            p.filled = true;
            p.near = true;
            p
        }));
    }
}

/// Whether the ray from `from` along `along` meets the box `b`.
fn meets_box(b: &ohl_render::Bounds, from: [f64; 3], along: [f64; 3]) -> bool {
    let (mut near, mut far) = (0.0_f64, f64::INFINITY);
    for i in 0..3 {
        // (A millimetre wider, for rounding; a ray along a side divides by 0
        // and stays right: both ends the same side of it, or without end.)
        let a = (b.min[i] - 1e-3 - from[i]) / along[i];
        let c = (b.max[i] + 1e-3 - from[i]) / along[i];
        near = near.max(a.min(c));
        far = far.min(a.max(c));
    }
    near <= far
}

/// How far from `from` along `along` the ray meets triangle `t` (Möller and
/// Trumbore, 1997), from either side.
fn meets_triangle(t: &[[f64; 3]; 3], from: [f64; 3], along: [f64; 3]) -> Option<f64> {
    let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let (e, f) = (less(t[1], t[0]), less(t[2], t[0]));
    let p = cross(along, f);
    let size = dot(e, p);
    if size.abs() < 1e-12 {
        return None;
    }
    let s = less(from, t[0]);
    let u = dot(s, p) / size;
    let q = cross(s, e);
    let v = dot(along, q) / size;
    let d = dot(f, q) / size;
    // (A hair wider: no gap between two triangles of a face.)
    let edge = -1e-9;
    (u >= edge && v >= edge && u + v <= 1.0 - edge && d > 0.0).then_some(d)
}

/// Whether the surface of height `height` lies between `from` and the point
/// `far` m along the unit direction `along`, where `shows` says it is drawn: a
/// foundation there is hidden by it. From below the surface what stands in the
/// ground is seen, what stands above it is not.
///
/// Followed back from the point in steps of 0.25 m, growing with the distance.
pub fn hidden_by(
    height: &dyn Fn(f64, f64) -> Option<f64>,
    from: [f64; 3],
    along: [f64; 3],
    far: f64,
    shows: &dyn Fn([f64; 3]) -> bool,
) -> bool {
    let below = |back: f64| {
        let p = [0, 1, 2].map(|i| from[i] + (far - back) * along[i]);
        shows(p).then(|| height(p[0], p[1]).map(|z| p[2] < z))?
    };
    let mut last = below(0.0);
    let mut back = 0.0_f64;
    while back < far {
        back = (back + (0.01 * back).max(0.25)).min(far);
        let now = below(back);
        if let (Some(a), Some(b)) = (last, now)
            && a != b
        {
            return true;
        }
        last = now;
    }
    false
}
