// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the line says the structure stands on: its foundation and its ground
//! by the id their files say, found beside the structure and picked. An id
//! that no file or more than one says is said, and nothing is picked for it.
//! What is picked by hand instead stays and is said not to be the line's; it
//! goes into the line only when the user says so ([`crate::choose`]). A
//! structure on its own has the same words from the choice file beside it.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui;
use ohl_foundation_model::boreholes::Site;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::library::{Named, NotTaken, the_one};
use ohl_structure_loads::{PlacedFoundation, PlacedSurface, PlacedTerrain};

use crate::files::{BESIDE, FOUNDATIONS, GROUNDS, MOVEMENTS, beside, name, written};
use crate::pages::{Then, Which};
use crate::panel::{FoundationPanel, Host, wrapped_row};
use crate::picked::Picked;

/// What the line the structure stands in says of its foundation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OfLine {
    /// The id of the foundation (none: not said).
    pub foundation: Option<String>,
    /// The id of the ground (none: not said).
    pub ground: Option<String>,
    /// The ground was confirmed for this structure where it stands.
    pub confirmed: bool,
    /// Where the structure stands: east, north, height, m.
    pub at: [f64; 3],
    /// The line's coordinate system (none: not said).
    pub crs: Option<String>,
    /// The way its right points, degrees from east, counter-clockwise seen
    /// from above (none: not said).
    pub right_deg: Option<f64>,
    /// How the line's terrain falls there (none: not said).
    pub surface: Option<PlacedSurface>,
    /// Its heights round the structure (none: not said).
    pub terrain: Option<PlacedTerrain>,
}

/// Slopes, or what lies between two planes, up to that count as one, rad.
const SAME: f64 = 0.035;

impl From<&PlacedFoundation> for OfLine {
    fn from(f: &PlacedFoundation) -> Self {
        Self {
            foundation: f.foundation_type.clone(),
            ground: f.ground.clone(),
            confirmed: f.confirmed,
            at: f.at,
            crs: f.crs.clone(),
            right_deg: f.right_deg,
            surface: f.surface,
            terrain: f.terrain.clone(),
        }
    }
}

/// A terrain that falls by less, in degrees, may well be level ground.
const NEARLY_LEVEL: f64 = 2.0;

impl OfLine {
    /// `ground` with the surface of the line's terrain where it says none
    /// itself, and its boreholes where the structure sees them.
    pub fn on_terrain<'g>(
        line: Option<&Self>,
        ground: &'g GroundProfile,
    ) -> Cow<'g, GroundProfile> {
        let site = line.map(|l| Site {
            at: l.at,
            crs: l.crs.clone(),
            right_deg: l.right_deg,
            up: l.surface.map_or(0.0, |s| s.up),
        });
        let surface = line.and_then(|l| l.surface.as_ref());
        let terrain = line.and_then(|l| l.terrain.as_ref());
        ohl_foundation_link::on_terrain(ground, site.as_ref(), surface, terrain)
    }

    /// Which surface the slope as a whole is looked at with, in words (none:
    /// neither the file nor the line gives one).
    pub(crate) fn slope_on(line: Option<&Self>, ground: &GroundProfile) -> Option<String> {
        let there = Self::on_terrain(line, ground);
        match (&ground.surface, &there.relief) {
            (Some(_), Some(_)) => {
                Some("On the surface the ground's file gives, not the line's terrain".to_owned())
            }
            (Some(_), None) => Some("On the surface the ground's file gives".to_owned()),
            (None, Some(r)) => Some(format!(
                "On the line's terrain, {:.0} m to each side",
                r.reach()
            )),
            (None, None) => None,
        }
    }

    /// What the terrain says of the surface against `ground`'s file, and
    /// whether they differ.
    fn surface_words(&self, ground: &GroundProfile) -> Option<(String, bool)> {
        let s = self.surface.as_ref()?;
        let mut text = if s.slope_deg < 0.5 {
            "The line's terrain is level there".to_owned()
        } else {
            format!(
                "The line's terrain falls by {:.0}\u{b0} there, towards {:.0}\u{b0} from the line \
                 ahead",
                s.slope_deg, s.falls_to_deg
            )
        };
        if s.off >= 0.3 {
            let _ = write!(text, ", {:.1} m off that plane at the most", s.off);
        }
        let Some(own) = &ground.slope else {
            // (Never rounded down here: who looked at it says so.)
            let nearly = if s.slope_deg < NEARLY_LEVEL {
                ". Nearly level: write slope = \"0 deg\" into the ground's file if it was looked \
                 at and is level; until then it counts as a slope"
            } else {
                ""
            };
            return Some((
                format!("{text}: taken, as the ground's file gives no slope{nearly}"),
                false,
            ));
        };
        let falls = |slope: f64, way: f64| [slope.tan() * way.sin(), slope.tan() * way.cos()];
        let there = falls(s.slope_deg.to_radians(), s.falls_to_deg.to_radians());
        let apart = match &ground.slope_direction {
            Some(way) => {
                let given = falls(own.value.si(), way.value.si());
                (there[0] - given[0]).hypot(there[1] - given[1])
            }
            // (Not said where to: only how much.)
            None => (there[0].hypot(there[1]) - own.value.si().tan()).abs(),
        } > SAME;
        apart.then(|| {
            (
                format!("{text}: the ground's file says otherwise, and that counts"),
                true,
            )
        })
    }
}

/// The line's word on one of the two files.
type Meant = Option<(String, Result<PathBuf, NotTaken>)>;

/// The line's words as last looked at.
#[derive(Default)]
pub(crate) struct Followed {
    /// The foundation's and the ground's.
    meant: [Meant; 2],
    /// Picked by the user since the structure is shown, and not followed
    /// by a pick of the line's.
    pub by_hand: [bool; 2],
    /// What the files looked at say they are, and when each was written.
    named: HashMap<PathBuf, (Option<SystemTime>, Option<Named>)>,
}

impl Followed {
    /// The files `which` beside the structure, what each says it is read.
    fn read(&mut self, dir: Option<&Path>, which: Which) -> Vec<PathBuf> {
        let files = beside(dir, extension(which));
        for f in &files {
            let at = written(f);
            if self.named.get(f).is_none_or(|(before, _)| *before != at) {
                let says = std::fs::read_to_string(f).ok();
                let says = says.and_then(|text| Named::read(&text));
                self.named.insert(f.clone(), (at, says));
            }
        }
        files
    }

    /// What the files in the folder of `which` in `dir` say they are, but for
    /// an id more than one says: none is taken for that.
    pub fn offered(&mut self, dir: &Path, which: Which) -> Vec<Named> {
        let home = dir.join(BESIDE[which as usize]);
        let mut all: Vec<Named> = (self.read(Some(dir), which).iter())
            .filter(|f| f.parent() == Some(&home))
            .filter_map(|f| self.named[f].1.clone())
            .collect();
        all.sort_by(|a, b| ohl_core::text::natural_cmp(&a.id, &b.id));
        let one = |n: &Named| all.iter().filter(|m| m.id == n.id).count() == 1;
        all.iter().filter(|n| one(n)).cloned().collect()
    }

    /// The one file beside the structure that says the id `id`. Its own
    /// folder, `Foundations` or `Grounds`, goes first: the line looks nowhere
    /// else. The other places only where nothing there says it.
    pub fn find(
        &mut self,
        dir: Option<&Path>,
        which: Which,
        id: &str,
    ) -> Result<PathBuf, NotTaken> {
        let files = self.read(dir, which);
        let home = dir.map(|d| d.join(BESIDE[which as usize]));
        let is_home = |f: &Path| f.parent() == home.as_deref();
        let among = |at_home: bool| {
            let names: Vec<(String, &Path)> = (files.iter())
                .filter(|f| is_home(f) == at_home)
                .map(|f| {
                    let name = f.file_name().unwrap_or_default().to_string_lossy();
                    (name.into_owned(), f.as_path())
                })
                .collect();
            let says = (names.iter())
                .filter_map(|(name, f)| Some((name.as_str(), self.named[*f].1.as_ref()?, *f)));
            the_one(says, id).map(Path::to_path_buf)
        };
        match among(true) {
            Err(NotTaken::Missing) => among(false),
            found => found,
        }
    }
}

fn extension(which: Which) -> &'static str {
    match which {
        Which::Foundation => FOUNDATIONS,
        Which::Ground => GROUNDS,
        Which::Feet => MOVEMENTS,
    }
}

/// `which` in the words of the panel.
pub(crate) fn word(which: Which) -> &'static str {
    match which {
        Which::Foundation => "foundation",
        Which::Ground => "ground",
        Which::Feet => "measured movements",
    }
}

/// The two a line says something of.
const BOTH: [Which; 2] = [Which::Foundation, Which::Ground];

impl FoundationPanel {
    pub(crate) fn picked_path(&self, which: Which) -> Option<&Path> {
        match which {
            Which::Foundation => self.foundation.as_ref().and_then(|p| p.doc.path()),
            Which::Ground => self.ground.as_ref().and_then(|p| p.doc.path()),
            Which::Feet => self.feet.as_ref().and_then(|p| p.doc.path()),
        }
    }

    /// Whether the line may pick `which`: no change of the user's is lost,
    /// and the user picked nothing but the line's own file, `before`.
    fn is_free(&self, which: Which, before: Option<&Path>) -> bool {
        let unsaved = match which {
            Which::Foundation => self.foundation.as_ref().is_some_and(Picked::unsaved),
            Which::Ground => self.ground.as_ref().is_some_and(Picked::unsaved),
            Which::Feet => self.feet.as_ref().is_some_and(Picked::unsaved),
        };
        let picked = self.picked_path(which);
        !unsaved && (!self.line.by_hand[which as usize] || (picked.is_some() && picked == before))
    }

    pub(crate) fn put(&mut self, which: Which, file: Option<PathBuf>) {
        match which {
            Which::Foundation => self.foundation = file.map(Picked::open),
            Which::Ground => self.ground = file.map(Picked::open),
            Which::Feet => self.feet = file.map(Picked::open),
        }
    }

    /// Takes what the line says, whenever that changed. It goes before what
    /// was picked for the structure on this computer another day (`opened`:
    /// the structure is shown only now); a pick the user makes now stays.
    pub(crate) fn follow_line(&mut self, host: &Host, opened: bool) {
        if opened {
            self.line.by_hand = [false; 2];
            self.line.meant = [None, None];
        }
        self.chosen.look(host.choice.as_ref());
        let says = self.stands_on(host);
        self.chosen.follow(&says);
        for (which, id) in BOTH.into_iter().zip([says.foundation, says.ground]) {
            let k = which as usize;
            let now: Meant = id.map(|id| {
                let file = self.line.find(host.dir, which, &id);
                (id, file)
            });
            let before = std::mem::replace(&mut self.line.meant[k], now.clone());
            let Some((_, file)) = now.filter(|now| before.as_ref() != Some(now)) else {
                continue;
            };
            let was = before.and_then(|(_, f)| f.ok());
            if self.is_free(which, was.as_deref()) {
                self.put(which, file.ok());
                self.line.by_hand[k] = false;
            }
        }
    }

    /// Said under the box of `which`: what the line says of it.
    pub(crate) fn line_row(&mut self, ui: &mut egui::Ui, host: &Host, which: Which) {
        let Some((id, meant)) = self.line.meant[which as usize].clone() else {
            return;
        };
        let warn = ui.visuals().warn_fg_color;
        let what = word(which);
        let [whose, not_it, take_it, as_said] = match host.in_line() {
            true => [
                "The line",
                "Not the line's: there it is",
                "Take the line's",
                "As the line says",
            ],
            false => [
                "Chosen for this structure",
                "Not what was chosen for this structure:",
                "Take that",
                "As chosen for this structure",
            ],
        };
        let file = match meant {
            Err(e) => {
                wrapped_row(ui, |ui| {
                    ui.colored_label(warn, format!("{whose}: {}", e.words(what, &id)));
                });
                return;
            }
            Ok(file) => file,
        };
        if self.picked_path(which) != Some(&file) {
            let mut take = false;
            wrapped_row(ui, |ui| {
                ui.colored_label(warn, format!("{not_it} {what} {id}"));
                take = ui
                    .small_button(take_it)
                    .on_hover_text(format!("Picks {} instead", name(&file)))
                    .clicked();
            });
            if take {
                self.leave(which, Then::Pick(Some(file)));
            }
            return;
        }
        let Some(line) = host.of_line.as_ref().filter(|_| which == Which::Ground) else {
            wrapped_row(ui, |ui| {
                ui.weak(as_said);
            });
            return;
        };
        let ground = self.ground.as_ref().and_then(|g| g.read.as_ref().ok());
        let away = ground.map(|g| match g.distance_to(line.at, line.crs.as_deref()) {
            Ok(d) => format!(", taken {d:.1} m from the structure"),
            Err(e) => format!(", its distance {e}"),
        });
        wrapped_row(ui, |ui| {
            ui.weak(format!("{as_said}{}", away.unwrap_or_default()));
            if let Some((text, differs)) = ground.and_then(|g| line.surface_words(g)) {
                match differs {
                    true => ui.colored_label(crate::notes::colour(ui, &text), text),
                    false => ui.weak(text),
                };
            }
            // (Else a tick says it, and changes it.)
            if host.choice.is_some() {
                return;
            }
            if line.confirmed {
                ui.weak("Confirmed for this structure");
            } else {
                ui.colored_label(warn, "Not confirmed for this structure")
                    .on_hover_text(
                        "Nobody said yet that this ground is the one under this structure: \
                         confirm it in OHL-Design, in the structure's window",
                    );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terrain_gives_the_surface_the_file_does_not() {
        let text = |slope: &str| {
            format!("id = \"G\"\norigin = \"report\"\n{slope}\n[[layer]]\nname = \"a\"\n")
        };
        let of = |slope: &str| GroundProfile::parse(&text(slope)).unwrap();
        let line = OfLine {
            surface: Some(PlacedSurface {
                slope_deg: 10.0,
                falls_to_deg: 90.0,
                within: 5.0,
                off: 0.4,
                up: 0.0,
            }),
            ..OfLine::default()
        };
        let bare = of("");
        let taken = OfLine::on_terrain(Some(&line), &bare);
        let slope = taken.slope.as_ref().unwrap();
        assert!((slope.value.si().to_degrees() - 10.0).abs() < 1e-9);
        assert_eq!(slope.source, ohl_foundation_link::BY_TERRAIN);
        assert!(taken.to_confirm().iter().any(|c| c.contains("slope")));
        assert!((taken.surface_at([5.0, 0.0]).unwrap() + 0.8816).abs() < 1e-4);
        let (words, differs) = line.surface_words(&bare).unwrap();
        assert!(!differs && words.contains("0.4 m off") && words.contains("taken"));
        // The file's own counts; said where it differs.
        let own = of("slope = \"0 deg\"");
        assert_eq!(*OfLine::on_terrain(Some(&line), &own), own);
        assert!(line.surface_words(&own).unwrap().1);
        let same = of("slope = \"9.5 deg\"\nslope_direction = \"95 deg\"");
        assert_eq!(line.surface_words(&same), None);
        assert_eq!(line.surface_words(&of("slope = \"11 deg\"")), None);
        assert_eq!(*OfLine::on_terrain(None, &bare), bare);
        assert_eq!(OfLine::default().surface_words(&bare), None);
        // Hardly a slope: it counts, and what to write if it is none is said.
        assert!(!words.contains("Nearly level"));
        for slope_deg in [0.3, 1.9] {
            let nearly = OfLine {
                surface: line.surface.map(|s| PlacedSurface { slope_deg, ..s }),
                ..OfLine::default()
            };
            assert!(
                nearly
                    .surface_words(&bare)
                    .unwrap()
                    .0
                    .contains("Nearly level")
            );
            let taken = OfLine::on_terrain(Some(&nearly), &bare);
            let slope = taken.slope.as_ref().unwrap().value.si().to_degrees();
            assert!((slope - slope_deg).abs() < 1e-9);
        }
    }

    /// The terrain round the structure is for the slope as a whole, turned with
    /// the structure's boreholes; which surface counts is said.
    #[test]
    fn which_surface_the_slope_is_on() {
        let text = |more: &str| {
            format!(
                "id = \"G\"\nversion = 2\norigin = \"report\"\nslope = \"0 deg\"\n{more}\n[[layer]]\nname = \"a\"\n"
            )
        };
        let bare = GroundProfile::parse(&text("")).unwrap();
        let typed =
            "slope_direction = \"0 deg\"\nsurface = { downhill = \"9 m\", uphill = \"9 m\" }";
        let typed = GroundProfile::parse(&text(typed)).unwrap();
        let round = PlacedTerrain::new(1.0, 80, &[2.8; 161 * 161], |[x, _]| Some(-0.5 * x));
        let line = OfLine {
            at: [10.0, 20.0, 400.0],
            terrain: Some(round),
            ..OfLine::default()
        };
        let there = OfLine::on_terrain(Some(&line), &bare);
        let r = there.relief.as_ref().unwrap();
        assert!((r.at([8.0, 3.0]).unwrap() + 4.0).abs() < 1e-9);
        assert_eq!((r.reach(), r.apart), (80.0, 2.8));
        // The slope the other methods take stays the file's.
        assert_eq!(there.slope, bare.slope);
        let on = |l: Option<&OfLine>, g| OfLine::slope_on(l, g).unwrap_or_default();
        assert!(on(Some(&line), &bare).contains("the line's terrain, 80 m"));
        assert!(on(Some(&line), &typed).contains("not the line's terrain"));
        assert!(!on(None, &typed).contains("terrain"));
        assert_eq!(OfLine::slope_on(None, &bare), None);
    }
}
