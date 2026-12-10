// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Structure types (`*.ohls`, one type per file) and their placement.
//!
//! **Local axes**: origin at the centre of the structure, **x to the
//! right of the line** looking ahead, **y ahead** along the line, z up
//! (right-handed). A placed structure has a position and a rotation: the
//! direction of its local x axis, degrees counter-clockwise from east.
//! z = 0 is the ground unless the type gives the level of its feet
//! (`foot = "-32 m"`, e.g. for a pylon drawn from a level under its lowest
//! crossarm): it is placed with its feet on the ground, raised by the
//! structure's height adjustment (foundations); an extension lengthens it
//! below z = 0, so everything above the feet rises by its `dz`.
//!
//! ```toml
//! format = "ohl-structure"
//! version = 1
//! id = "DL380-tangent"
//! name = "380 kV double circuit, tangent"
//! kind = "lattice"
//!
//! [[attachment]]
//! set = 1
//! phase = 1
//! label = "L1 left"
//! point = ["-12.5 m", "0 m", "45 m"]
//! insulator = "I-380-double"
//!
//! [[extension]]
//! name = "+3"
//! dz = "3 m"
//! ```
//!
//! **Strings (version 2)**: what hangs on the structure, defined
//! explicitly — **points** on the structure (`[[point]]`), **strings**
//! between them (`[[string]]`: a top — a point, or another string's wire
//! point — and a wire point, with an insulator from the library or a length
//! and weight given here, optionally the compression it may take) and
//! **wire points** (`[[wire]]`, where strings meet; with a `set`, where a
//! wire is clamped). A V-string is two strings to one wire point, a V with
//! a string below a third string from that wire point, a TAK a suspension
//! string to a wire point and two strain strings from it. A wire point's
//! position may be given; otherwise it hangs below its string (a strain
//! string with a `side`: along the line), or below the middle of its
//! strings' tops where their lengths meet:
//!
//! ```toml
//! [[point]]
//! label = "A1-L"
//! point = ["-14 m", "0 m", "40 m"]
//!
//! [[point]]
//! label = "A1-R"
//! point = ["-10 m", "0 m", "40 m"]
//!
//! [[wire]]
//! label = "V1"
//!
//! [[wire]]
//! label = "W1"
//! set = 1
//! # weight = "3 kN"   # a counterweight hanging at it
//!
//! [[string]]
//! label = "S1-L"
//! top = "A1-L"
//! wire = "V1"
//! length = "4.5 m"
//! weight = "400 N"
//!
//! [[string]]
//! label = "S1-R"
//! top = "A1-R"
//! wire = "V1"
//! length = "4.5 m"
//! weight = "400 N"
//!
//! [[string]]
//! label = "S1"
//! top = "V1"
//! wire = "W1"
//! length = "0.5 m"
//! weight = "50 N"
//! ```
//!
//! **Post insulators** (version 13): a string with `post = true` stands on
//! its top (a point: its base) and holds its wire point as a cantilever;
//! `hinged = true` makes it a braced post (another string to its wire
//! point holds it; `hinge_friction_nm` the moment, N·m, its hinge holds
//! before it turns — none: frictionless), `cantilever_load` its rating
//! across it, `exit_angle` and `exit_direction` its clamp's fixed
//! direction for a jumper — the
//! line's string fields of the same meaning ([`TypeString::post`]):
//!
//! ```toml
//! [[string]]
//! label = "P1"
//! top = "A1"
//! wire = "W1"
//! length = "1.5 m"
//! angle = "180 deg"          # upright
//! post = true
//! cantilever_load = "8 kN"
//! ```
//!
//! Version 1 files give each string as an `[[attachment]]` (set, phase,
//! point, insulator or string): read as before, their points labelled by
//! the string's top label or `A<set>-<phase>`.
//!
//! **Simple pylons**: the insulator strings can be given in the pylon file
//! itself instead of from the insulator library — where the string hangs
//! (`point`), its length, and a label at its top (insulator attachment
//! point) and at its bottom (wire attachment point). It hangs down, or
//! with a `side` it is a strain string along the line:
//!
//! ```toml
//! id = "D380-tangent"
//! name = "380 kV, 3 crossarms each side + earth wire"
//! kind = "lattice"
//! height = "62 m"
//!
//! [[attachment]]
//! set = 1
//! phase = 1
//! point = ["-12 m", "0 m", "40 m"]
//! string = { length = "5.2 m", top = "A1", bottom = "L1" }
//! ```
//!
//! **Stick drawing**: the `[[body]]` polylines when given; otherwise a mast
//! from the centre point (the origin) up to `height` (or the highest
//! attachment) and a crossarm from the mast to every attachment point.
//!
//! **Capacity** ([`Capacity`], optional): what the structure can carry,
//! for the structure checks. Method 1, allowable spans — the wind span and
//! weight span the type is designed for, by line angle (interpolated
//! linearly in the sine of half the angle, on the safe side —
//! [`Capacity::spans_at`]; a structure turning more than the last angle
//! fails); Method
//! 2, allowable loads at each attachment (a load tree), compared with the
//! factored loads times the load case's strength factor:
//!
//! ```toml
//! [[capacity.spans]]
//! angle = "0 deg"
//! wind_span = "400 m"
//! weight_span = "600 m"
//! min_weight_span = "-50 m"   # optional: uplift limit
//!
//! [[capacity.spans]]
//! angle = "10 deg"
//! wind_span = "300 m"
//! weight_span = "550 m"
//!
//! [[capacity.attachment]]
//! point = "A1-L"              # a point of the structure (version 1: set, phase)
//! vertical = "40 kN"          # downwards
//! uplift = "10 kN"            # optional (default: none allowed)
//! transverse = "30 kN"
//! longitudinal = "20 kN"
//! interaction = "linear"      # optional: the ratios add up (default: each on its own)
//! ```
//!
//! **Wind on the structure** ([`StructureWind`], optional): the area the
//! wind blows on, by height band, with its drag (force) coefficient; the
//! structure loads add the force of each band (weather case wind pressure
//! × drag × area) at the band's mid-height:
//!
//! ```toml
//! [[wind.band]]
//! from = "0 m"
//! to = "20 m"
//! area = "14 m²"     # projected on a plane along the line
//! drag = 3.0         # e.g. lattice faces about 2.8–3.2, round poles about 0.7–1.2
//! ```
//!
//! **Analysis** (optional): a finite-element model of the structure
//! (`model = "type.ohlfe"`, next to this file; its nodes name the
//! attachments they carry) and/or a pole (`pole = "id"`, a `.ohlp` file
//! in the same folder, or a `[pole]` table, [`crate::pole`]) — checked
//! with the attachment loads of each load case (`ohl_structures_fe`,
//! through `ohl_loads::capacity`).
//!
//! **Extension bodies** (version 3): an `[[extension]]` may carry its own
//! joints and members below the feet and leg extensions
//! ([`crate::extensions`]); a placed structure's finite-element model
//! includes the extension it stands on.
//!
//! **Body building** (version 3, written by the structure application):
//! a member's `group` (sections and reports per group), `made_by` on a
//! joint or member (the `[[generator]]` that wrote it, so a rebuild
//! replaces only that), `[[generator]]` (a generator's id, kind and
//! inputs) and `[[symmetry]]` (mirror planes kept while editing). The core
//! keeps the last two unread; `ohl-structure-edit` reads them. The joints
//! and members a generator writes are ordinary `[[node]]` and
//! `[[member]]` entries.

use ohl_core::units::Length;
use serde::Deserialize;

use crate::insulators::{AssemblyKind, InsulatorLibrary};
use crate::{Library, LibraryItem};

/// File extension of structure types.
pub const STRUCTURE_FILE_EXTENSION: &str = "ohls";
/// Format identifier.
pub const STRUCTURE_FILE_FORMAT: &str = "ohl-structure";
/// Newest format version read. Version 10 (2026-11-10) adds the shares
/// of the back and ahead spans' pull a load case's line forces take
/// (`back`, `ahead` in `[[load_case.line]]`, percent) and the load
/// quantities of those pulls (`pull_back_transverse`, … in
/// `[[load_case.load]]`) — raw tables here, read by the structure
/// application; a file is written at 10 only when a case uses them.
/// Version 12 (2026-11-11) adds a plugin's member check as the capacity
/// method (`[analysis] capacity = "plugin:<plugin>/<method>"`, read by
/// `ohl_structures_fe`); a file is written at 12 only when it names one.
/// Version 11 (2026-11-11) adds `joint_details = true`
/// ([`StructureType::joint_details`]: the calculation takes the joint
/// details, at level 4 only); a file is written at 11 only when it is set.
/// Version 9 (2026-11-02) adds the
/// connections of the members at the joints and the gusset plates
/// (`[[connection]]`, `[[plate]]`, [`crate::connections`]); a file is written
/// at 9 only when it has them. Version 8 (2026-10-27) adds a member's
/// design data (`[member.design]`, [`TypeMember::design`]); a file is
/// written at 8 only when a member has them. Version 7 adds a load case's two parts
/// (2026-10-25): line forces (`[[load_case.line]]`) and loads on the
/// structure itself (`[load_case.structure]`) — raw tables here, read by
/// the structure application; a file is written at 7 only when a case
/// uses them; and a string's own volumes (`[[string.shape]]`,
/// [`TypeString::shapes`]). Version 6 adds the body generators'
/// options in `[[generator]]` (a panel's `width`, `redundants`, `plan`; a
/// body's `plan_auto`; a crossarm's `one_arm` — tables the core keeps
/// unread, read by the structure application), the load quantities
/// `structure_wind` and `structure_wind_factored` in
/// `[[load_case.load]]` (a surface load taking the line case's wind on the
/// body; the recipes are raw tables here too), a member's `bending` (a
/// `tension` member that also bends, as a frame) and `check = false` (a
/// modelling member, not design-checked), a joint's `kind` (`attach`,
/// `support`) and an attachment point's `offset` (2026-10-21), and anything
/// else added before the next release; a file is written at 6 only when it
/// uses one.
/// Version 5 adds the member kind `tension`
/// (a truss in tension only, slack in compression). Version 4 adds a
/// string's optional limits,
/// not checked by OpenOHL (`max_load`, `max_swing`, `max_swing_across`,
/// `max_swing_along`: [`crate::InsulatorLimits`]). Version 3 adds what the structure
/// application writes: a member's `group` and `made_by`, a joint's
/// `made_by`, `[[symmetry]]` and `[[generator]]` (and `[[load_case]]`),
/// the `[pole]` table and an extension's `node`, `member` and `leg`
/// tables; versions 1 to 5 read as before.
/// Version 13 (2026-11-15) adds a string's post fields (`post`, `hinged`,
/// `cantilever_load`, `exit_angle`, `exit_direction`: [`TypeString::post`],
/// [`POST_VERSION`]); a file is written at 13 only when a string gives one.
/// Version 14 (2026-11-15) adds `[analysis] tension_compression` (what
/// the tension-only members carry in compression, read by
/// `ohl_structures_fe`; [`TENSION_COMPRESSION_VERSION`]); a file is
/// written at 14 only when it gives the key. Version 15 (2026-11-15) adds
/// a hinged post's hinge friction (`hinge_friction_nm`:
/// [`TypeString::hinge_friction_nm`], [`HINGE_FRICTION_VERSION`]), written
/// only when a string gives one (an older program must not read such a
/// post as frictionless). Version 16 (2026-11-15) adds the optional
/// checks `[analysis] redundant_force` (percent of the compression in the
/// member a redundant member braces) and `climbing_load` (a vertical load
/// on every member at mid-length, alone), read by `ohl_structures_fe`
/// ([`REDUNDANT_FORCE_VERSION`], [`CLIMBING_LOAD_VERSION`]); a file is
/// written at 16 only when it gives one. Version 17 (2026-11-15) adds an
/// attachment point standing alone, linked to no joint (`[[point]]`
/// `unlinked = true` with its `point`: [`TypePoint::unlinked`],
/// [`UNLINKED_POINT_VERSION`]); a file is written at 17 only when a point
/// says so. Version 18 (2026-11-18, third round) adds the structure's
/// default minimum bolt distances (`[default_bolt_minimums]`:
/// [`crate::bolts::DefaultBoltMinimums`], [`DEFAULT_BOLT_MINIMUMS_VERSION`]);
/// a file is written at 18 only when it gives them. Version 19
/// (2026-11-19, joint details stage 4.6) adds `self_weight_from`
/// ([`StructureType::self_weight_from`], [`SelfWeightFrom`],
/// [`SELF_WEIGHT_FROM_VERSION`]): where a run's self-weight comes from
/// once every joint is defined; a file is written at 19 only when it gives
/// the key. Version 20 (2026-11-19, the joints' own checks) adds a plate's
/// own bolts onto the joint's leg (`[plate.leg_bolts]`:
/// [`crate::connections::PlateLegBolts`],
/// [`crate::connections::PLATE_LEG_BOLTS_VERSION`]); a file is written at
/// 20 only when a plate gives them. Version 21 (2026-11-19, the
/// decision of that day) adds the bolt grades set on members' bolts
/// (`[[bolt_grade]]`: [`crate::bolts::BoltGrade`], and a member's
/// `bolt_grade`: [`TypeMember::bolt_grade`], [`BOLT_GRADE_VERSION`]); a
/// file is written at 21 only when a member names one. Version 22
/// (2026-11-19, the automatic joint layout's bent plate, J2b) adds a plate
/// bent from another (`[plate.bend]`: [`crate::connections::TypeBend`],
/// [`crate::connections::PLATE_BEND_VERSION`]); a file is written at 22
/// only when a plate is bent. Version 23 (2026-11-20, the automatic joint
/// layout's L2) adds the member a plate lies on (a plate's `on`:
/// [`crate::connections::TypePlate::on`],
/// [`crate::connections::PLATE_ON_VERSION`]); a file is written at 23 only
/// when a plate names one. Version 24 (2026-11-22, the automatic joint
/// layout's L14) adds the member whose own end bolts hold a plate (a
/// plate's `held_by`: [`crate::connections::TypePlate::held_by`],
/// [`crate::connections::PLATE_HELD_BY_VERSION`]); a file is written at 24
/// only when a plate names one. Version 25 (2026-11-22, the automatic joint
/// layout's L15) adds a plate lying between the angles of the built-up
/// member it is on (a plate's `between`:
/// [`crate::connections::TypePlate::between`],
/// [`crate::connections::PLATE_BETWEEN_VERSION`]); a file is written at 25
/// only when a plate says so. Version 26 (2026-11-24, the automatic joint
/// layout's L20) adds a plate's own bolts onto a second member (a level
/// plate across two horizontals, `[plate.also_bolts]`:
/// [`crate::connections::TypePlate::also_bolts`],
/// [`crate::connections::PLATE_ALSO_BOLTS_VERSION`]); a file is written at
/// 26 only when a plate gives them. Version 27 (2026-11-25, the automatic
/// joint layout's L24) adds the structure's own detailing practice
/// (`[layout_practice]`: [`StructureType::layout_practice`],
/// [`LAYOUT_PRACTICE_VERSION`]); a file is written at 27 only when it has
/// one. Version 28 (2026-11-25, the automatic joint layout's J7b) adds a
/// weld's sides (`[[plate.weld]] sides`, the fillets on one side of the
/// plate or both: [`crate::connections::TypeWeld::sides`],
/// [`crate::connections::WELD_SIDES_VERSION`]); a file is written at 28
/// only when a weld gives them. Version 29 (2026-11-26, the automatic joint
/// layout's L31) adds a joint's review tick (a joint's `reviewed`:
/// [`TypeNode::reviewed`], [`REVIEWED_VERSION`]); a file is written at 29
/// only when a joint is ticked. Version 30 (2026-11-26, the automatic joint
/// layout's L29) adds the detailing practice's plate thickness rules
/// (`[layout_practice.plates]` `least_thickness` and `thicknesses`:
/// [`LAYOUT_PRACTICE_THICKNESS_VERSION`]); a file is written at 30 only
/// when its practice gives one. Version 31 (2026-11-27, the automatic
/// joint layout's L33) adds the second plate of a member end lying between
/// two plates (`[plate.paired]`: [`crate::connections::PlatePaired`],
/// [`crate::connections::PLATE_PAIRED_VERSION`]); a file is written at 31
/// only when a plate gives one. Version 32 (2026-11-28, the automatic
/// joint layout's L34, lap first) lets a member end's `cut` lie below 0 —
/// its steel past the work point, lapped onto the flange of the member it
/// bolts onto ([`crate::connections::CUT_BELOW_ZERO_VERSION`]); a file is
/// written at 32 only when an end has such a cut. Version 33 (2026-11-29,
/// the automatic joint layout's L34) adds a member end's `shares_bolt` —
/// its one bolt also the one bolt of another member's end on the other
/// face of the flange both bolt onto, one bolt through three plies
/// ([`crate::connections::SHARED_BOLT_VERSION`]); a file is written at 33
/// only when an end gives one. Version 34 (2026-11-29, the automatic joint
/// layout's L34, decision 19) adds the detailing practice's
/// limit of an end's own line for the ends bolted flat, pulled in
/// (`[layout_practice.limits]` `pull_in_line_deg`:
/// [`LAYOUT_PRACTICE_PULL_LINE_VERSION`]); a file is written at 34 only
/// when its practice gives one. Version 35 (2026-12-02, the automatic joint
/// layout's L34, decision 25) adds a member end's `stacked_on` — its leg
/// on the leg of another end on the same face of the flange both bolt
/// onto, one bolt through both legs and the flange
/// ([`crate::connections::STACKED_ON_VERSION`]) — and the detailing
/// practice's option that lets the layout stack two light ends
/// (`[layout_practice.faces]` `stack_light_ends`:
/// [`LAYOUT_PRACTICE_STACK_VERSION`]); a file is written at 35 only when
/// an end or its practice gives one. Version 36 (2026-12-05, the automatic
/// joint layout's L34, question 50 (a)) lets a plate's own bolts onto a
/// built-up member name the angle they pass through (`[plate.leg_bolts]`
/// `angle`: [`crate::connections::PLATE_LEG_BOLTS_ANGLE_VERSION`]); a file
/// is written at 36 only when a plate's bolts name one. Version 37
/// (2026-12-08) adds what a string's ratings are (`ratings =
/// "failing_load"` or `"design_value"`: [`TypeString::ratings`],
/// [`RATINGS_VERSION`]); a file is written at 37 only when a string states
/// it. Version 38 (2026-12-09, the member sizer's question 11) adds the
/// detailing practice's values for the member sizer (`[layout_practice.sizing]`
/// `longest_piece` and `[layout_practice.classes.<class>]` `steel`:
/// [`LAYOUT_PRACTICE_SIZING_VERSION`]); a file is written at 38 only when its
/// practice gives one. Version 39 (2026-12-10, the automatic joint
/// layout's L34, question 77) adds a crossing bolt — one bolt where two
/// members' runs cross, each running on through the joint as one part
/// (`[[crossing]]`: [`StructureType::crossings`],
/// [`crate::connections::CROSSING_VERSION`]); a file is written at 39 only
/// when it has one.
pub const STRUCTURE_FILE_VERSION: u32 = 39;

/// The structure file version of the detailing practice's values for the
/// member sizer (`[layout_practice.sizing]` `longest_piece`,
/// `[layout_practice.classes.<class>]` `steel`; O49 question 11, decided
/// 2026-12-09). An older program refuses such a file (rather than creating
/// its members without them).
pub const LAYOUT_PRACTICE_SIZING_VERSION: u32 = 38;

/// The structure file version of what a string's ratings are (`ratings`;
/// decided 2026-12-08).
pub const RATINGS_VERSION: u32 = 37;

/// The structure file version of a joint's review tick (`reviewed` on a
/// `[[node]]`, O44 L31, 2026-11-26).
pub const REVIEWED_VERSION: u32 = 29;

/// The structure file version of the joint layout's detailing practice
/// (`[layout_practice]`, O44 L24, 2026-11-25).
pub const LAYOUT_PRACTICE_VERSION: u32 = 27;

/// The structure file version of the detailing practice's plate thickness
/// rules (`[layout_practice.plates]` `least_thickness`, `thicknesses`;
/// O44 L29, 2026-11-26). An older program refuses such a file (rather than
/// laying it out without the rules).
pub const LAYOUT_PRACTICE_THICKNESS_VERSION: u32 = 30;

/// The structure file version of the detailing practice's limit of an
/// end's own line for the ends bolted flat, pulled in
/// (`[layout_practice.limits]` `pull_in_line_deg`; O44 L34, decision 19,
/// 2026-11-29). An older program refuses such a file (rather
/// than laying it out with its own limit).
pub const LAYOUT_PRACTICE_PULL_LINE_VERSION: u32 = 34;

/// The structure file version of the detailing practice's option to
/// stack two light ends on one face (`[layout_practice.faces]`
/// `stack_light_ends`; O44 L34, decision 25, 2026-12-02). An older program
/// refuses such a file (rather than laying it out without the option).
pub const LAYOUT_PRACTICE_STACK_VERSION: u32 = 35;

/// The structure file version of the bolt grades (`[[bolt_grade]]`, a
/// member's `bolt_grade`; decided 2026-11-19).
pub const BOLT_GRADE_VERSION: u32 = 21;

/// The structure file version of `self_weight_from` (2026-11-19).
pub const SELF_WEIGHT_FROM_VERSION: u32 = 19;

/// Where a run's self-weight comes from once every joint of a tower is
/// defined (`self_weight_from`, joint details stage 4.6, 2026-11-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelfWeightFrom {
    /// The default (the key left out): the conservative envelope until
    /// the counting is validated — where the weight loads the tower the
    /// larger of the counted mass and the members × the dead-load factor,
    /// where it holds the tower the lesser.
    #[default]
    Envelope,
    /// The members' steel × the dead-load factor, as before.
    Factor,
    /// The counted mass alone (opt-in; not on the safe side until the
    /// counting is validated: galvanising, fillers and fittings are not in
    /// it).
    Counted,
}

impl SelfWeightFrom {
    /// Every choice, in the order offered.
    pub const ALL: [SelfWeightFrom; 3] = [
        SelfWeightFrom::Envelope,
        SelfWeightFrom::Factor,
        SelfWeightFrom::Counted,
    ];

    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            SelfWeightFrom::Envelope => "envelope",
            SelfWeightFrom::Factor => "factor",
            SelfWeightFrom::Counted => "counted",
        }
    }
}

/// The structure file version of `[default_bolt_minimums]` (decided
/// 2026-11-18, third round): the default minimum end, edge and spacing of
/// bolts where no design code gives any, in bolt diameters.
pub const DEFAULT_BOLT_MINIMUMS_VERSION: u32 = 18;

/// The `[[generator]] kind` of the automatic joint layout's record
/// (written by the structure application; 2026-11-18). The core reads
/// only its `provisional` list (`[[member, joint], …]`: the member ends
/// whose bolts the layout gave and nobody chose yet), for the level
/// ([`StructureType::provisional_bolts`]).
pub const JOINT_LAYOUT_RECORD: &str = "joint_layout";

/// The structure file version of an attachment point linked to no joint
/// (`[[point]] unlinked = true`; decided 2026-11-15: "an attachment point
/// by itself then linked"). Such a point belongs to the level-1
/// description (points only): it never takes a joint by its position or
/// its name, its loads reach no member of the 3D structure (said, not on
/// the safe side) until it is linked.
pub const UNLINKED_POINT_VERSION: u32 = 17;

/// The structure file version of `[analysis] tension_compression`
/// (2026-11-15): `"buckling"` (the default) or `"none"`.
pub const TENSION_COMPRESSION_VERSION: u32 = 14;

/// The structure file version of a hinged post's hinge friction
/// (`hinge_friction_nm`; decided 2026-11-15).
pub const HINGE_FRICTION_VERSION: u32 = 15;

/// The structure file version of `[analysis] redundant_force` (decided
/// 2026-11-15): redundant members also checked for that percentage of the
/// compression in the member they brace; off when not given.
pub const REDUNDANT_FORCE_VERSION: u32 = 16;

/// The structure file version of `[analysis] climbing_load` (decided
/// 2026-11-15): flat members checked for that load at mid-length, alone;
/// off when not given.
pub const CLIMBING_LOAD_VERSION: u32 = 16;

/// Family of structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructureKind {
    /// Lattice tower.
    Lattice,
    /// Pole (steel, concrete, wood).
    Pole,
    /// Portal / gantry.
    Portal,
    /// Anything else.
    Other,
}

/// How much of a structure its file describes, worked out from what the
/// file holds ([`StructureType::detail`]). Checks that depend on the
/// structure's shape (distances to the structure body, structure analysis)
/// behave differently at each level: when designing such a check, decide
/// what it does for each of the three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Deserialize)]
#[serde(try_from = "u8")]
pub enum Detail {
    /// 1 — a stick figure: a mast and crossarms to the points where
    /// strings hang (or `[[body]]` polylines in one plane). Enough to
    /// place the wires and draw.
    #[default]
    Stick = 1,
    /// 2 — the pylon's members as sticks (`[[node]]` joints and
    /// `[[member]]`s without sections, or `[[body]]` polylines that make a
    /// 3D object); for drawings and distances to the structure.
    Outline = 2,
    /// 3 — a full design: every member with its section, the supports
    /// (or a separate finite-element model, `model`); for structure
    /// analysis.
    Design = 3,
    /// 4 — a full design with its joint details (decided 2026-11-11): level
    /// 3 by its members, and every end of every checked member with its
    /// joint detail ([`StructureType::ends_without_joint_details`] none).
    /// Only here may the calculation take the joints
    /// ([`StructureType::joint_details`]); everywhere else it behaves as
    /// level 3.
    Joints = 4,
}

impl TryFrom<u8> for Detail {
    type Error = String;

    fn try_from(v: u8) -> Result<Self, String> {
        match v {
            1 => Ok(Detail::Stick),
            2 => Ok(Detail::Outline),
            3 => Ok(Detail::Design),
            4 => Ok(Detail::Joints),
            _ => Err(format!(
                "detail {v}: 1 (stick figure), 2 (outline), 3 (full design) or 4 (full design \
                 with joint details)"
            )),
        }
    }
}

impl Detail {
    /// Its number in files.
    pub fn level(self) -> u8 {
        self as u8
    }

    /// Name in reports.
    pub fn name(self) -> &'static str {
        match self {
            Detail::Stick => "stick figure",
            Detail::Outline => "outline",
            Detail::Design => "full design",
            Detail::Joints => "full design with joint details",
        }
    }

    /// A full design (level 3 or 4): what structure analysis needs.
    pub fn is_design(self) -> bool {
        self >= Detail::Design
    }
}

/// Side of a strain attachment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Strain assembly towards the ahead span (+y).
    Ahead,
    /// Strain assembly towards the back span (−y).
    Back,
}

/// An attachment point of a structure type.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeAttachment {
    /// Set number.
    pub set: u32,
    /// Phase number.
    pub phase: u32,
    /// Label.
    #[serde(default)]
    pub label: String,
    /// Insulator attachment point in local axes.
    pub point: [Length; 3],
    /// Default insulator assembly id.
    #[serde(default)]
    pub insulator: Option<String>,
    /// For strain assemblies: which span the assembly points to.
    #[serde(default)]
    pub side: Option<Side>,
    /// Or: the string given here (instead of `insulator`).
    #[serde(default)]
    pub string: Option<InlineString>,
}

/// An insulator string defined in the pylon file.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InlineString {
    /// Length from the attachment point to the wire point.
    pub length: Length,
    /// Weight (default 0).
    #[serde(default)]
    pub weight: ohl_core::units::Force,
    /// Label of the top (insulator attachment point).
    #[serde(default)]
    pub top: String,
    /// Label of the bottom (wire attachment point).
    #[serde(default)]
    pub bottom: String,
}

/// An **attachment point** of a structure type: where strings hang
/// (version 2), linked to a joint (2026-10-21; the file keys stay `point`
/// and `node`). It is on a joint (`node`) or at a position of its own
/// (`point`: a stick figure's — the point is then its own joint,
/// [`JointSource::Point`]). On a joint it may sit at an `offset` from it
/// (version 6): a rigid link from the joint to the point, whose moment
/// the structure analysis applies. A point cannot be put on a member: a
/// file written before that places one along a member (`member`, `at`)
/// is read with a joint inserted there and the member split
/// ([`crate::on_members`]).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypePoint {
    /// Label, unique among the type's points and wire points.
    pub label: String,
    /// What it is, in words (free text).
    #[serde(default)]
    pub description: String,
    /// Position in local axes (filled from `node`, plus the `offset`,
    /// when it is given instead).
    #[serde(default)]
    pub point: Option<[Length; 3]>,
    /// Or: at a joint of the pylon.
    #[serde(default)]
    pub node: Option<String>,
    /// Files written before: along this member of the pylon… (read as a
    /// joint inserted there, [`crate::on_members`]; none once read).
    #[serde(default)]
    pub member: Option<String>,
    /// …at this fraction from its first joint (0–1).
    #[serde(default)]
    pub at: Option<f64>,
    /// From its joint (`node`) to the point, local axes (version 6; none:
    /// on the joint).
    #[serde(default)]
    pub offset: Option<[Length; 3]>,
    /// Linked to no joint (version 17, with its `point`; decided
    /// 2026-11-15): an attachment point standing alone — not on the joint
    /// at its position, not on its own joint. Its strings belong to the
    /// level-1 description; their loads reach no member of the 3D
    /// structure until it is linked (said, not on the safe side).
    #[serde(default)]
    pub unlinked: bool,
    /// The joint it is linked to, filled when the type is read
    /// ([`StructureType::joints`]): its `node`, else (a point at a
    /// position of its own) the joint at the same position, else its own
    /// joint; empty for an [`TypePoint::unlinked`] point.
    #[serde(skip)]
    pub joint: String,
}

impl TypePoint {
    /// Its position in local axes (once the type is read).
    pub fn position(&self) -> [Length; 3] {
        self.point.unwrap_or([Length::ZERO; 3])
    }

    /// Its offset from its joint as the file gives it, local axes, m
    /// (zero: none given; [`StructureType::point_offset`] gives the
    /// offset of a point at a position of its own too).
    pub fn offset_m(&self) -> [f64; 3] {
        self.offset.map_or([0.0; 3], |o| o.map(|v| v.si()))
    }

    /// Where it sits, as the file gives it.
    pub fn place(&self) -> PointPlace<'_> {
        match &self.node {
            Some(n) => PointPlace::Joint(n),
            None => PointPlace::Free(self.position().map(|v| v.si())),
        }
    }
}

/// What a joint is for (version 6, file key `kind` of a `[[node]]`): only
/// these two kinds exist; any other joint has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JointKind {
    /// An attach joint: strings hang here, through the attachment points
    /// linked to it.
    Attach,
    /// A support joint: where the structure stands on its foundation (its
    /// fixity is the joint's `support`).
    Support,
}

impl JointKind {
    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            JointKind::Attach => "attach",
            JointKind::Support => "support",
        }
    }

    /// From its name in files.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "attach" => Some(JointKind::Attach),
            "support" => Some(JointKind::Support),
            _ => None,
        }
    }
}

/// Where a joint the attachment points see comes from
/// ([`StructureType::joints`]).
#[derive(Debug, Clone, PartialEq)]
pub enum JointSource {
    /// A `[[node]]` of the file (a joint inserted on a member for a point
    /// a file placed along it included, [`crate::on_members`]).
    Node,
    /// An attachment point at a position of its own (a stick figure's):
    /// it is its own joint, on no member.
    Point,
}

/// A joint as the attachment points see it: a `[[node]]`, or one made by
/// the points themselves ([`JointSource`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// Id: the node's; for a joint made by points, the first point's label
    /// (with `-a`, `-a2`… when a node has that id, [`point_joints`]).
    pub id: String,
    /// Position in local axes, m (as in the file: not raised by an
    /// extension, [`StructureType::lift`]).
    pub position: [f64; 3],
    /// Its kind: the node's `kind` when given; else attach when an
    /// attachment point is linked to it, support when it has a
    /// `support`; else none.
    pub kind: Option<JointKind>,
    /// Where it comes from.
    pub source: JointSource,
}

/// Where a point of a structure type sits, as the file gives it (for
/// [`point_joints`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointPlace<'a> {
    /// On this joint (`node`).
    Joint(&'a str),
    /// At this position of its own (`point`), local axes, m.
    Free([f64; 3]),
}

/// Two positions closer than this are one joint's (rounding only), m.
pub const SAME_JOINT: f64 = 1e-6;

/// What a joint that is not an attach joint says when a point is to be
/// linked to it (decision 2026-10-21: only attach joints take
/// links; a joint's kind is set in OHL-Structure).
pub const NOT_ATTACH: &str = "not an attach joint: set its kind to attach in OHL-Structure";

/// The warning for attachment points `labels` linked to no joint, strings
/// hanging from them (decided 2026-11-15): their loads do not reach the 3D
/// structure.
pub fn unlinked_words(labels: &[&str]) -> String {
    format!(
        "NOT ON THE SAFE SIDE: attachment point{} {} linked to no joint: the strings hanging \
         from {} are not attached to the 3D structure (their loads do not reach the members, \
         so the members' usage is too low) until {} linked",
        if labels.len() == 1 { "" } else { "s" },
        labels.join(", "),
        if labels.len() == 1 { "it" } else { "them" },
        if labels.len() == 1 {
            "it is"
        } else {
            "they are"
        },
    )
}

/// Within this distance a point linked to a joint goes onto it without a
/// question (rounding, a snapped drag), m; farther, the user is asked
/// whether to move the point onto the joint or to keep its position at
/// an offset (decided 2026-11-15).
pub const ON_JOINT: f64 = 1e-3;

/// The joint each point is linked to, in order: the joint it is on; for
/// a point at a position of its own, the joint that names it as its
/// `attachment`, else the first joint at that position (within
/// [`SAME_JOINT`]), else its own joint. A joint made by a point takes its
/// label as its id, or (when a joint has that id already) the label with
/// `-a`, `-a2`, `-a3`… — the rule the structure analysis follows too
/// (and [`crate::on_members`] for joints inserted on members).
///
/// `joints`: the joints' ids and positions (local axes, m) and the point
/// label each names as its `attachment` (if any).
pub fn point_joints(
    joints: &[(&str, [f64; 3], Option<&str>)],
    points: &[(&str, PointPlace)],
) -> Vec<String> {
    let mut taken: std::collections::BTreeSet<String> =
        joints.iter().map(|(id, _, _)| (*id).to_owned()).collect();
    let own = crate::on_members::free_point_id;
    points
        .iter()
        .map(|(label, place)| match *place {
            PointPlace::Joint(id) => id.to_owned(),
            PointPlace::Free(p) => {
                let carried = joints.iter().find(|(_, _, a)| *a == Some(*label));
                let here = || {
                    joints.iter().find(|(_, q, _)| {
                        (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt() <= SAME_JOINT
                    })
                };
                match carried.or_else(here) {
                    Some((id, _, _)) => (*id).to_owned(),
                    None => own(label, &mut taken),
                }
            }
        })
        .collect()
}

/// A joint of the pylon (levels 2 and 3), in local axes. The fields for
/// the finite-element check (`support`, `spring`, `attachment`) are read
/// by `ohl_structures_fe`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeNode {
    /// Id, unique among the joints.
    pub id: String,
    /// Position in local axes.
    pub point: [Length; 3],
    /// Support: `"fixed"`, `"pinned"` or the fixed directions.
    #[serde(default)]
    pub support: Option<toml::Value>,
    /// Spring stiffnesses at a support.
    #[serde(default)]
    pub spring: Option<toml::Value>,
    /// The point of the type it carries (also set by a point's `node`).
    #[serde(default)]
    pub attachment: Option<toml::Value>,
    /// What it is for (version 6): `attach` or `support`; none: worked
    /// out ([`Joint::kind`]).
    #[serde(default)]
    pub kind: Option<JointKind>,
    /// The `[[generator]]` that wrote it (its id): a rebuild of that
    /// generator replaces it; none: made by hand.
    #[serde(default)]
    pub made_by: Option<String>,
    /// Reviewed by hand (version 29, O44 L31, 2026-11-26): the stamp of
    /// the joint's layout when a reviewer ticked it in OHL-Structure's
    /// *Review the joints left*; read as reviewed only while the joint's
    /// layout still gives that stamp (the structure application works it
    /// out; the core passes it through and uses it for nothing — no check
    /// takes it). None: not reviewed (every file before version 29).
    #[serde(default)]
    pub reviewed: Option<String>,
}

/// A member of the pylon between two joints (levels 2 and 3). Without a
/// section it is only a stick; the finite-element fields (`kind`,
/// `reference`, `roll`, `orientation`, `k`, `lk`, `pretension`,
/// `capacity_tension`, `capacity_compression`, `dead_load_factor`, `bending`,
/// `check`) are read by
/// `ohl_structures_fe`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeMember {
    /// Id, unique among the members.
    pub id: String,
    /// Its two joints.
    pub nodes: [String; 2],
    /// Section id: in the project's section library (`.ohlsec`) or a
    /// `[[section]]` table of the file (resolved by `ohl_structures_fe`,
    /// the library first); needed for a full design.
    #[serde(default)]
    pub section: Option<String>,
    /// `truss` (default), `frame`, `cable` or (version 5) `tension` (a
    /// truss in tension only).
    #[serde(default)]
    pub kind: Option<String>,
    /// Frame: a direction in the local x–y plane.
    #[serde(default)]
    pub reference: Option<toml::Value>,
    /// Frame: turns the local y, z about x.
    #[serde(default)]
    pub roll: Option<toml::Value>,
    /// Effective length factor (buckling).
    #[serde(default)]
    pub k: Option<f64>,
    /// Cable: pretension.
    #[serde(default)]
    pub pretension: Option<toml::Value>,
    /// An angle's legs (local y, z) towards two structure directions
    /// (`"x+y-"`), instead of `reference` and `roll`.
    #[serde(default)]
    pub orientation: Option<toml::Value>,
    /// Effective length for buckling instead of k × length.
    #[serde(default)]
    pub lk: Option<toml::Value>,
    /// Tension capacity instead of the section's.
    #[serde(default)]
    pub capacity_tension: Option<toml::Value>,
    /// Compression capacity instead of the section's and the Euler load.
    #[serde(default)]
    pub capacity_compression: Option<toml::Value>,
    /// Factor on its self-weight, instead of `[analysis]
    /// dead_load_factor`.
    #[serde(default)]
    pub dead_load_factor: Option<toml::Value>,
    /// Version 6: a `tension` member that also bends and twists, as a
    /// frame, while it is in the model (a tower program's tension-only
    /// beam).
    #[serde(default)]
    pub bending: Option<bool>,
    /// Version 6: `false` — a modelling member (a tower program's
    /// fictitious member): solved, not design-checked.
    #[serde(default)]
    pub check: Option<bool>,
    /// Version 8: its design data for a capacity method (`[member.design]`:
    /// effective length ratios, end eccentricity and restraint, leg
    /// slenderness, bolts, class, crossing partner — read by
    /// `ohl_structures_fe::design`).
    #[serde(default)]
    pub design: Option<toml::Value>,
    /// Its member group (`"body-leg"`, `"body-bracing-3"`…): sections set
    /// and results reported per group.
    #[serde(default)]
    pub group: Option<String>,
    /// The `[[generator]]` that wrote it (its id): a rebuild of that
    /// generator replaces it; none: made by hand.
    #[serde(default)]
    pub made_by: Option<String>,
    /// Version 21 (decided 2026-11-19): the grade its bolts take — a
    /// `[[bolt_grade]]` of the file ([`StructureType::bolt_grades`]), set
    /// by OHL-Structure's Design › Bolt grade… (none: its bolts' own
    /// strengths, if any).
    #[serde(default)]
    pub bolt_grade: Option<String>,
}

/// A string of a structure type (version 2): from its top (a point, or a
/// wire point) to a wire point.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeString {
    /// Label, unique among the type's strings.
    pub label: String,
    /// What it is, in words (free text).
    #[serde(default)]
    pub description: String,
    /// Its top: a point, or another string's wire point.
    pub top: String,
    /// Its wire point.
    pub wire: String,
    /// Insulator assembly from the library (its length, weight, wind
    /// area).
    #[serde(default)]
    pub insulator: Option<String>,
    /// Or: its length…
    #[serde(default)]
    pub length: Option<Length>,
    /// …and weight (default 0).
    #[serde(default)]
    pub weight: Option<ohl_core::units::Force>,
    /// Compression it may take (none: tension only).
    #[serde(default)]
    pub compression: Option<ohl_core::units::Force>,
    /// Area the wind blows on (default: its insulator's, else none).
    #[serde(default)]
    pub wind_area: Option<ohl_core::units::Area>,
    /// A strain (dead-end) string, else a suspension string.
    #[serde(default)]
    pub strain: bool,
    /// Its angle from straight down (0 hanging, 90 level; default 0).
    #[serde(default)]
    pub angle: Option<ohl_core::units::Angle>,
    /// Its direction in plan in the type's axes (0 ahead along the line,
    /// 90 to the right, 180 back; default 0).
    #[serde(default)]
    pub direction: Option<ohl_core::units::Angle>,
    /// Files written before: a strain string along the line, ahead or back
    /// (read as level, direction 0° or 180°).
    #[serde(default)]
    pub side: Option<Side>,
    /// Version 4: the tension it is rated for (default: its insulator's;
    /// not checked by OpenOHL, [`crate::InsulatorLimits`]).
    #[serde(default)]
    pub max_load: Option<ohl_core::units::Force>,
    /// Version 4: the swing it may take from straight down, any direction
    /// (default: its insulator's; not checked).
    #[serde(default)]
    pub max_swing: Option<ohl_core::units::Angle>,
    /// Version 4: the swing it may take across the line (default: its
    /// insulator's; not checked).
    #[serde(default)]
    pub max_swing_across: Option<ohl_core::units::Angle>,
    /// Version 4: the swing it may take along the line (default: its
    /// insulator's; not checked).
    #[serde(default)]
    pub max_swing_along: Option<ohl_core::units::Angle>,
    /// Version 7 (2026-10-25): its own volumes (`[[string.shape]]`), each
    /// replacing its assembly's shape of the same name or added — as a
    /// line's string's own ([`crate::StringVolumes::with_overrides`]);
    /// every structure of the type takes them.
    #[serde(default, rename = "shape")]
    pub shapes: Vec<crate::StringShape>,
    /// Version 13 (2026-11-15): a **post insulator** — it stands on its
    /// top (a point of the structure: its base, the earthed end) and holds
    /// its wire point at its other end as a cantilever, rigidly; its load
    /// goes to its base with the moment of its length. As a line's string's
    /// `post` (`ohl_line::InsulatorString::post`); a string naming a library
    /// post (`kind = "post"`) is one whatever this says.
    #[serde(default)]
    pub post: bool,
    /// Version 13: a post on a **hinged** base (a braced line post): it
    /// turns about its base and takes its load along it only, so another
    /// string at its wire point (its brace) must hold it. Not given: a
    /// fixed (cantilever) post.
    #[serde(default)]
    pub hinged: bool,
    /// Version 13: a post's rated load across it at its top (default: its
    /// library post's; none: not checked).
    #[serde(default)]
    pub cantilever_load: Option<ohl_core::units::Force>,
    /// Version 13: the angle from the horizontal at which a post's clamp
    /// holds a jumper ending at its wire point (negative: down), fixed to
    /// the structure, from −90° to 90° (none: level). The line's
    /// `exit_angle_deg`.
    #[serde(default)]
    pub exit_angle: Option<ohl_core::units::Angle>,
    /// Version 13: the same clamp's direction in plan in the type's axes
    /// (0 ahead along the line, 90 to the right; none: towards the jumper's
    /// other end). The line's `exit_direction_deg`.
    #[serde(default)]
    pub exit_direction: Option<ohl_core::units::Angle>,
    /// Version 15 (decided 2026-11-15): a hinged post's hinge friction, the moment its hinge holds before it turns, N·m (a plain
    /// number: no moment unit). None: frictionless. The line's
    /// `hinge_friction_nm`.
    #[serde(default)]
    pub hinge_friction_nm: Option<f64>,
    /// Version 37 (decided 2026-12-08): what its ratings are — failing
    /// loads or design values ([`crate::RatingKind`]), for its own
    /// `max_load`, `compression` and `cantilever_load`. None: not stated
    /// (its insulator's kind for the ratings taken from it; read as
    /// failing loads). The line's `ratings`.
    #[serde(default)]
    pub ratings: Option<crate::RatingKind>,
}

/// The structure file version of a string's post fields (`post`, `hinged`,
/// `cantilever_load`, `exit_angle`, `exit_direction`; 2026-11-15).
pub const POST_VERSION: u32 = 13;

impl TypeString {
    /// Whether it gives any of the post fields of version 13
    /// ([`POST_VERSION`]).
    pub fn uses_post_fields(&self) -> bool {
        self.post
            || self.hinged
            || self.cantilever_load.is_some()
            || self.exit_angle.is_some()
            || self.exit_direction.is_some()
    }

    /// Whether it gives a hinge friction (version 15,
    /// [`HINGE_FRICTION_VERSION`]).
    pub fn uses_hinge_friction(&self) -> bool {
        self.hinge_friction_nm.is_some()
    }

    /// Its clamp's exit angle from the horizontal and direction in plan,
    /// degrees (none: not given).
    pub fn exit_deg(&self) -> (Option<f64>, Option<f64>) {
        let deg = |a: Option<ohl_core::units::Angle>| a.map(|a| a.si().to_degrees());
        (deg(self.exit_angle), deg(self.exit_direction))
    }

    /// Its own limits (not its insulator's; not checked by OpenOHL).
    pub fn limits(&self) -> crate::InsulatorLimits {
        crate::InsulatorLimits::of(
            self.max_load,
            self.max_swing,
            self.max_swing_across,
            self.max_swing_along,
        )
    }

    /// Its angle from straight down and direction in plan, degrees (a
    /// `side` of files written before: level, ahead 0° or back 180°).
    pub fn angles(&self) -> (f64, f64) {
        let deg = |a: Option<ohl_core::units::Angle>| a.map_or(0.0, |a| a.si().to_degrees());
        match (self.angle, self.direction, self.side) {
            (None, None, Some(Side::Ahead)) => (90.0, 0.0),
            (None, None, Some(Side::Back)) => (90.0, 180.0),
            (a, d, _) => (deg(a), deg(d)),
        }
    }
}

/// The unit vector, local axes (x right, y ahead, z up), of a string at
/// `angle` from straight down and `direction` in plan (0 ahead, 90 right),
/// degrees.
pub fn local_direction(angle: f64, direction: f64) -> [f64; 3] {
    let (a, d) = (angle.to_radians(), direction.to_radians());
    [a.sin() * d.sin(), a.sin() * d.cos(), -a.cos()]
}

/// Where strings of lengths `la` from `a` and `lb` from `b` meet: of the
/// circle both lengths reach, the point nearest `toward` (where the first
/// string's own direction points; a hanging V: the lowest).
pub fn v_meeting(a: [f64; 3], la: f64, b: [f64; 3], lb: f64, toward: [f64; 3]) -> Option<[f64; 3]> {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let d = (ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2]).sqrt();
    if d < 1e-9 || d > la + lb + 1e-9 || d < (la - lb).abs() - 1e-9 {
        return None;
    }
    let u = ab.map(|x| x / d);
    let along = (la * la - lb * lb + d * d) / (2.0 * d);
    let h = (la * la - along * along).max(0.0).sqrt();
    let c = [0, 1, 2].map(|k| a[k] + along * u[k]);
    let across = |d: [f64; 3]| {
        let dot = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
        let v = [0, 1, 2].map(|k| d[k] - dot * u[k]);
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (n > 1e-9).then(|| v.map(|x| x / n))
    };
    let v = across([0, 1, 2].map(|k| toward[k] - c[k])).or_else(|| across([0.0, 0.0, -1.0]))?;
    Some([0, 1, 2].map(|k| c[k] + h * v[k]))
}

/// A wire point of a structure type (version 2).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeWire {
    /// Label, unique among the type's points and wire points.
    pub label: String,
    /// What it is, in words (free text).
    #[serde(default)]
    pub description: String,
    /// Set number: a wire is clamped here.
    #[serde(default)]
    pub set: Option<u32>,
    /// Position in local axes (default: from its strings).
    #[serde(default)]
    pub point: Option<[Length; 3]>,
    /// A weight hanging at it (a counterweight).
    #[serde(default)]
    pub weight: Option<ohl_core::units::Force>,
}

pub use crate::extensions::{ExtendedBody, Extension, LegExtension};
pub use crate::pole::{InlinePole, PoleRef, PoleRing, PoleShape};

/// Allowable spans at a line angle (Method 1).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanLimit {
    /// Line angle (default 0).
    #[serde(default)]
    pub angle: Option<ohl_core::units::Angle>,
    /// Largest wind span (half the sum of the adjacent spans).
    pub wind_span: Length,
    /// Largest weight span (between the low points of the adjacent spans).
    pub weight_span: Length,
    /// Smallest weight span (uplift limit; may be negative). None: not
    /// checked.
    #[serde(default)]
    pub min_weight_span: Option<Length>,
}

/// How the load ratios of one attachment combine (Method 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interaction {
    /// Each direction on its own: the largest ratio.
    #[default]
    None,
    /// The ratios add up.
    Linear,
}

/// Allowable loads at one attachment (Method 2), in the structure's axes.
/// A direction without a value is not checked.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttachmentCapacity {
    /// The point of the structure.
    #[serde(default)]
    pub point: Option<String>,
    /// Or (version 1): the set…
    #[serde(default)]
    pub set: Option<u32>,
    /// …and phase of an attachment.
    #[serde(default)]
    pub phase: Option<u32>,
    /// Downwards.
    #[serde(default)]
    pub vertical: Option<ohl_core::units::Force>,
    /// Upwards (none: an upward load fails when `vertical` is given).
    #[serde(default)]
    pub uplift: Option<ohl_core::units::Force>,
    /// Across the line, either way.
    #[serde(default)]
    pub transverse: Option<ohl_core::units::Force>,
    /// Along the line, either way.
    #[serde(default)]
    pub longitudinal: Option<ohl_core::units::Force>,
    /// How the ratios combine.
    #[serde(default)]
    pub interaction: Interaction,
}

impl AttachmentCapacity {
    fn name(&self) -> String {
        match (&self.point, self.set, self.phase) {
            (Some(p), ..) => format!("point {p}"),
            (None, Some(s), Some(ph)) => format!("set {s} phase {ph}"),
            _ => "an attachment".into(),
        }
    }
}

/// What a structure type can carry (both methods optional).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capacity {
    /// Method 1: allowable spans by line angle.
    #[serde(default)]
    pub spans: Vec<SpanLimit>,
    /// Method 2: allowable loads per attachment.
    #[serde(rename = "attachment", default)]
    pub attachments: Vec<AttachmentCapacity>,
}

/// Allowable spans at one line angle (Method 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllowedSpans {
    /// Largest wind span, m.
    pub wind_span: f64,
    /// Largest weight span, m.
    pub weight_span: f64,
    /// Smallest weight span, m (none: not checked).
    pub min_weight_span: Option<f64>,
}

impl Capacity {
    /// The allowable spans at line angle `angle_deg` (either way):
    /// interpolated between the given angles linearly in
    /// \\( s = \sin(\theta/2) \\), the first ones below the first angle;
    /// `None` beyond the last angle (or without Method 1).
    ///
    /// On the safe side: the wires' pull across the structure at a line
    /// angle θ is \\( 2T\sin(\theta/2) = 2Ts \\). With the structure's
    /// response linear in its loads, each member's force is linear in the
    /// wind span, the weight span and \\( s \\); a largest span keeping every
    /// member within its capacity is then the least of functions linear in
    /// \\( s \\) — concave in \\( s \\) — and lies on or above the straight line
    /// between two of its values. A smallest weight span (uplift) is the
    /// largest of such functions — convex — and lies on or below its
    /// chord. So the interpolated limits never allow more than the type
    /// does between two given angles. Linear in θ they could: \\( s \\) is
    /// concave in θ, so a span falling linearly in \\( s \\) lies below its
    /// chord in θ.
    pub fn spans_at(&self, angle_deg: f64) -> Option<AllowedSpans> {
        let a = angle_deg.abs();
        let at = |l: &SpanLimit| l.angle.map_or(0.0, |x| x.degrees());
        let first = self.spans.first()?;
        let of = |l: &SpanLimit| AllowedSpans {
            wind_span: l.wind_span.si(),
            weight_span: l.weight_span.si(),
            min_weight_span: l.min_weight_span.map(|m| m.si()),
        };
        if a <= at(first) {
            return Some(of(first));
        }
        for w in self.spans.windows(2) {
            let (a0, a1) = (at(&w[0]), at(&w[1]));
            // The last angle itself, within rounding of degrees.
            if a <= a1 + 1e-9 {
                // Linear in the sine of half the angle (above).
                let half_sine = |deg: f64| (deg.to_radians() / 2.0).sin();
                let t = ((half_sine(a) - half_sine(a0)) / (half_sine(a1) - half_sine(a0)))
                    .clamp(0.0, 1.0);
                let (l0, l1) = (of(&w[0]), of(&w[1]));
                let lerp = |x: f64, y: f64| x + (y - x) * t;
                return Some(AllowedSpans {
                    wind_span: lerp(l0.wind_span, l1.wind_span),
                    weight_span: lerp(l0.weight_span, l1.weight_span),
                    min_weight_span: match (l0.min_weight_span, l1.min_weight_span) {
                        (Some(x), Some(y)) => Some(lerp(x, y)),
                        (x, y) => x.or(y),
                    },
                });
            }
        }
        None
    }

    /// The largest line angle allowed, degrees (none without Method 1).
    pub fn max_angle(&self) -> Option<f64> {
        self.spans
            .last()
            .map(|l| l.angle.map_or(0.0, |x| x.degrees()))
    }

    fn check(&self) -> Result<(), String> {
        let mut last = -1.0;
        for l in &self.spans {
            let a = l.angle.map_or(0.0, |x| x.degrees());
            if !(a > last && a < 180.0) {
                return Err("capacity.spans: angles must rise, from 0 to below 180°".into());
            }
            last = a;
            if !(l.wind_span.si() > 0.0 && l.weight_span.si() > 0.0) {
                return Err(format!("capacity.spans at {a}°: spans must be above 0"));
            }
            if l.min_weight_span
                .is_some_and(|m| m.si().is_nan() || m.si() >= l.weight_span.si())
            {
                return Err(format!(
                    "capacity.spans at {a}°: min_weight_span must be below weight_span"
                ));
            }
        }
        for c in &self.attachments {
            let positive = [c.vertical, c.uplift, c.transverse, c.longitudinal]
                .into_iter()
                .flatten()
                .all(|f| f.si() > 0.0);
            if !positive {
                return Err(format!("capacity: {}: loads must be above 0", c.name()));
            }
            match (&c.point, c.set, c.phase) {
                (Some(_), None, None) | (None, Some(_), Some(_)) => {}
                _ => {
                    return Err(format!(
                        "capacity: {}: give a point, or (version 1) a set and phase",
                        c.name()
                    ));
                }
            }
        }
        Ok(())
    }
}

/// One height band of the wind on a structure.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindBand {
    /// Bottom of the band, above the ground.
    pub from: Length,
    /// Top of the band.
    pub to: Length,
    /// Projected area facing the wind (across the line).
    pub area: ohl_core::units::Area,
    /// Drag (force) coefficient.
    pub drag: f64,
}

/// The wind on a structure: its height bands.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureWind {
    /// Bands, any order.
    #[serde(rename = "band", default)]
    pub bands: Vec<WindBand>,
}

impl StructureWind {
    fn check(&self) -> Result<(), String> {
        for b in &self.bands {
            let (from, to) = (b.from.si(), b.to.si());
            if !(from >= 0.0 && to > from && b.area.si() > 0.0 && b.drag > 0.0) {
                return Err(format!(
                    "wind band {from}–{to} m: from ≥ 0, to above from, area and drag above 0"
                ));
            }
        }
        Ok(())
    }
}

/// An outline polyline for drawings and the 3D view.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outline {
    /// Points in local axes.
    pub points: Vec<[Length; 3]>,
}

/// A structure type.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureType {
    /// `"ohl-structure"` (optional header).
    #[serde(default)]
    pub format: Option<String>,
    /// Format version (optional).
    #[serde(default)]
    pub version: Option<u32>,
    /// Unique id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Family.
    pub kind: StructureKind,
    /// Older files state the level; it now follows from the content
    /// ([`StructureType::detail`]).
    #[serde(default, rename = "detail")]
    stated_detail: Option<toml::Value>,
    /// Height of the mast top (local z) for the stick drawing (default:
    /// the highest attachment point).
    #[serde(default)]
    pub height: Option<Length>,
    /// Level of the feet in local z (default 0: z = 0 is the ground).
    #[serde(default)]
    pub foot: Option<Length>,
    /// What it is, in words (free text).
    #[serde(default)]
    pub description: String,
    /// Where the data comes from.
    #[serde(default)]
    pub source: Option<String>,
    /// Points where strings hang (version 2).
    #[serde(rename = "point", default)]
    pub points: Vec<TypePoint>,
    /// Strings (version 2).
    #[serde(rename = "string", default)]
    pub strings: Vec<TypeString>,
    /// Wire points (version 2).
    #[serde(rename = "wire", default)]
    pub wires: Vec<TypeWire>,
    /// Attachment points (version 1).
    #[serde(rename = "attachment", default)]
    pub attachments: Vec<TypeAttachment>,
    /// Height extensions.
    #[serde(rename = "extension", default)]
    pub extensions: Vec<Extension>,
    /// Outline polylines (stick drawing); empty: mast and crossarms are
    /// drawn from the attachment points.
    #[serde(rename = "body", default)]
    pub body: Vec<Outline>,
    /// Joints of the pylon (levels 2 and 3).
    #[serde(rename = "node", default)]
    pub nodes: Vec<TypeNode>,
    /// Members of the pylon (levels 2 and 3).
    #[serde(rename = "member", default)]
    pub members: Vec<TypeMember>,
    /// Version 9: the members' ends at the joints, where they say more
    /// than the members' design data ([`crate::connections`]).
    #[serde(rename = "connection", default)]
    pub connections: Vec<crate::connections::TypeConnection>,
    /// Version 9: gusset plates at the joints.
    #[serde(rename = "plate", default)]
    pub plates: Vec<crate::connections::TypePlate>,
    /// Splices (covers bolting members together) at the joints
    /// (2026-11-05, still version 9).
    #[serde(rename = "splice", default)]
    pub splices: Vec<crate::connections::TypeSplice>,
    /// Version 39 (2026-12-10, the automatic joint layout's L34, question
    /// 77): crossing bolts, one where two members' runs cross at a joint
    /// ([`crate::connections::TypeCrossing`]).
    #[serde(rename = "crossing", default)]
    pub crossings: Vec<crate::connections::TypeCrossing>,
    /// Version 11 (decided 2026-11-11): the calculation takes the joint
    /// details — each member end's eccentricity, restraint and bolts from
    /// its `[[connection]]`, a connection's `shift` as a rigid end offset.
    /// None or false (the default): the members are checked in their
    /// simple form, the connections not taken. Only honoured at level 4
    /// ([`Detail::Joints`]); set on a level 3 file it is not applied and
    /// the results say so ([`StructureType::joint_details_not_applied`]).
    #[serde(default)]
    pub joint_details: Option<bool>,
    /// Finite-element check: analysis options (read by
    /// `ohl_structures_fe`).
    #[serde(default)]
    pub analysis: Option<toml::Table>,
    /// Version 27 (2026-11-25, the automatic joint layout's L24): the
    /// structure's own **detailing practice** for the joint layout
    /// (`[layout_practice]`), read and checked by the structure application
    /// (`ohl_structure_link::practice`; the core passes it through). None:
    /// today's defaults (or a code plugin's practice). A file is written at
    /// 27 only when it has one ([`LAYOUT_PRACTICE_VERSION`]).
    #[serde(default)]
    pub layout_practice: Option<toml::Table>,
    /// Materials of the sections (read by `ohl_structures_fe`).
    #[serde(rename = "material", default)]
    pub materials: Vec<toml::Table>,
    /// Member sections (read by `ohl_structures_fe`).
    #[serde(rename = "section", default)]
    pub sections: Vec<toml::Table>,
    /// The model's own load case (read by `ohl_structures_fe`).
    #[serde(rename = "load", default)]
    pub loads: Vec<toml::Table>,
    /// Load-case recipes (read by the structure application,
    /// `ohl-structure-loads`).
    #[serde(rename = "load_case", default)]
    pub load_cases: Vec<toml::Table>,
    /// Mirror symmetry of the joints and members, kept while editing
    /// (read by the structure application, `ohl-structure-edit`).
    #[serde(rename = "symmetry", default)]
    pub symmetry: Vec<toml::Table>,
    /// Body generators and their inputs, to build the body again (read by
    /// the structure application, `ohl-structure-edit`); what they wrote
    /// are ordinary joints and members with a `made_by`.
    #[serde(rename = "generator", default)]
    pub generators: Vec<toml::Table>,
    /// What it can carry (structure checks).
    #[serde(default)]
    pub capacity: Option<Capacity>,
    /// The wind on the structure itself (structure loads).
    #[serde(default)]
    pub wind: Option<StructureWind>,
    /// A separate structure model for the finite-element check (`.ohlfe`
    /// file, relative to this file's folder) instead of the members here.
    #[serde(default)]
    pub model: Option<String>,
    /// The pole: `pole = "id"` (a `.ohlp` file in this file's folder,
    /// level 3) or a `[pole]` table ([`InlinePole`], levels 1 to 3).
    #[serde(default)]
    pub pole: Option<PoleRef>,
    /// Built from a pylon template: its id, the role and the values
    /// ([`crate::templates::recorded`]), to build it again.
    #[serde(default)]
    pub template: Option<toml::Table>,
    /// The default minimum bolt distances where no design code gives any
    /// (version 18; none: the starting values,
    /// [`crate::bolts::DefaultBoltMinimums::default`]).
    #[serde(default)]
    pub default_bolt_minimums: Option<crate::bolts::DefaultBoltMinimums>,
    /// Version 19 (2026-11-19, joint details stage 4.6): where a run's
    /// self-weight comes from once every joint is defined (none: the
    /// envelope of the counted mass and the members' steel × the dead-load
    /// factor, [`SelfWeightFrom::Envelope`]).
    #[serde(default)]
    pub self_weight_from: Option<SelfWeightFrom>,
    /// Version 21 (decided 2026-11-19): the bolt grades its members' bolts
    /// take (`[[bolt_grade]]`; a member names one by `bolt_grade`).
    #[serde(default, rename = "bolt_grade")]
    pub bolt_grades: Vec<crate::bolts::BoltGrade>,
}

/// An attachment of a placed structure, in global coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedAttachment {
    /// Set number.
    pub set: u32,
    /// Phase number.
    pub phase: u32,
    /// Label.
    pub label: String,
    /// Insulator attachment point.
    pub insulator_point: [f64; 3],
    /// Wire (clamp) point in still air.
    pub wire_point: [f64; 3],
    /// Insulator assembly id, if any.
    pub insulator: Option<String>,
    /// Insulator weight, N.
    pub insulator_weight: f64,
    /// V-string: the two leg attachment points, at ±`half_width` along the
    /// structure's local x axis from the insulator point (the centre).
    pub legs: Option<[[f64; 3]; 2]>,
    /// Label of the string's top (insulator attachment point).
    pub top_label: String,
    /// Label of the string's bottom (wire attachment point).
    pub bottom_label: String,
    /// The string is a strain string (a free member along its conductor).
    pub strain: bool,
}

/// A set of structure types, by id.
pub type StructureLibrary = Library<StructureType>;

impl LibraryItem for StructureType {
    const EXTENSION: &'static str = STRUCTURE_FILE_EXTENSION;
    const KIND: &'static str = "structure type";

    fn id(&self) -> &str {
        &self.id
    }

    /// Points written along a member get a joint inserted there
    /// ([`crate::on_members`]); points at a joint get its position (plus
    /// their offset), and every point its joint ([`TypePoint::joint`]).
    fn prepare(&mut self) -> Result<(), String> {
        self.insert_joints_on_members()?;
        let joint = |id: &str| -> Result<[f64; 3], String> {
            self.nodes
                .iter()
                .find(|n| n.id == id)
                .map(|n| n.point.map(|v| v.si()))
                .ok_or_else(|| format!("no joint \"{id}\""))
        };
        let mut placed = Vec::new();
        for p in &self.points {
            let bad = |m: String| format!("point {}: {m}", p.label);
            let shifted = |a: [f64; 3]| match p.offset {
                // No offset: the joint's position as it is.
                None => a,
                Some(o) => [a[0] + o[0].si(), a[1] + o[1].si(), a[2] + o[2].si()],
            };
            if p.unlinked && (p.node.is_some() || p.offset.is_some() || p.point.is_none()) {
                return Err(bad(
                    "an unlinked point stands alone: give its point, no node or offset".into(),
                ));
            }
            let at = match (&p.point, &p.node) {
                (Some(_), None) => {
                    if p.offset.is_some() {
                        return Err(bad("an offset is from a joint: give it with a node".into()));
                    }
                    None
                }
                (None, Some(n)) => Some(shifted(joint(n).map_err(bad)?)),
                _ => {
                    return Err(bad("give its point or a node (one of them)".into()));
                }
            };
            placed.push(at);
        }
        for (p, at) in self.points.iter_mut().zip(placed) {
            if let Some(at) = at {
                p.point = Some(at.map(Length::from_meters));
            }
        }
        // An unlinked point takes no joint (not by its position, not by
        // its name): left out of the rule.
        let ids = point_joints(
            &self
                .nodes
                .iter()
                .map(|n| {
                    (
                        n.id.as_str(),
                        n.point.map(|v| v.si()),
                        n.attachment.as_ref().and_then(toml::Value::as_str),
                    )
                })
                .collect::<Vec<_>>(),
            &self
                .points
                .iter()
                .filter(|p| !p.unlinked)
                .map(|p| (p.label.as_str(), p.place()))
                .collect::<Vec<_>>(),
        );
        let mut ids = ids.into_iter();
        for p in &mut self.points {
            p.joint = if p.unlinked {
                String::new()
            } else {
                ids.next().unwrap_or_default()
            };
        }
        Ok(())
    }

    fn check(&self) -> Result<(), String> {
        ohl_core::files::check_header(
            self.format.as_deref(),
            self.version,
            STRUCTURE_FILE_FORMAT,
            STRUCTURE_FILE_VERSION,
            "structure",
        )?;
        self.check_members()?;
        self.check_connections()?;
        if let Some(d) = &self.default_bolt_minimums {
            d.validate()?;
        }
        let mut seen = std::collections::BTreeSet::new();
        for a in &self.attachments {
            if !seen.insert((a.set, a.phase)) {
                return Err(format!(
                    "duplicate attachment set {} phase {}",
                    a.set, a.phase
                ));
            }
            if a.point[2].si() < self.foot_level() {
                return Err(format!(
                    "attachment set {} phase {} is below ground",
                    a.set, a.phase
                ));
            }
            if let Some(st) = &a.string {
                if a.insulator.is_some() {
                    return Err(format!(
                        "attachment set {} phase {}: give an insulator or a string, not both",
                        a.set, a.phase
                    ));
                }
                if !(st.length.si() > 0.0 && st.length.si() < 50.0) || st.weight.si() < 0.0 {
                    return Err(format!(
                        "attachment set {} phase {}: string length must be between 0 and 50 m, weight ≥ 0",
                        a.set, a.phase
                    ));
                }
            }
        }
        self.check_strings()?;
        self.check_links()?;
        self.check_extensions()?;
        if let Some(w) = &self.wind {
            w.check()?;
        }
        if let Some(c) = &self.capacity {
            c.check()?;
            let mut points = std::collections::BTreeSet::new();
            for a in &c.attachments {
                let label = self.capacity_label(a);
                if self.point_local(&label, None).is_none() {
                    return Err(format!("capacity: {} is not a point of the type", a.name()));
                }
                if !points.insert(label) {
                    return Err(format!("capacity: {} given twice", a.name()));
                }
            }
        }
        Ok(())
    }
}

/// Local → global: rotate by `rotation_deg` (local x direction from east,
/// counter-clockwise) and translate.
pub fn to_global(position: [f64; 3], rotation_deg: f64, local: [f64; 3]) -> [f64; 3] {
    let (s, c) = rotation_deg.to_radians().sin_cos();
    [
        position[0] + c * local[0] - s * local[1],
        position[1] + s * local[0] + c * local[1],
        position[2] + local[2],
    ]
}

/// A line of a structure's stick drawing ([`StructureType::stick_parts`]):
/// the member's id (none: a `body` polyline, the mast or a crossarm) and
/// its points in the structure's axes.
pub type StickPart = (Option<String>, Vec<[f64; 3]>);

/// Global → local (inverse of [`to_global`]).
pub fn to_local(position: [f64; 3], rotation_deg: f64, global: [f64; 3]) -> [f64; 3] {
    let (s, c) = rotation_deg.to_radians().sin_cos();
    let (dx, dy) = (global[0] - position[0], global[1] - position[1]);
    [c * dx + s * dy, -s * dx + c * dy, global[2] - position[2]]
}

impl StructureType {
    /// Attachments of this type placed at `position` with `rotation_deg` and
    /// an optional extension. Wire points come from each attachment's
    /// insulator assembly (missing assembly: the wire is clamped at the
    /// attachment point).
    pub fn place(
        &self,
        position: [f64; 3],
        rotation_deg: f64,
        extension: Option<&str>,
        insulators: &InsulatorLibrary,
    ) -> Result<Vec<PlacedAttachment>, String> {
        let dz = self.lift(extension)?;
        self.attachments
            .iter()
            .map(|a| {
                let local = [a.point[0].si(), a.point[1].si(), a.point[2].si() + dz];
                let assembly = match &a.insulator {
                    None => None,
                    Some(id) => Some(insulators.get(id).ok_or_else(|| {
                        format!("structure type {}: insulator \"{id}\" not in the library", self.id)
                    })?),
                };
                let side_sign = |a: &TypeAttachment| match a.side {
                    Some(Side::Back) => Some(-1.0),
                    Some(Side::Ahead) => Some(1.0),
                    None => None,
                };
                let wire_local = match (assembly, &a.string) {
                    (None, Some(st)) => match side_sign(a) {
                        // Strain string: initial guess along the line (aimed
                        // and solved later, like library strain assemblies).
                        Some(sign) => [local[0], local[1] + sign * st.length.si(), local[2]],
                        None => [local[0], local[1], local[2] - st.length.si()],
                    },
                    (None, None) => local,
                    (Some(i), _) => match i.kind {
                        // A post: its clamp above its base (its drop negative).
                        AssemblyKind::Suspension | AssemblyKind::VString | AssemblyKind::Post => {
                            [local[0], local[1], local[2] - i.vertical_drop()]
                        }
                        AssemblyKind::Strain => {
                            let sign = match a.side {
                                Some(Side::Back) => -1.0,
                                Some(Side::Ahead) => 1.0,
                                None => {
                                    return Err(format!(
                                        "structure type {}: strain attachment set {} phase {} needs a side",
                                        self.id, a.set, a.phase
                                    ));
                                }
                            };
                            // Initial guess along the structure axis; `ohl-line` aims it at the
                            // neighbouring span and the solver lets it find its equilibrium.
                            [local[0], local[1] + sign * i.length.si(), local[2]]
                        }
                    },
                };
                let strain = match (assembly, &a.string) {
                    (Some(i), _) => i.kind == AssemblyKind::Strain,
                    (None, Some(_)) => a.side.is_some(),
                    (None, None) => false,
                };
                let (top_label, bottom_label) = a
                    .string
                    .as_ref()
                    .map_or((String::new(), String::new()), |st| (st.top.clone(), st.bottom.clone()));
                let legs = assembly.and_then(|i| i.half_width).map(|hw| {
                    let hw = hw.si();
                    [-hw, hw].map(|dx| {
                        to_global(position, rotation_deg, [local[0] + dx, local[1], local[2]])
                    })
                });
                Ok(PlacedAttachment {
                    set: a.set,
                    phase: a.phase,
                    label: a.label.clone(),
                    insulator_point: to_global(position, rotation_deg, local),
                    wire_point: to_global(position, rotation_deg, wire_local),
                    insulator: a.insulator.clone(),
                    insulator_weight: match (assembly, &a.string) {
                        (Some(i), _) => i.weight.si(),
                        (None, Some(st)) => st.weight.si(),
                        (None, None) => 0.0,
                    },
                    legs,
                    top_label,
                    bottom_label,
                    strain,
                })
            })
            .collect()
    }
}

/// The set number of a version 1 (set, phase): the set itself for phase 1
/// (the usual case: one wire per set), else `set + 1000 · (phase + 1)` —
/// unique as long as sets stay below 1000, and the same everywhere it is
/// met (structure types, lines, project history).
pub fn set_from_v1(set: u32, phase: u32) -> u32 {
    if phase == 1 {
        set
    } else {
        set + 1000 * (phase + 1)
    }
}

/// The label of a version 1 attachment's point (its string's top label, else
/// `A<set>-<phase>`), as lines read it.
pub fn v1_point_label(a: &TypeAttachment) -> String {
    a.string
        .as_ref()
        .map(|s| s.top.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| format!("A{}-{}", a.set, a.phase))
}

/// A point of a placed structure, in global coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPoint {
    /// Label.
    pub label: String,
    /// What it is, in words.
    pub description: String,
    /// Position.
    pub position: [f64; 3],
}

/// A wire point of a placed structure, in global coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedWire {
    /// Label.
    pub label: String,
    /// What it is, in words.
    pub description: String,
    /// Position in still air.
    pub position: [f64; 3],
    /// Set number.
    pub set: Option<u32>,
    /// A weight hanging at it, N.
    pub weight: f64,
}

/// A string of a placed structure.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedString {
    /// Label.
    pub label: String,
    /// What it is, in words.
    pub description: String,
    /// Top label.
    pub top: String,
    /// Wire point label.
    pub wire: String,
    /// Insulator assembly id.
    pub insulator: Option<String>,
    /// Weight, N.
    pub weight: f64,
    /// Compression it may take, N.
    pub compression: Option<f64>,
    /// Area the wind blows on, m² (0: its insulator's, if any).
    pub wind_area: f64,
    /// Axial stiffness EA, N (its insulator's).
    pub stiffness: Option<f64>,
    /// A strain string.
    pub strain: bool,
    /// Its own limits (not checked by OpenOHL); its insulator's are the
    /// assembly's ([`crate::InsulatorAssembly::limits`]), which a line
    /// takes where the string gives none (`ohl_line::Line::resolve`).
    pub limits: crate::InsulatorLimits,
    /// Its own volumes over its assembly's ([`TypeString::shapes`]).
    pub shapes: Vec<crate::StringShape>,
    /// A post insulator ([`TypeString::post`]; a library post makes it one
    /// on resolve too).
    pub post: bool,
    /// A post on a hinged base ([`TypeString::hinged`]).
    pub hinged: bool,
    /// A post's rated load across it at its top, N (its own; its library
    /// post's is taken on resolve where it gives none).
    pub cantilever_load: Option<f64>,
    /// Its clamp's exit angle from the horizontal, degrees.
    pub exit_angle_deg: Option<f64>,
    /// Its clamp's direction in plan, type's axes, degrees.
    pub exit_direction_deg: Option<f64>,
    /// A hinged post's hinge friction, N·m ([`TypeString::hinge_friction_nm`];
    /// none: frictionless).
    pub hinge_friction_nm: Option<f64>,
    /// What its own ratings are ([`TypeString::ratings`]; none: not
    /// stated).
    pub ratings: Option<crate::RatingKind>,
}

/// The points, strings and wire points of a placed structure (version 2
/// items).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlacedStrings {
    /// Points.
    pub points: Vec<PlacedPoint>,
    /// Strings.
    pub strings: Vec<PlacedString>,
    /// Wire points.
    pub wires: Vec<PlacedWire>,
}

impl StructureType {
    /// Checks the version 2 items: labels unique, tops and wire points
    /// there, a length for strings without an insulator.
    fn check_strings(&self) -> Result<(), String> {
        let mut labels = std::collections::BTreeSet::new();
        for label in self
            .points
            .iter()
            .map(|p| &p.label)
            .chain(self.wires.iter().map(|w| &w.label))
        {
            if label.is_empty() || !labels.insert(label.as_str()) {
                return Err(format!(
                    "point or wire point \"{label}\": empty or given twice"
                ));
            }
        }
        let mut sets = std::collections::BTreeSet::new();
        for w in &self.wires {
            if let Some(set) = w.set
                && !sets.insert(set)
            {
                return Err(format!("two wire points with set {set}"));
            }
        }
        let mut strings = std::collections::BTreeSet::new();
        for st in &self.strings {
            let bad = |m: &str| Err(format!("string {}: {m}", st.label));
            if st.label.is_empty() || !strings.insert(st.label.as_str()) {
                return bad("empty label or given twice");
            }
            if !labels.contains(st.top.as_str()) {
                // A string hangs from an attachment point, never from a
                // joint (decided 2026-11-15).
                if self.nodes.iter().any(|n| n.id == st.top) {
                    return bad(&format!(
                        "its top \"{}\" is a joint: a string hangs from an attachment point, \
                         never from a joint (add a point on joint {} and hang it there)",
                        st.top, st.top
                    ));
                }
                return bad(&format!("no point \"{}\" for its top", st.top));
            }
            if !self.wires.iter().any(|w| w.label == st.wire) {
                return bad(&format!("no wire point \"{}\"", st.wire));
            }
            match (&st.insulator, st.length) {
                (Some(_), Some(_)) => return bad("give an insulator or a length, not both"),
                (None, Some(l)) if !(l.si() > 0.0 && l.si() < 50.0) => {
                    return bad("length must be between 0 and 50 m");
                }
                _ => {}
            }
            if st
                .wind_area
                .is_some_and(|w| w.si().is_nan() || w.si() < 0.0)
            {
                return bad("wind area must be ≥ 0");
            }
            if st.weight.is_some_and(|w| w.si() < 0.0)
                || st
                    .compression
                    .is_some_and(|c| c.si().is_nan() || c.si() < 0.0)
            {
                return bad("weight and compression must be ≥ 0");
            }
            if let Err(m) = st.limits().check() {
                return bad(&m);
            }
            if let Some(m) = self.post_problem(st) {
                return bad(&m);
            }
        }
        Ok(())
    }

    /// Why string `st` cannot be what its post fields say, as a line's
    /// string is refused (`ohl_line::Structure::validate`; none: it can): a
    /// post stands on a point, not on a wire point, and is not a strain
    /// string; a fixed post holds its wire point alone (no other string
    /// ends there or hangs from it); a hinged post needs a brace (another
    /// string to its wire point); its cantilever load > 0; its exit angle
    /// from −90° to 90°; the hinge, the rating and the exit angles are a
    /// post's only. The other strings are this type's (`st` may be one of
    /// them changed: it is compared by label).
    pub fn post_problem(&self, st: &TypeString) -> Option<String> {
        post_problem_among(&self.strings, &self.wires, st)
    }
}

/// [`StructureType::post_problem`] among `strings` and `wires` (an editor's
/// strings as they would be after a change).
pub fn post_problem_among(
    strings: &[TypeString],
    wires: &[TypeWire],
    st: &TypeString,
) -> Option<String> {
    if !st.post {
        return if st.hinged {
            Some("hinged is for a post insulator".into())
        } else if st.cantilever_load.is_some() {
            Some("a cantilever load is for a post insulator".into())
        } else if st.exit_angle.is_some() || st.exit_direction.is_some() {
            Some("an exit angle is for a post insulator's clamp".into())
        } else if st.hinge_friction_nm.is_some() {
            Some("a hinge friction is for a hinged post insulator".into())
        } else {
            None
        };
    }
    if st.strain {
        return Some("a post insulator is not a strain string".into());
    }
    if wires.iter().any(|w| w.label == st.top) {
        return Some(
            "a post insulator stands on a point of the structure, not on a wire point".into(),
        );
    }
    let others = || strings.iter().filter(|o| o.label != st.label);
    if st.hinged {
        if !others().any(|o| o.wire == st.wire) {
            return Some(format!(
                "a hinged post needs a brace: another string to its wire point {}",
                st.wire
            ));
        }
    } else {
        let also: Vec<&str> = others()
            .filter(|o| o.wire == st.wire || o.top == st.wire)
            .map(|o| o.label.as_str())
            .collect();
        if !also.is_empty() {
            return Some(format!(
                "a fixed post insulator holds its wire point {} alone (also: {}; a braced \
                 post is a hinged one)",
                st.wire,
                also.join(", ")
            ));
        }
    }
    if st
        .cantilever_load
        .is_some_and(|c| !(c.si().is_finite() && c.si() > 0.0))
    {
        return Some("the cantilever load must be > 0".into());
    }
    let (angle, direction) = st.exit_deg();
    if angle.is_some_and(|a| !(-90.0..=90.0).contains(&a)) {
        return Some("the exit angle must be from -90 to 90°".into());
    }
    if direction.is_some_and(|d| !d.is_finite()) {
        return Some("the exit direction must be a number".into());
    }
    if let Some(f) = st.hinge_friction_nm {
        if !st.hinged {
            return Some("a hinge friction is for a hinged post insulator".into());
        }
        if !(f.is_finite() && f >= 0.0) {
            return Some("the hinge friction must be ≥ 0 N·m".into());
        }
    }
    None
}

impl StructureType {
    /// The attachment points' links: no point on a joint of kind
    /// `support` (strings hang from attach joints).
    fn check_links(&self) -> Result<(), String> {
        for p in &self.points {
            if let Some(n) = self.nodes.iter().find(|n| n.id == p.joint)
                && n.kind == Some(JointKind::Support)
            {
                return Err(format!(
                    "point {}: joint {} is a support joint (strings hang from attach joints)",
                    p.label, n.id
                ));
            }
        }
        Ok(())
    }

    /// The joints the attachment points see: every `[[node]]`, then the
    /// joints the points make themselves (a point at a position of its
    /// own: [`JointSource::Point`]), in the order of the points.
    pub fn joints(&self) -> Vec<Joint> {
        let linked_ids: std::collections::HashSet<&str> = self
            .points
            .iter()
            .filter(|p| !p.unlinked)
            .map(|p| p.joint.as_str())
            .collect();
        let linked = |id: &str| linked_ids.contains(id);
        let mut out: Vec<Joint> = self
            .nodes
            .iter()
            .map(|n| Joint {
                id: n.id.clone(),
                position: n.point.map(|v| v.si()),
                kind: n.kind.or(if linked(&n.id) || n.attachment.is_some() {
                    Some(JointKind::Attach)
                } else if n.support.is_some() {
                    Some(JointKind::Support)
                } else {
                    None
                }),
                source: JointSource::Node,
            })
            .collect();
        let mut seen: std::collections::HashSet<String> =
            out.iter().map(|j| j.id.clone()).collect();
        for p in self.points.iter().filter(|p| !p.unlinked) {
            if !seen.insert(p.joint.clone()) {
                continue;
            }
            out.push(Joint {
                id: p.joint.clone(),
                position: p.position().map(|v| v.si()),
                kind: Some(JointKind::Attach),
                source: JointSource::Point,
            });
        }
        out
    }

    /// The joint `id` ([`StructureType::joints`]).
    pub fn joint(&self, id: &str) -> Option<Joint> {
        self.joints().into_iter().find(|j| j.id == id)
    }

    /// The joints an attachment point may be linked to: every joint but
    /// those of kind `support` (a joint without a kind becomes an attach
    /// joint when a point is linked to it).
    pub fn linkable_joints(&self) -> Vec<Joint> {
        self.joints()
            .into_iter()
            .filter(|j| j.kind != Some(JointKind::Support))
            .collect()
    }

    /// The attach joints ([`JointKind::Attach`]).
    pub fn attach_joints(&self) -> Vec<Joint> {
        self.joints()
            .into_iter()
            .filter(|j| j.kind == Some(JointKind::Attach))
            .collect()
    }

    /// A joint's position above the feet, raised by the extension as the
    /// points are ([`StructureType::point_local`]).
    pub fn joint_local(&self, id: &str, extension: Option<&str>) -> Option<[f64; 3]> {
        let dz = self.lift(extension).ok()?;
        let p = self.joint(id)?.position;
        Some([p[0], p[1], p[2] + dz])
    }

    /// The offset of attachment point `p` from its joint, local axes, m:
    /// its `offset`; for a point at a position of its own linked to a
    /// node (the node naming it as its `attachment`), the difference of
    /// their positions (zero within [`SAME_JOINT`]); else zero.
    pub fn point_offset(&self, p: &TypePoint) -> [f64; 3] {
        if p.offset.is_some() || !matches!(p.place(), PointPlace::Free(_)) {
            return p.offset_m();
        }
        let Some(n) = self.nodes.iter().find(|n| n.id == p.joint) else {
            return [0.0; 3];
        };
        let (a, b) = (p.position().map(|v| v.si()), n.point.map(|v| v.si()));
        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        if (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= SAME_JOINT {
            [0.0; 3]
        } else {
            d
        }
    }

    /// The link of attachment point `label`: its joint and its offset
    /// ([`StructureType::point_offset`]). None: no such point (a version 1
    /// attachment's point has no joint).
    pub fn point_link(&self, label: &str) -> Option<(&str, [f64; 3])> {
        let p = self.points.iter().find(|p| p.label == label)?;
        if p.unlinked {
            return None;
        }
        Some((p.joint.as_str(), self.point_offset(p)))
    }

    /// The attachment points linked to no joint ([`TypePoint::unlinked`]),
    /// in order: their strings are not attached to the 3D structure.
    pub fn unlinked_points(&self) -> Vec<&str> {
        self.points
            .iter()
            .filter(|p| p.unlinked)
            .map(|p| p.label.as_str())
            .collect()
    }

    /// The warning for the unlinked attachment points that strings hang
    /// from, on a structure with members (decided 2026-11-15: allowed, said;
    /// none: no such point). The strings' loads do not reach the members:
    /// not on the safe side for the 3D check.
    pub fn unlinked_warning(&self) -> Option<String> {
        if self.members.is_empty() && self.model.is_none() {
            return None;
        }
        let hanging: Vec<&str> = self
            .unlinked_points()
            .into_iter()
            .filter(|l| self.strings.iter().any(|s| s.top == *l))
            .collect();
        (!hanging.is_empty()).then(|| unlinked_words(&hanging))
    }

    /// The label a capacity entry refers to (version 1: the attachment's
    /// point label).
    pub fn capacity_label(&self, c: &AttachmentCapacity) -> String {
        if let Some(p) = &c.point {
            return p.clone();
        }
        self.attachments
            .iter()
            .find(|a| Some(a.set) == c.set && Some(a.phase) == c.phase)
            .map(v1_point_label)
            .unwrap_or_else(|| format!("A{}-{}", c.set.unwrap_or(0), c.phase.unwrap_or(0)))
    }

    /// The wire ends of the type placed at `position` with `rotation_deg`
    /// and an optional extension: for each set, its wire point (still air)
    /// and whether it hangs on strain strings only (version 1 attachments
    /// and version 2 wire points together).
    pub fn wire_ends(
        &self,
        position: [f64; 3],
        rotation_deg: f64,
        extension: Option<&str>,
        insulators: &InsulatorLibrary,
    ) -> Result<Vec<(u32, [f64; 3], bool)>, String> {
        let mut out: Vec<(u32, [f64; 3], bool)> = self
            .place(position, rotation_deg, extension, insulators)?
            .into_iter()
            .map(|a| (set_from_v1(a.set, a.phase), a.wire_point, a.strain))
            .collect();
        let placed = self.place_strings(position, rotation_deg, extension, insulators)?;
        for w in &placed.wires {
            let Some(set) = w.set else { continue };
            let on: Vec<&PlacedString> = placed
                .strings
                .iter()
                .filter(|x| x.wire == w.label)
                .collect();
            out.push((
                set,
                w.position,
                !on.is_empty() && on.iter().all(|x| x.strain),
            ));
        }
        Ok(out)
    }

    /// The sets of the type's wire points (version 1 attachments: their
    /// [`set_from_v1`]), in order.
    pub fn sets(&self) -> Vec<u32> {
        let mut sets: Vec<u32> = self
            .attachments
            .iter()
            .map(|a| set_from_v1(a.set, a.phase))
            .chain(self.wires.iter().filter_map(|w| w.set))
            .collect();
        sets.sort_unstable();
        sets.dedup();
        sets
    }

    /// The allowable loads at the point labelled `label` (Method 2).
    pub fn capacity_at(&self, label: &str) -> Option<&AttachmentCapacity> {
        self.capacity
            .as_ref()?
            .attachments
            .iter()
            .find(|c| self.capacity_label(c) == label)
    }

    /// A point's position above the feet (a version 2 point, or a version
    /// 1 attachment's point, by [`v1_point_label`]), raised by the
    /// extension.
    pub fn point_local(&self, label: &str, extension: Option<&str>) -> Option<[f64; 3]> {
        let dz = self.lift(extension).ok()?;
        self.points
            .iter()
            .find(|p| p.label == label)
            .map(TypePoint::position)
            .or_else(|| {
                self.attachments
                    .iter()
                    .find(|a| v1_point_label(a) == label)
                    .map(|a| a.point)
            })
            .map(|p| [p[0].si(), p[1].si(), p[2].si() + dz])
    }

    /// The version 2 points, strings and wire points placed at `position`
    /// with `rotation_deg` and an optional extension. A wire point without
    /// a position hangs below its one string (a strain string with a side:
    /// along the line), or below the middle of its strings' tops where
    /// their lengths meet.
    pub fn place_strings(
        &self,
        position: [f64; 3],
        rotation_deg: f64,
        extension: Option<&str>,
        insulators: &InsulatorLibrary,
    ) -> Result<PlacedStrings, String> {
        let dz = self.lift(extension)?;
        let err = |m: String| format!("structure type {}: {m}", self.id);
        let lift = |p: &[Length; 3]| [p[0].si(), p[1].si(), p[2].si() + dz];
        let mut local: std::collections::BTreeMap<&str, [f64; 3]> = self
            .points
            .iter()
            .map(|p| (p.label.as_str(), lift(&p.position())))
            .chain(
                self.wires
                    .iter()
                    .filter_map(|w| Some((w.label.as_str(), lift(w.point.as_ref()?)))),
            )
            .collect();
        let assembly = |st: &TypeString| -> Result<Option<&crate::InsulatorAssembly>, String> {
            match &st.insulator {
                None => Ok(None),
                Some(id) => insulators
                    .get(id)
                    .map(Some)
                    .ok_or_else(|| err(format!("insulator \"{id}\" not in the library"))),
            }
        };
        // Wire points without a position, from the tops placed: each pass
        // places those whose strings' tops are all placed.
        for _ in 0..=self.wires.len() {
            let mut progress = false;
            for w in &self.wires {
                if local.contains_key(w.label.as_str()) {
                    continue;
                }
                let on: Vec<&TypeString> =
                    self.strings.iter().filter(|s| s.wire == w.label).collect();
                if on.is_empty() {
                    return Err(err(format!(
                        "wire point {}: no position and no string",
                        w.label
                    )));
                }
                let Some(tops) = on
                    .iter()
                    .map(|s| local.get(s.top.as_str()).copied())
                    .collect::<Option<Vec<_>>>()
                else {
                    continue;
                };
                let lengths = on
                    .iter()
                    .map(|s| {
                        Ok(match (assembly(s)?, s.length) {
                            (Some(a), _) => a.length.si(),
                            (None, Some(l)) => l.si(),
                            (None, None) => {
                                return Err(err(format!("string {}: no length", s.label)));
                            }
                        })
                    })
                    .collect::<Result<Vec<f64>, String>>()?;
                // One string: at its length in its direction; two or more
                // from other tops (a V): where the first two's lengths meet,
                // the point nearest where the first one's direction points.
                let far = (1..tops.len()).find(|&k| {
                    (0..3)
                        .map(|c| (tops[k][c] - tops[0][c]).powi(2))
                        .sum::<f64>()
                        > 1e-12
                });
                let at = match far {
                    None => {
                        let (angle, direction) = on[0].angles();
                        let d = local_direction(angle, direction);
                        [0, 1, 2].map(|k| tops[0][k] + lengths[0] * d[k])
                    }
                    Some(k) => {
                        let (angle, direction) = on[0].angles();
                        let d = local_direction(angle, direction);
                        let toward = [0, 1, 2].map(|c| tops[0][c] + lengths[0] * d[c]);
                        v_meeting(tops[0], lengths[0], tops[k], lengths[k], toward).ok_or_else(|| {
                            err(format!(
                                "wire point {}: its strings cannot meet (too short, or too long)",
                                w.label
                            ))
                        })?
                    }
                };
                local.insert(w.label.as_str(), at);
                progress = true;
            }
            if !progress {
                break;
            }
        }
        if let Some(w) = self
            .wires
            .iter()
            .find(|w| !local.contains_key(w.label.as_str()))
        {
            return Err(err(format!(
                "wire point {}: its strings hang from points without a position",
                w.label
            )));
        }
        let global = |label: &str| to_global(position, rotation_deg, local[label]);
        // A V-string assembly's weight is shared by its legs.
        let legs = |wire: &str| {
            self.strings
                .iter()
                .filter(|s| s.wire == wire)
                .count()
                .max(1)
        };
        Ok(PlacedStrings {
            points: self
                .points
                .iter()
                .map(|p| PlacedPoint {
                    description: p.description.clone(),
                    label: p.label.clone(),
                    position: global(&p.label),
                })
                .collect(),
            wires: self
                .wires
                .iter()
                .map(|w| PlacedWire {
                    description: w.description.clone(),
                    label: w.label.clone(),
                    position: global(&w.label),
                    set: w.set,
                    weight: w.weight.map_or(0.0, |f| f.si()),
                })
                .collect(),
            strings: self
                .strings
                .iter()
                .map(|s| {
                    let a = assembly(s)?;
                    let share = match a {
                        Some(a) if a.kind == AssemblyKind::VString => 1.0 / legs(&s.wire) as f64,
                        _ => 1.0,
                    };
                    Ok(PlacedString {
                        description: s.description.clone(),
                        label: s.label.clone(),
                        top: s.top.clone(),
                        wire: s.wire.clone(),
                        insulator: s.insulator.clone(),
                        weight: match (a, s.weight) {
                            (_, Some(w)) => w.si(),
                            (Some(a), None) => a.weight.si() * share,
                            (None, None) => 0.0,
                        },
                        stiffness: a.map(|a| a.axial_stiffness.si()),
                        compression: s.compression.map(|c| c.si()),
                        wind_area: s.wind_area.map_or(0.0, |w| w.si()),
                        strain: s.strain || a.is_some_and(|a| a.kind == AssemblyKind::Strain),
                        limits: s.limits(),
                        shapes: s.shapes.clone(),
                        post: s.post,
                        hinged: s.post && s.hinged,
                        cantilever_load: s.cantilever_load.map(|f| f.si()),
                        exit_angle_deg: s.exit_deg().0,
                        exit_direction_deg: s.exit_deg().1,
                        hinge_friction_nm: s.hinge_friction_nm.filter(|_| s.post && s.hinged),
                        ratings: s.ratings,
                    })
                })
                .collect::<Result<_, String>>()?,
        })
    }

    /// How much of the structure the file describes, from what it holds:
    /// a full design when every member has a section and a joint is
    /// supported (or a separate `model` is named), the pylon's sticks when
    /// it has members or `[[body]]` polylines that make a 3D object (not
    /// all in one plane, [`StructureType::body_is_3d`]), else a stick
    /// figure.
    ///
    /// A pole gives its own level ([`StructureType::pole_detail`]): a
    /// named `.ohlp` file or a `[pole]` with everything the pole check
    /// needs a full design, a `[pole]` outline (diameters at two heights)
    /// the outline; the higher of the two counts.
    ///
    /// Level 4 (joint details) also needs every bolt chosen: while the
    /// automatic joint layout's record lists provisional bolts
    /// ([`StructureType::provisional_bolts`]; decided 2026-11-18) the
    /// structure is level 3, everywhere its level is read.
    pub fn detail(&self) -> Detail {
        let pole = self.pole_detail().unwrap_or(Detail::Stick);
        let body = if self.model.is_some() || self.missing_for_design().is_empty() {
            // Level 4: the members' own design with every end's joint
            // detail and no provisional bolt; a pole or a separate model
            // stays at 3.
            if self.model.is_none()
                && self.pole.is_none()
                && !self.connections.is_empty()
                && self.ends_without_joint_details().is_empty()
                && self.provisional_bolts().is_empty()
            {
                Detail::Joints
            } else {
                Detail::Design
            }
        } else if !self.members.is_empty() || self.body_is_3d() {
            Detail::Outline
        } else {
            Detail::Stick
        };
        body.max(pole)
    }

    /// The member ends (member, joint) whose bolts are provisional: the
    /// automatic joint layout gave them (a class's preset or the bolt
    /// picked) and nobody chose them yet — its record's `provisional` list
    /// (`[[generator]] kind = "joint_layout"`, [`JOINT_LAYOUT_RECORD`];
    /// the rest of the record is the structure application's). Any such
    /// end keeps the structure at level 3 (decided 2026-11-18): the joint
    /// details are not taken in a calculation.
    pub fn provisional_bolts(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .generators
            .iter()
            .filter(|g| g.get("kind").and_then(toml::Value::as_str) == Some(JOINT_LAYOUT_RECORD))
            .filter_map(|g| g.get("provisional")?.as_array())
            .flatten()
            .filter_map(|row| match row.as_array()?.as_slice() {
                [m, j] => Some((m.as_str()?.to_owned(), j.as_str()?.to_owned())),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Why a structure that would be level 4 is level 3 (none: it is not
    /// held back): provisional bolts, in words for wherever the level is
    /// shown.
    pub fn level_note(&self) -> Option<String> {
        let n = self.provisional_bolts().len();
        let otherwise_4 = self.model.is_none()
            && self.pole.is_none()
            && !self.connections.is_empty()
            && self.missing_for_design().is_empty()
            && self.ends_without_joint_details().is_empty();
        (n > 0 && otherwise_4).then(|| {
            format!(
                "level 3, not 4: {n} member end(s) with provisional bolts (the joint layout's, \
                 not chosen yet) — level 4 once none is"
            )
        })
    }

    /// The level of the pole (none: no pole): a `.ohlp` file named, or a
    /// `[pole]` the pole check can read, a full design; a `[pole]` outline
    /// in 3D (diameters at two heights at least) the outline; else a
    /// stick figure.
    pub fn pole_detail(&self) -> Option<Detail> {
        Some(match self.pole.as_ref()? {
            PoleRef::File(_) => Detail::Design,
            PoleRef::Inline(p) if p.missing_for_design().is_empty() => Detail::Design,
            PoleRef::Inline(p) if p.is_3d() => Detail::Outline,
            PoleRef::Inline(_) => Detail::Stick,
        })
    }

    /// The members are a full design (every member with a section, a
    /// supported joint, the extensions' bodies too): the structure's own
    /// finite-element model can be built.
    pub fn members_designed(&self) -> bool {
        self.missing_for_design().is_empty()
    }

    /// Whether the `[[body]]` polylines describe a 3D object: their
    /// vertices, all together, are not in one plane (within 1 mm, or a
    /// millionth of the body's size when that is more). A face drawn in a
    /// plane stays a stick figure.
    pub fn body_is_3d(&self) -> bool {
        let points: Vec<[f64; 3]> = self
            .body
            .iter()
            .flat_map(|o| o.points.iter().map(|p| p.map(|v| v.si())))
            .collect();
        let Some(&first) = points.first() else {
            return false;
        };
        let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let farthest = |f: &dyn Fn([f64; 3]) -> f64| {
            points
                .iter()
                .map(|p| (f(*p), *p))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((0.0, first))
        };
        // Three points far apart span the plane, if there is one.
        let (size2, a) = farthest(&|p| dot(sub(p, first), sub(p, first)));
        let tol = 1e-3_f64.max(1e-6 * size2.sqrt());
        let axis = sub(a, first);
        let (area, b) = farthest(&|p| {
            let c = cross(axis, sub(p, first));
            dot(c, c)
        });
        let length = size2.sqrt();
        if length <= tol || area.sqrt() / length <= tol {
            // One point, or all on one line.
            return false;
        }
        let n = cross(axis, sub(b, first));
        let n_len = dot(n, n).sqrt();
        points
            .iter()
            .any(|p| (dot(sub(*p, first), n) / n_len).abs() > tol)
    }

    /// What the members still lack for a full design (empty: nothing).
    pub fn missing_for_design(&self) -> Vec<String> {
        if self.members.is_empty() {
            return vec!["no members".into()];
        }
        let mut out = Vec::new();
        let bare = self.members.iter().filter(|m| m.section.is_none()).count();
        if bare > 0 {
            out.push(format!("{bare} member(s) without a section"));
        }
        if !self.nodes.iter().any(|n| n.support.is_some()) {
            out.push("no supported joint".into());
        }
        // Every attachment point's load reaches the members (2026-10-21):
        // one on a joint of its own is on none.
        let joints = self.joints();
        for p in &self.points {
            if joints
                .iter()
                .any(|j| j.id == p.joint && j.source == JointSource::Point)
            {
                out.push(format!(
                    "attachment point {} on no joint of the members (an attach joint on no \
                     member)",
                    p.label
                ));
            }
        }
        for n in &self.nodes {
            if n.kind == Some(JointKind::Support) && n.support.is_none() {
                out.push(format!("support joint {} without a support", n.id));
            }
        }
        // Every extension body gets its parameters too (decision 16).
        for e in self.extensions.iter().filter(|e| e.has_body()) {
            let bare = e.members.iter().filter(|m| m.section.is_none()).count();
            if bare > 0 {
                out.push(format!(
                    "extension {}: {bare} member(s) without a section",
                    e.name
                ));
            }
            if !e.nodes.iter().any(|n| n.support.is_some()) {
                out.push(format!("extension {}: no supported joint", e.name));
            }
        }
        out
    }

    /// Joints, members and the points on them: ids unique, members between
    /// two different joints. A section id may be in the section library
    /// (not read here): the structure model resolves it.
    /// Points written along a member (`member`, `at`: files written
    /// before 2026-10-21) put on a joint inserted on the member, the
    /// member split there into continuous pieces ([`crate::on_members`]).
    /// A point giving `member` or `at` with a `point` or a `node`, or one
    /// without the other, is refused.
    fn insert_joints_on_members(&mut self) -> Result<(), String> {
        let mut along = Vec::new();
        for p in &self.points {
            match (&p.member, p.at) {
                (None, None) => {}
                (Some(m), Some(at)) if p.point.is_none() && p.node.is_none() => {
                    along.push((p.label.clone(), m.clone(), at));
                }
                _ => {
                    return Err(format!(
                        "point {}: give its point or a node (one of them; a point along a \
                         member gives member and at)",
                        p.label
                    ));
                }
            }
        }
        if along.is_empty() {
            return Ok(());
        }
        let joints: Vec<(String, [f64; 3])> = self
            .nodes
            .iter()
            .map(|n| (n.id.clone(), n.point.map(|v| v.si())))
            .collect();
        let plan = crate::on_members::plan(
            &joints
                .iter()
                .map(|(id, p)| (id.as_str(), *p))
                .collect::<Vec<_>>(),
            &self
                .members
                .iter()
                .map(|m| crate::on_members::MemberRow {
                    id: &m.id,
                    nodes: [&m.nodes[0], &m.nodes[1]],
                    k: m.k,
                    has_lk: m.lk.is_some(),
                })
                .collect::<Vec<_>>(),
            &along
                .iter()
                .map(|(l, m, at)| (l.as_str(), m.as_str(), *at))
                .collect::<Vec<_>>(),
        )?;
        for j in &plan.joints {
            self.nodes.push(TypeNode {
                id: j.id.clone(),
                point: j.position.map(Length::from_meters),
                support: None,
                spring: None,
                attachment: None,
                kind: Some(JointKind::Attach),
                made_by: None,
                reviewed: None,
            });
        }
        let mut more = Vec::new();
        for s in &plan.splits {
            let Some(m) = self.members.iter_mut().find(|m| m.id == s.member) else {
                continue;
            };
            if let Some(lk) = s.lk {
                m.lk = Some(crate::on_members::lk_value(lk));
            }
            for (k, piece) in s.pieces.iter().enumerate() {
                if k == 0 {
                    m.nodes = piece.nodes.clone();
                } else {
                    more.push(TypeMember {
                        id: piece.id.clone(),
                        nodes: piece.nodes.clone(),
                        ..m.clone()
                    });
                }
            }
        }
        self.members.extend(more);
        for p in &mut self.points {
            if let Some((_, j)) = plan.points.iter().find(|(l, _)| *l == p.label) {
                p.node = Some(j.clone());
                p.member = None;
                p.at = None;
            }
        }
        Ok(())
    }

    fn check_members(&self) -> Result<(), String> {
        let mut joints = std::collections::BTreeSet::new();
        for n in &self.nodes {
            if n.id.is_empty() || !joints.insert(n.id.as_str()) {
                return Err(format!("joint \"{}\": empty or given twice", n.id));
            }
        }
        let mut members = std::collections::BTreeSet::new();
        for m in &self.members {
            let bad = |x: String| Err(format!("member {}: {x}", m.id));
            if m.id.is_empty() || !members.insert(m.id.as_str()) {
                return bad("empty id or given twice".into());
            }
            for n in &m.nodes {
                if !joints.contains(n.as_str()) {
                    return bad(format!("no joint \"{n}\""));
                }
            }
            if m.nodes[0] == m.nodes[1] {
                return bad("both ends at the same joint".into());
            }
            if let Some(g) = &m.bolt_grade
                && self.bolt_grade(g).is_none()
            {
                return bad(format!(
                    "bolt_grade \"{g}\" is no [[bolt_grade]] of the file"
                ));
            }
        }
        let mut grades = std::collections::BTreeSet::new();
        for g in &self.bolt_grades {
            g.validate()?;
            if !grades.insert(g.grade.trim()) {
                return Err(format!("bolt_grade {}: given twice", g.grade));
            }
        }
        Ok(())
    }

    /// The `[[bolt_grade]]` named `grade`.
    pub fn bolt_grade(&self, grade: &str) -> Option<&crate::bolts::BoltGrade> {
        self.bolt_grades
            .iter()
            .find(|g| g.grade.trim() == grade.trim())
    }

    /// The bolt grade member `id`'s bolts take (none: not set).
    pub fn member_bolt_grade(&self, id: &str) -> Option<&crate::bolts::BoltGrade> {
        let m = self.members.iter().find(|m| m.id == id)?;
        self.bolt_grade(m.bolt_grade.as_deref()?)
    }

    /// The level of the feet in local z ([`StructureType::foot`], default
    /// 0).
    pub fn foot_level(&self) -> f64 {
        self.foot.map_or(0.0, |f| f.si())
    }

    /// How far a placed point rises above its local z: the extension's
    /// `dz` less the level of the feet, so the feet stand on the ground.
    pub fn lift(&self, extension: Option<&str>) -> Result<f64, String> {
        let dz = match extension {
            None => 0.0,
            Some(name) => self
                .extensions
                .iter()
                .find(|e| e.name == name)
                .map(|e| e.dz.si())
                .ok_or_else(|| format!("structure type {}: no extension \"{name}\"", self.id))?,
        };
        Ok(dz - self.foot_level())
    }

    /// The stick drawing above the feet: the members and the `body`
    /// polylines (points above the feet raised by the extension), or a
    /// mast from the centre point to the top and a crossarm from the mast
    /// to every attachment point.
    ///
    /// With an extension that has a body, the members include its piece
    /// and the whole rises by its `dz` (the piece stands on the ground);
    /// leg extensions lower their joints ([`StructureType::extended`]; an
    /// extension that does not resolve is drawn without its body).
    pub fn stick(&self, extension: Option<&str>) -> Result<Vec<Vec<[f64; 3]>>, String> {
        Ok(self
            .stick_parts(extension)?
            .into_iter()
            .map(|(_, l)| l)
            .collect())
    }

    /// [`StructureType::stick`] with each line's member id (none: a `body`
    /// polyline, the mast or a crossarm), in the same order: what the line
    /// application and the drawings draw a member with.
    pub fn stick_parts(&self, extension: Option<&str>) -> Result<Vec<StickPart>, String> {
        let dz = self.lift(extension)?;
        if !self.body.is_empty() || !self.members.is_empty() {
            let foot = self.foot_level();
            let with = extension
                .and_then(|n| self.extension(n))
                .filter(|e| e.changes_model());
            let whole = with.is_some_and(|e| e.has_body());
            let extended = with
                .and_then(|e| self.extended(Some(&e.name)).ok())
                .unwrap_or_else(|| self.extended(None).expect("no extension"));
            let up = |p: &[Length; 3]| {
                let z = p[2].si();
                [
                    p[0].si(),
                    p[1].si(),
                    if z > foot || whole { z + dz } else { z - foot },
                ]
            };
            let joint = |id: &str| {
                extended
                    .nodes
                    .iter()
                    .find(|n| n.id == id)
                    .map(|n| up(&n.point))
            };
            return Ok(extended
                .members
                .iter()
                .filter_map(|m| {
                    Some((
                        Some(m.id.clone()),
                        vec![joint(&m.nodes[0])?, joint(&m.nodes[1])?],
                    ))
                })
                .chain(
                    self.body
                        .iter()
                        .map(|o| (None, o.points.iter().map(up).collect())),
                )
                .collect());
        }
        let points: Vec<[f64; 3]> = self
            .attachments
            .iter()
            .map(|a| a.point)
            .chain(self.points.iter().map(TypePoint::position))
            .map(|p| [p[0].si(), p[1].si(), p[2].si() + dz])
            .collect();
        let highest = points.iter().map(|p| p[2]).fold(0.0, f64::max);
        let top = self.height.map_or(highest, |h| (h.si() + dz).max(highest));
        let mut lines = vec![(None, vec![[0.0, 0.0, 0.0], [0.0, 0.0, top]])];
        for p in points {
            let arm = (None, vec![[0.0, 0.0, p[2]], p]);
            if p[0].hypot(p[1]) > 1e-9 && !lines.contains(&arm) {
                lines.push(arm);
            }
        }
        Ok(lines)
    }

    /// The stick drawing placed at `position` with `rotation_deg`.
    pub fn place_stick(
        &self,
        position: [f64; 3],
        rotation_deg: f64,
        extension: Option<&str>,
    ) -> Result<Vec<Vec<[f64; 3]>>, String> {
        Ok(self
            .stick(extension)?
            .into_iter()
            .map(|l| {
                l.into_iter()
                    .map(|p| to_global(position, rotation_deg, p))
                    .collect()
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insulators::InsulatorAssembly;
    use std::path::Path;

    /// Allowable spans by line angle on the safe side, with an invented
    /// structure whose members' forces are linear in the loads: two
    /// members, each keeping \\( q W + 2 T s \le F \\) (wind q per metre of
    /// wind span W, the wires' pull 2T at s = sin(θ/2)), so the true
    /// largest wind span is \\( \min_i (F_i - 2T_i s)/q_i \\); the uplift
    /// limit \\( \max_i (a_i + b_i s) \\). The type's table gives them at
    /// 0°, 30° and 60°; in between the interpolated limits never allow
    /// more than the true ones, and linear in θ they would.
    #[test]
    fn allowable_spans_interpolate_on_the_safe_side() {
        // (F, 2T, q) of the two members, N and N/m (invented).
        let members = [(60_000.0, 100_000.0, 100.0), (45_000.0, 20_000.0, 90.0)];
        let wind = |s: f64| {
            members
                .iter()
                .map(|(f, t2, q)| (f - t2 * s) / q)
                .fold(f64::INFINITY, f64::min)
        };
        let uplift = |s: f64| (-80.0 + 150.0 * s).max(-40.0 + 60.0 * s);
        let half = |deg: f64| (deg.to_radians() / 2.0).sin();
        let row = |deg: f64| SpanLimit {
            angle: Some(ohl_core::units::Angle::from_degrees(deg)),
            wind_span: Length::from_si(wind(half(deg))),
            weight_span: Length::from_si(800.0),
            min_weight_span: Some(Length::from_si(uplift(half(deg)))),
        };
        let c = Capacity {
            spans: [0.0, 30.0, 60.0].map(row).to_vec(),
            attachments: Vec::new(),
        };
        // By hand at 45°: the first member governs 30°–60° (the second
        // below about 14.8°): W = 600 − 1000 s, so exact in s:
        // 600 − 1000 sin 22.5° = 217.317 m; linear in θ it would be
        // (341.181 + 100)/2 = 220.590 m — too much.
        let at45 = c.spans_at(45.0).unwrap();
        assert!((at45.wind_span - (600.0 - 1000.0 * half(45.0))).abs() < 1e-9);
        assert!((at45.wind_span - 217.317).abs() < 1e-3);
        let linear_theta = (wind(half(30.0)) + wind(half(60.0))) / 2.0;
        assert!((linear_theta - 220.590).abs() < 1e-3);
        for k in 0..=600 {
            let deg = k as f64 / 10.0;
            let a = c.spans_at(deg).unwrap();
            let s = half(deg);
            assert!(a.wind_span <= wind(s) + 1e-9, "{deg}°: {a:?}");
            assert!(
                a.min_weight_span.unwrap() >= uplift(s) - 1e-9,
                "{deg}°: {a:?}"
            );
        }
        assert!(c.spans_at(60.5).is_none());
    }

    fn insulators() -> InsulatorLibrary {
        let mut lib = InsulatorLibrary::default();
        for text in [
            "id = \"I5\"\nname = \"I\"\nkind = \"suspension\"\nlength = \"5 m\"\nweight = \"1 kN\"",
            "id = \"S6\"\nname = \"S\"\nkind = \"strain\"\nlength = \"6 m\"\nweight = \"2 kN\"",
            "id = \"V5\"\nname = \"V\"\nkind = \"v_string\"\nlength = \"5 m\"\nhalf_width = \"3 m\"",
        ] {
            lib.insert(
                Path::new("t.ohli"),
                InsulatorAssembly::parse(Path::new("t.ohli"), text).unwrap(),
            )
            .unwrap();
        }
        lib
    }

    fn tower() -> StructureType {
        StructureType::parse(
            Path::new("t.ohls"),
            r#"
            id = "T"
            name = "test"
            kind = "lattice"
            [[attachment]]
            set = 1
            phase = 1
            point = ["-10 m", "0 m", "40 m"]
            insulator = "I5"
            [[attachment]]
            set = 2
            phase = 1
            point = ["10 m", "1 m", "40 m"]
            insulator = "S6"
            side = "ahead"
            [[extension]]
            name = "+3"
            dz = "3 m"
            "#,
        )
        .unwrap()
    }

    #[test]
    fn detail_levels() {
        let parse = |body: &str| {
            let text = format!("id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n{body}");
            StructureType::parse(Path::new("t.ohls"), &text).map(|t| t.detail())
        };
        assert_eq!(parse("").unwrap(), Detail::Stick);
        // A level stated by an older file is read, but the content decides.
        assert_eq!(parse("detail = 3\n").unwrap(), Detail::Stick);
        // Body polylines: level 2 only when they make a 3D object; a line
        // or a face in one plane (a skew one too) stays level 1.
        let body = |polylines: &[&str]| {
            polylines
                .iter()
                .map(|p| format!("[[body]]\npoints = [{p}]\n"))
                .collect::<String>()
        };
        let mast = "[\"0 m\", \"0 m\", \"0 m\"], [\"0 m\", \"0 m\", \"30 m\"]";
        assert_eq!(parse(&body(&[mast])).unwrap(), Detail::Stick);
        let face = "[\"-4 m\", \"0 m\", \"0 m\"], [\"0 m\", \"0 m\", \"30 m\"], [\"4 m\", \"0 m\", \"0 m\"]";
        let arm = "[\"-6 m\", \"0 m\", \"20 m\"], [\"6 m\", \"0.0005 m\", \"20 m\"]";
        assert_eq!(parse(&body(&[face, arm])).unwrap(), Detail::Stick);
        let skew =
            "[\"0 m\", \"0 m\", \"0 m\"], [\"3 m\", \"3 m\", \"0 m\"], [\"3 m\", \"3 m\", \"9 m\"]";
        assert_eq!(parse(&body(&[skew])).unwrap(), Detail::Stick);
        let side = "[\"0 m\", \"-4 m\", \"0 m\"], [\"0 m\", \"0 m\", \"30 m\"], [\"0 m\", \"4 m\", \"0 m\"]";
        assert_eq!(parse(&body(&[face, side])).unwrap(), Detail::Outline);
        let off = "[\"-6 m\", \"0 m\", \"20 m\"], [\"6 m\", \"0.01 m\", \"20 m\"]";
        assert_eq!(parse(&body(&[face, off])).unwrap(), Detail::Outline);
        assert_eq!(parse("model = \"t.ohlfe\"\n").unwrap(), Detail::Design);
        // Joints and members: sticks; with sections and a support: a design.
        let joints = "[[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n\
                      [[node]]\nid = \"T\"\npoint = [\"0 m\", \"0 m\", \"30 m\"]\n";
        let member = "[[member]]\nid = \"M\"\nnodes = [\"B\", \"T\"]\n";
        assert_eq!(
            parse(&format!("{joints}{member}")).unwrap(),
            Detail::Outline
        );
        let section = "[[section]]\nid = \"L\"\nmaterial = \"steel\"\narea = \"10 cm2\"\n";
        let unsupported = format!("{joints}{section}{member}section = \"L\"\n");
        let t = StructureType::parse(
            Path::new("t.ohls"),
            &format!("id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n{unsupported}"),
        )
        .unwrap();
        assert_eq!(t.detail(), Detail::Outline);
        assert_eq!(
            t.missing_for_design(),
            vec!["no supported joint".to_string()]
        );
        let design = unsupported.replacen(
            "point = [\"0 m\", \"0 m\", \"0 m\"]\n",
            "point = [\"0 m\", \"0 m\", \"0 m\"]\nsupport = \"fixed\"\n",
            1,
        );
        assert_eq!(parse(&design).unwrap(), Detail::Design);
        // Members are drawn as sticks.
        assert_eq!(
            t.stick(None).unwrap(),
            vec![vec![[0.0; 3], [0.0, 0.0, 30.0]]]
        );
        // Unknown joint, a member on one joint: refused. A section not in
        // the file may be in the section library.
        for bad in [
            "[[member]]\nid = \"M\"\nnodes = [\"B\", \"X\"]\n",
            "[[member]]\nid = \"M\"\nnodes = [\"B\", \"B\"]\n",
        ] {
            assert!(parse(&format!("{joints}{bad}")).is_err(), "{bad}");
        }
        let library = "[[member]]\nid = \"M\"\nnodes = [\"B\", \"T\"]\nsection = \"Q\"\n";
        assert!(parse(&format!("{joints}{library}")).is_ok());
        assert_eq!(Detail::Outline.level(), 2);
    }

    /// Version 3: member groups, what a generator made, symmetry and the
    /// generators' inputs (kept for the structure application); older
    /// versions read, a newer one refused.
    #[test]
    fn version_3_groups_generators_and_symmetry() {
        let text = |version: u32| {
            format!(
                "format = \"ohl-structure\"\nversion = {version}\n\
                 id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n\
                 [[symmetry]]\nmirror = \"xy\"\n\
                 [[generator]]\nid = \"body\"\nkind = \"panels\"\n\
                 [[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\nmade_by = \"body\"\n\
                 [[node]]\nid = \"T\"\npoint = [\"0 m\", \"0 m\", \"30 m\"]\n\
                 [[member]]\nid = \"M\"\nnodes = [\"B\", \"T\"]\ngroup = \"body-leg\"\nmade_by = \"body\"\n"
            )
        };
        let t = StructureType::parse(Path::new("t.ohls"), &text(3)).unwrap();
        assert_eq!(t.members[0].group.as_deref(), Some("body-leg"));
        assert_eq!(t.members[0].made_by.as_deref(), Some("body"));
        assert_eq!(t.nodes[0].made_by.as_deref(), Some("body"));
        assert_eq!((t.symmetry.len(), t.generators.len()), (1, 1));
        assert_eq!(t.detail(), Detail::Outline);
        for older in [1, 2, 5, 6, STRUCTURE_FILE_VERSION] {
            assert!(StructureType::parse(Path::new("t.ohls"), &text(older)).is_ok());
        }
        let newer = StructureType::parse(Path::new("t.ohls"), &text(STRUCTURE_FILE_VERSION + 1))
            .unwrap_err();
        assert!(newer.message.contains("newer"), "{}", newer.message);
    }

    /// A joint's review tick (version 29, O44 L31): read as given, passed
    /// through; none in a file without it (every older file).
    #[test]
    fn a_joints_review_tick_is_read_and_older_files_have_none() {
        let text = |extra: &str| {
            format!(
                "format = \"ohl-structure\"\nversion = {REVIEWED_VERSION}\nid = \"t\"\nname = \"t\"\nkind = \"lattice\"\n\
                 [[node]]\nid = \"B\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n{extra}"
            )
        };
        let t = StructureType::parse(Path::new("t.ohls"), &text("reviewed = \"0a1b\"\n")).unwrap();
        assert_eq!(t.nodes[0].reviewed.as_deref(), Some("0a1b"));
        let t = StructureType::parse(Path::new("t.ohls"), &text("")).unwrap();
        assert_eq!(t.nodes[0].reviewed, None);
        // A typo is refused, naming it.
        let e = StructureType::parse(Path::new("t.ohls"), &text("reviewd = \"x\"\n")).unwrap_err();
        assert!(e.message.contains("reviewd"), "{}", e.message);
        const { assert!(REVIEWED_VERSION <= STRUCTURE_FILE_VERSION) };
    }

    /// A string's limits (version 4, not checked by OpenOHL): read with
    /// units, absent staying absent; placed with its own only (its
    /// insulator's are the assembly's); bad values refused.
    #[test]
    fn version_4_string_limits() {
        let text = "format = \"ohl-structure\"\nversion = 4\nid = \"T\"\nname = \"t\"\n\
            kind = \"lattice\"\n\
            [[point]]\nlabel = \"A\"\npoint = [\"-6 m\", \"0 m\", \"30 m\"]\n\
            [[point]]\nlabel = \"B\"\npoint = [\"6 m\", \"0 m\", \"30 m\"]\n\
            [[wire]]\nlabel = \"W1\"\nset = 1\n\
            [[wire]]\nlabel = \"W2\"\nset = 2\n\
            [[string]]\nlabel = \"S1\"\ntop = \"A\"\nwire = \"W1\"\ninsulator = \"I5\"\n\
            max_load = \"120 kN\"\nmax_swing_across = \"40 deg\"\n\
            [[string]]\nlabel = \"S2\"\ntop = \"B\"\nwire = \"W2\"\nlength = \"3 m\"\n";
        let t = StructureType::parse(Path::new("t.ohls"), text).unwrap();
        let l = t.strings[0].limits();
        assert_eq!(l.max_load, Some(120_000.0));
        assert!((l.max_swing_across_deg.unwrap() - 40.0).abs() < 1e-9);
        assert_eq!((l.max_swing_deg, l.max_swing_along_deg), (None, None));
        assert!(t.strings[1].limits().is_empty());
        let placed = t.place_strings([0.0; 3], 0.0, None, &insulators()).unwrap();
        assert_eq!(placed.strings[0].limits, l);
        assert!(placed.strings[1].limits.is_empty());
        for (from, to) in [("120 kN", "-1 kN"), ("40 deg", "181 deg")] {
            let worse = text.replace(from, to);
            assert!(
                StructureType::parse(Path::new("t.ohls"), &worse).is_err(),
                "{to}"
            );
        }
        let typo = text.replace("max_swing_across", "max_swing_sideways");
        assert!(StructureType::parse(Path::new("t.ohls"), &typo).is_err());
    }

    /// A type with a fixed upright post on A and a hinged post on B braced
    /// by a string from C (version 13).
    const POSTS: &str = "format = \"ohl-structure\"\nversion = 13\nid = \"T\"\nname = \"t\"\n\
        kind = \"lattice\"\n\
        [[point]]\nlabel = \"A\"\npoint = [\"-6 m\", \"0 m\", \"30 m\"]\n\
        [[point]]\nlabel = \"B\"\npoint = [\"6 m\", \"0 m\", \"30 m\"]\n\
        [[point]]\nlabel = \"C\"\npoint = [\"6 m\", \"0 m\", \"32 m\"]\n\
        [[wire]]\nlabel = \"W1\"\nset = 1\n\
        [[wire]]\nlabel = \"W2\"\nset = 2\n\
        [[string]]\nlabel = \"P1\"\ntop = \"A\"\nwire = \"W1\"\nlength = \"1.5 m\"\n\
        angle = \"180 deg\"\nweight = \"450 N\"\npost = true\ncantilever_load = \"8 kN\"\n\
        exit_angle = \"-15 deg\"\nexit_direction = \"90 deg\"\n\
        [[string]]\nlabel = \"P2\"\ntop = \"B\"\nwire = \"W2\"\nlength = \"2 m\"\n\
        angle = \"90 deg\"\ndirection = \"90 deg\"\npost = true\nhinged = true\n\
        compression = \"20 kN\"\n\
        [[string]]\nlabel = \"S2\"\ntop = \"C\"\nwire = \"W2\"\nlength = \"2.8284 m\"\n";

    /// Post fields (version 13, 2026-11-15): read with their units, placed
    /// (the fixed post's wire point 1.5 m up, the hinged one's where it
    /// and its brace meet), carried into the placed strings; refused as a
    /// line's strings are: a post's fields on a string, a strain post, a
    /// post on a wire point, a fixed post sharing its wire point, a hinged
    /// one without a brace, a rating ≤ 0, an exit angle beyond 90°; read at
    /// 12 too (the version only says what an older program refuses), a
    /// typo refused.
    #[test]
    fn version_13_post_strings() {
        let parse = |text: &str| StructureType::parse(Path::new("t.ohls"), text);
        let t = parse(POSTS).unwrap();
        let (p1, p2) = (&t.strings[0], &t.strings[1]);
        assert!(p1.post && !p1.hinged && p2.post && p2.hinged);
        assert!(p1.uses_post_fields() && !t.strings[2].uses_post_fields());
        assert_eq!(p1.cantilever_load.map(|f| f.si()), Some(8000.0));
        let (a, d) = p1.exit_deg();
        assert!((a.unwrap() + 15.0).abs() < 1e-9 && (d.unwrap() - 90.0).abs() < 1e-9);
        assert_eq!(p2.exit_deg(), (None, None));
        let placed = t.place_strings([0.0; 3], 0.0, None, &insulators()).unwrap();
        let w1 = placed.wires.iter().find(|w| w.label == "W1").unwrap();
        assert!((w1.position[2] - 31.5).abs() < 1e-9 && (w1.position[0] + 6.0).abs() < 1e-9);
        let w2 = placed.wires.iter().find(|w| w.label == "W2").unwrap();
        assert!((w2.position[0] - 8.0).abs() < 1e-3 && (w2.position[2] - 30.0).abs() < 1e-3);
        let (q1, q2) = (&placed.strings[0], &placed.strings[1]);
        assert!(q1.post && !q1.hinged && q2.post && q2.hinged && !placed.strings[2].post);
        assert_eq!(q1.cantilever_load, Some(8000.0));
        assert!((q1.exit_angle_deg.unwrap() + 15.0).abs() < 1e-9);
        assert!((q1.exit_direction_deg.unwrap() - 90.0).abs() < 1e-9);
        assert_eq!(q2.compression, Some(20_000.0));
        assert!(parse(&POSTS.replace("version = 13", "version = 12")).is_ok());
        let refused = [
            // A post's fields on a plain string.
            POSTS.replacen("post = true\ncantilever", "cantilever", 1),
            POSTS.replacen("post = true\nhinged = true", "hinged = true", 1),
            POSTS.replacen("post = true\ncantilever_load = \"8 kN\"\n", "", 1),
            // A strain post, a post on a wire point.
            POSTS.replacen(
                "post = true\ncantilever",
                "post = true\nstrain = true\ncantilever",
                1,
            ),
            POSTS.replace("top = \"B\"", "top = \"W1\""),
            // A string hanging from a fixed post's wire point.
            POSTS.replace("top = \"C\"", "top = \"W1\""),
            // A fixed post sharing its wire point; a hinged one alone.
            POSTS.replace("hinged = true\n", ""),
            POSTS.replace("top = \"C\"\nwire = \"W2\"", "top = \"C\"\nwire = \"W1\""),
            POSTS.replace("cantilever_load = \"8 kN\"", "cantilever_load = \"0 kN\""),
            POSTS.replace("-15 deg", "-95 deg"),
            POSTS.replace("exit_direction", "exit_bearing"),
        ];
        for (k, text) in refused.iter().enumerate() {
            assert!(parse(text).is_err(), "{k}: read");
        }
        // The version only an older program needs: a newer one refused.
        let newer = POSTS.replace(
            "version = 13",
            &format!("version = {}", STRUCTURE_FILE_VERSION + 1),
        );
        const { assert!(POST_VERSION <= STRUCTURE_FILE_VERSION) };
        assert!(parse(&newer).is_err());
        // A hinge friction (version 15): read; on a fixed post refused.
        let friction = POSTS.replace(
            "post = true\nhinged = true\n",
            "post = true\nhinged = true\nhinge_friction_nm = 250.0\n",
        );
        assert_ne!(friction, POSTS);
        let t = parse(&friction).unwrap();
        let hinged = t.strings.iter().find(|s| s.hinged).unwrap();
        assert_eq!(hinged.hinge_friction_nm, Some(250.0));
        assert!(hinged.uses_hinge_friction() && !t.strings[0].uses_hinge_friction());
        // What the ratings are (version 37): read, carried to the placed
        // string; another word refused.
        let rated = friction.replace(
            "post = true\nhinged = true\n",
            "post = true\nhinged = true\nratings = \"design_value\"\n",
        );
        let t = parse(&rated).unwrap();
        let s = t.strings.iter().find(|s| s.hinged).unwrap();
        assert_eq!(s.ratings, Some(crate::RatingKind::DesignValue));
        assert!(parse(&rated.replace("design_value", "design")).is_err());
        const { assert!(RATINGS_VERSION <= STRUCTURE_FILE_VERSION) };
    }

    /// Points at a joint follow it; one written along a member is on a
    /// joint inserted there (the member split).
    #[test]
    fn points_on_joints_and_members() {
        let text = "id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n\
            [[node]]\nid = \"N1\"\npoint = [\"0 m\", \"0 m\", \"30 m\"]\n\
            [[node]]\nid = \"N2\"\npoint = [\"-10 m\", \"0 m\", \"30 m\"]\n\
            [[member]]\nid = \"arm\"\nnodes = [\"N1\", \"N2\"]\n\
            [[point]]\nlabel = \"tip\"\nnode = \"N2\"\n\
            [[point]]\nlabel = \"mid\"\nmember = \"arm\"\nat = 0.25\n";
        let t = StructureType::parse(Path::new("t.ohls"), text).unwrap();
        assert_eq!(t.point_local("tip", None), Some([-10.0, 0.0, 30.0]));
        assert_eq!(t.point_local("mid", None), Some([-2.5, 0.0, 30.0]));
        assert_eq!(t.point_link("mid"), Some(("mid", [0.0; 3])));
        assert_eq!(t.members.len(), 2);
        assert_eq!(t.members[0].nodes, ["N1".to_owned(), "mid".to_owned()]);
        assert_eq!(t.members[1].nodes, ["mid".to_owned(), "N2".to_owned()]);
        assert_eq!(t.joint("mid").unwrap().kind, Some(JointKind::Attach));
        for bad in [
            "[[point]]\nlabel = \"x\"\nnode = \"N9\"\n",
            "[[point]]\nlabel = \"x\"\nmember = \"arm\"\nat = 1.5\n",
            "[[point]]\nlabel = \"x\"\nnode = \"N1\"\npoint = [\"0 m\", \"0 m\", \"1 m\"]\n",
            "[[point]]\nlabel = \"x\"\n",
        ] {
            assert!(
                StructureType::parse(Path::new("t.ohls"), &format!("{text}{bad}")).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn rotation_round_trip_and_axes() {
        // Line heading east: local y (ahead) = east, local x (right) = south,
        // i.e. local x points at -90°.
        let g = to_global([100.0, 200.0, 0.0], -90.0, [2.0, 5.0, 1.0]);
        assert!((g[0] - 105.0).abs() < 1e-12 && (g[1] - 198.0).abs() < 1e-12);
        let l = to_local([100.0, 200.0, 0.0], -90.0, g);
        assert!(
            (l[0] - 2.0).abs() < 1e-12 && (l[1] - 5.0).abs() < 1e-12 && (l[2] - 1.0).abs() < 1e-12
        );
    }

    #[test]
    fn placement_with_insulators_and_extension() {
        let placed = tower()
            .place([0.0, 0.0, 500.0], -90.0, Some("+3"), &insulators())
            .unwrap();
        // Suspension: wire 5 m below the attachment point (43 m with extension).
        assert_eq!(placed[0].insulator_point[2], 543.0);
        assert_eq!(placed[0].wire_point[2], 538.0);
        assert_eq!(placed[0].insulator_weight, 1000.0);
        // Strain, ahead: 6 m along the line (east when heading east).
        let d = [
            placed[1].wire_point[0] - placed[1].insulator_point[0],
            placed[1].wire_point[1] - placed[1].insulator_point[1],
        ];
        assert!((d[0] - 6.0).abs() < 1e-12 && d[1].abs() < 1e-12, "{d:?}");
        assert!(
            tower()
                .place([0.0; 3], 0.0, Some("nope"), &insulators())
                .is_err()
        );
    }

    #[test]
    fn v_string_legs_lie_across_the_line() {
        let mut t = tower();
        t.attachments[0].insulator = Some("V5".into());
        let placed = t
            .place([0.0, 0.0, 500.0], -90.0, None, &insulators())
            .unwrap();
        let v = &placed[0];
        // Leg depth sqrt(5² − 3²) = 4 m; legs ±3 m along local x (south here).
        assert!((v.wire_point[2] - 536.0).abs() < 1e-12);
        let legs = v.legs.unwrap();
        for (leg, dy) in legs.iter().zip([3.0, -3.0]) {
            assert!((leg[0] - v.insulator_point[0]).abs() < 1e-12);
            assert!(
                (leg[1] - v.insulator_point[1] - dy).abs() < 1e-12,
                "{leg:?}"
            );
            assert_eq!(leg[2], v.insulator_point[2]);
        }
        assert!(placed[1].legs.is_none());
    }

    /// A simple pylon: 3 crossarms each side and an earth wire on top,
    /// strings defined in the file.
    fn stick_pylon() -> StructureType {
        let mut text = String::from(
            "id = \"D\"\nname = \"double circuit\"\nkind = \"lattice\"\nheight = \"50 m\"\n",
        );
        for (set, x, z) in [(1, -9.0, 30.0), (2, -11.0, 36.0), (3, -9.0, 42.0)] {
            for (phase, sign) in [(1, 1.0), (2, -1.0)] {
                text.push_str(&format!(
                    "[[attachment]]\nset = {set}\nphase = {phase}\npoint = [\"{} m\", \"0 m\", \"{z} m\"]\nstring = {{ length = \"4 m\", weight = \"0.8 kN\", top = \"A{set}{phase}\", bottom = \"L{set}{phase}\" }}\n",
                    x * sign
                ));
            }
        }
        text.push_str(
            "[[attachment]]\nset = 9\nphase = 1\nlabel = \"earth wire\"\npoint = [\"0 m\", \"0 m\", \"50 m\"]\n",
        );
        text.push_str("[[extension]]\nname = \"+3\"\ndz = \"3 m\"\n");
        StructureType::parse(Path::new("d.ohls"), &text).unwrap()
    }

    #[test]
    fn pylon_with_strings_in_its_file() {
        let t = stick_pylon();
        let placed = t
            .place(
                [100.0, 0.0, 500.0],
                -90.0,
                None,
                &InsulatorLibrary::default(),
            )
            .unwrap();
        // Strings hang 4 m, with their weight and labels.
        let a = &placed[0];
        assert_eq!(a.insulator_point[2] - a.wire_point[2], 4.0);
        assert_eq!(a.insulator_weight, 800.0);
        assert_eq!(
            (a.top_label.as_str(), a.bottom_label.as_str()),
            ("A11", "L11")
        );
        assert!(!a.strain && a.insulator.is_none());
        // The earth wire is clamped at its point (no string).
        let e = placed.iter().find(|p| p.set == 9).unwrap();
        assert_eq!(e.insulator_point, e.wire_point);
        // A strain string with a side lies along the line.
        let mut t2 = t.clone();
        t2.attachments[0].side = Some(Side::Ahead);
        let s = &t2
            .place([0.0; 3], 0.0, None, &InsulatorLibrary::default())
            .unwrap()[0];
        assert!(s.strain && (s.wire_point[1] - s.insulator_point[1] - 4.0).abs() < 1e-12);
        // Insulator and string together: refused.
        let mut bad = t.clone();
        bad.attachments[0].insulator = Some("I5".into());
        assert!(bad.check().is_err());
    }

    #[test]
    fn stick_drawing() {
        let t = stick_pylon();
        // Mast to 50 m and six crossarms (the earth wire sits on the mast).
        let lines = t.stick(None).unwrap();
        assert_eq!(lines.len(), 7);
        assert_eq!(lines[0], vec![[0.0, 0.0, 0.0], [0.0, 0.0, 50.0]]);
        assert!(lines.contains(&vec![[0.0, 0.0, 36.0], [-11.0, 0.0, 36.0]]));
        // The extension raises everything above the ground.
        assert_eq!(t.stick(Some("+3")).unwrap()[0][1][2], 53.0);
        // A body replaces the generated sticks.
        let mut body = t.clone();
        body.body = vec![Outline {
            points: vec![
                [Length::from_meters(-3.0), Length::ZERO, Length::ZERO],
                [Length::ZERO, Length::ZERO, Length::from_meters(50.0)],
                [Length::from_meters(3.0), Length::ZERO, Length::ZERO],
            ],
        }];
        let lines = body.stick(Some("+3")).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0][1][2], 53.0);
        assert_eq!(lines[0][0][2], 0.0);
        // Placed: rotated and moved like the attachments.
        let placed = t.place_stick([100.0, 50.0, 500.0], 90.0, None).unwrap();
        assert_eq!(placed[0][1], [100.0, 50.0, 550.0]);
    }

    #[test]
    fn a_type_drawn_from_its_arms_stands_on_its_feet() {
        // z = 0 under the lowest crossarm, the feet 30 m below it.
        let mut text = String::from(
            "id = \"F\"\nname = \"f\"\nkind = \"lattice\"\nheight = \"12 m\"\nfoot = \"-30 m\"\n",
        );
        text.push_str("[[point]]\nlabel = \"A1\"\npoint = [\"-9 m\", \"0 m\", \"0 m\"]\n");
        text.push_str("[[wire]]\nlabel = \"W1\"\nset = 1\n");
        text.push_str(
            "[[string]]\nlabel = \"S1\"\ntop = \"A1\"\nwire = \"W1\"\nlength = \"4 m\"\n",
        );
        text.push_str("[[extension]]\nname = \"+3\"\ndz = \"3 m\"\n");
        text.push_str(
            "[[body]]\npoints = [[\"-4 m\", \"0 m\", \"-30 m\"], [\"0 m\", \"0 m\", \"12 m\"]]\n",
        );
        let t = StructureType::parse(Path::new("f.ohls"), &text).unwrap();
        let none = InsulatorLibrary::default();
        let placed = t
            .place_strings([0.0, 0.0, 500.0], 0.0, None, &none)
            .unwrap();
        assert_eq!(placed.points[0].position[2], 530.0);
        assert_eq!(placed.wires[0].position[2], 526.0);
        // An extension lengthens the body: the arms rise, the feet stay.
        let placed = t
            .place_strings([0.0, 0.0, 500.0], 0.0, Some("+3"), &none)
            .unwrap();
        assert_eq!(placed.points[0].position[2], 533.0);
        let body = t.stick(Some("+3")).unwrap();
        assert_eq!((body[0][0][2], body[0][1][2]), (0.0, 45.0));
        // Generated sticks: the mast from the ground to the top.
        let mut sticks = t.clone();
        sticks.body.clear();
        assert_eq!(
            sticks.stick(None).unwrap()[0],
            vec![[0.0; 3], [0.0, 0.0, 42.0]]
        );
        // Point positions for the pole check: above the feet.
        assert_eq!(t.point_local("A1", None), Some([-9.0, 0.0, 30.0]));
    }

    #[test]
    fn rejects_bad_types() {
        let missing_side = tower();
        let mut t = missing_side.clone();
        t.attachments[1].side = None;
        assert!(
            t.place([0.0; 3], 0.0, None, &insulators())
                .unwrap_err()
                .contains("needs a side")
        );
        let text = "id = \"X\"\nname = \"x\"\nkind = \"lattice\"\n[[attachment]]\nset = 1\nphase = 1\npoint = [\"0 m\", \"0 m\", \"-1 m\"]";
        assert!(StructureType::parse(Path::new("x.ohls"), text).is_err());
    }

    /// Version 2: a V with a string below and a TAK, their wire points
    /// placed from the strings (the V's tip where its legs meet, the clamp
    /// below it; the TAK's strain strings along the line), the capacity
    /// by point; the sets of both kinds of file.
    #[test]
    fn strings_hang_from_strings_in_a_type() {
        let text = r#"
            id = "VT"
            name = "V and TAK"
            kind = "lattice"
            [[point]]
            label = "L"
            point = ["-3 m", "0 m", "30 m"]
            [[point]]
            label = "R"
            point = ["3 m", "0 m", "30 m"]
            [[point]]
            label = "K"
            point = ["0 m", "0 m", "40 m"]
            [[wire]]
            label = "V"
            [[wire]]
            label = "C"
            set = 1
            [[wire]]
            label = "N"
            [[wire]]
            label = "B"
            set = 2
            [[wire]]
            label = "F"
            set = 3
            [[string]]
            label = "l"
            top = "L"
            wire = "V"
            length = "5 m"
            weight = "400 N"
            [[string]]
            label = "r"
            top = "R"
            wire = "V"
            length = "5 m"
            [[string]]
            label = "i"
            top = "V"
            wire = "C"
            insulator = "I5"
            [[string]]
            label = "k"
            top = "K"
            wire = "N"
            length = "4 m"
            [[string]]
            label = "b"
            top = "N"
            wire = "B"
            length = "2 m"
            side = "back"
            strain = true
            compression = "500 N"
            [[string]]
            label = "f"
            top = "N"
            wire = "F"
            insulator = "S6"
            side = "ahead"
            [[capacity.attachment]]
            point = "K"
            vertical = "10 kN"
        "#;
        let t = StructureType::parse(Path::new("vt.ohls"), text).unwrap();
        assert_eq!(t.sets(), vec![1, 2, 3]);
        assert!(t.capacity_at("K").is_some() && t.capacity_at("L").is_none());
        let placed = t.place_strings([0.0; 3], 0.0, None, &insulators()).unwrap();
        let at = |l: &str| placed.wires.iter().find(|w| w.label == l).unwrap().position;
        let close = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
        // The tip 4 m below the tops (legs of 5 m, 3 m out), the clamp the
        // insulator's 5 m below it.
        assert!(close(at("V"), [0.0, 0.0, 26.0]), "{:?}", at("V"));
        assert!(close(at("C"), [0.0, 0.0, 21.0]), "{:?}", at("C"));
        assert!(close(at("N"), [0.0, 0.0, 36.0]));
        assert!(close(at("B"), [0.0, -2.0, 36.0]));
        assert!(close(at("F"), [0.0, 6.0, 36.0]));
        let string = |l: &str| placed.strings.iter().find(|x| x.label == l).unwrap();
        assert_eq!(string("l").weight, 400.0);
        assert_eq!(string("i").weight, 1000.0);
        assert!(string("f").strain && string("b").strain && !string("k").strain);
        assert_eq!(string("b").compression, Some(500.0));
        let ends = t.wire_ends([0.0; 3], 0.0, None, &insulators()).unwrap();
        assert_eq!(ends.len(), 3);
        assert!(
            ends.iter().find(|e| e.0 == 2).unwrap().2,
            "B on strain strings"
        );
        // Version 1 files still read, their sets for phases other than 1
        // their own.
        let v1 = tower();
        let mut expected: Vec<u32> = v1
            .attachments
            .iter()
            .map(|a| set_from_v1(a.set, a.phase))
            .collect();
        expected.sort_unstable();
        expected.dedup();
        assert_eq!(v1.sets(), expected);
        assert_eq!(set_from_v1(4, 2), 3004);
        // A wire point no string reaches and without a position: refused.
        let bad = text.replace("label = \"i\"", "label = \"i\"\n").replace(
            "[[string]]\n            label = \"i\"\n\n            top = \"V\"\n            wire = \"C\"\n            insulator = \"I5\"",
            "",
        );
        let t = StructureType::parse(Path::new("vt.ohls"), &bad).unwrap();
        assert!(
            t.place_strings([0.0; 3], 0.0, None, &insulators())
                .unwrap_err()
                .contains("no position and no string")
        );
    }
}
