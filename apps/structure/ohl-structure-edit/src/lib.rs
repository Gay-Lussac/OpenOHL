// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The editing of a structure file (`.ohls`), without a window: every
//! edit of the structure application (and of the line application's
//! pylon workspace) as a function on the file's text ([`toml_edit`], so
//! comments and layout are kept), a file with an undo and redo of whole
//! edits ([`StructureFile`]), the positions of what is drawn and picked
//! ([`Geometry`]), and what a structure still lacks for each level
//! ([`missing()`]); the edits of its load-case recipes
//! ([`load_cases`](mod@load_cases)); and the body tools: generators
//! ([`body`], [`generators`], [`mod@rebuild`]), mirror symmetry
//! ([`symmetry`]) and member groups ([`mod@groups`]); the pole's outline
//! and design ([`mod@pole`]) and the extensions' bodies and legs
//! ([`extension_edits`]); the sections of the section library typed in
//! the application ([`section_library`]); every field that names a joint, a
//! member or a plate, for whatever copies them ([`mod@refs`]); a copy as text, for the
//! clipboard ([`mod@clip`]); a generator's panels made ordinary members
//! ([`mod@hand_over`]); a copy kept as a file ([`mod@kept`]). [`write_whole`]
//! writes the files a user edits, so that a crash never leaves half of one.
//!
//! Axes are the structure's own: x right of the line, y ahead, z up,
//! 0;0 at the centre.

pub mod body;
pub mod clip;
pub mod connection_edits;
pub mod edits;
pub mod equipment;
pub mod extension_edits;
pub mod file;
pub mod generators;
pub mod geometry;
pub mod groups;
pub mod hand_over;
pub mod kept;
pub mod legs;
pub mod links;
pub mod load_cases;
pub mod missing;
pub mod other_side;
pub mod pole;
pub mod propose;
pub mod rebuild;
pub mod refs;
pub mod section_library;
pub mod section_steel;
pub mod symmetry;
pub mod working_copy;

pub use body::{
    ArmShape, Bracing, CopyFace, Crossarm, Face, Generator, Kind, Mirror, Panel, Panels, Peak,
    Plan, Redundants, Symmetry,
};
pub use edits::{
    GradeSet, LIMITS_VERSION, LimitField, MEMBER_KINDS, POST_KEYS, Removal, StringChange,
    TENSION_VERSION, add_item, add_joint, add_member, add_point, add_point_at_joint, add_set,
    add_strings, assembly_text, delete_string, drop_set, is_tower, item_fields, item_ids,
    kind_change_note, limit_fields, member_roll, move_set, move_to, new_string, next_id,
    raise_version, removal, remove, remove_extension, remove_item, set_analysis_field,
    set_bolt_grade, set_climbing_load, set_counterweight, set_default_bolt_minimum, set_extension,
    set_item_field, set_member_k, set_member_kind, set_member_roll, set_member_section,
    set_redundant_force, set_set, set_string, set_structure_kind, set_support,
    set_tension_compression, set_top_field,
};
pub use file::{AfterEdit, Edited, StructureFile};
pub use generators::{Body, generate};
pub use geometry::{
    EquipmentDrawn, Geometry, Handle, PostDrawn, RigidLink, compass_radius, exit_vector, geometry,
    geometry_with, pick, pick_at, polar, position,
};
pub use groups::{Group, groups, set_group, set_group_field, set_group_kind, set_group_section};
pub use load_cases::{
    BODY_WIND_NOTE, CASE_FIELDS, CaseText, GivenCase, LINE_CASE_LOADS, LINE_PRESSURES, LOAD_FIELDS,
    PART_KEYS, PARTS_VERSION, SPAN_PULLS, SPAN_SHARES_VERSION, add_body_wind_load, add_load,
    add_load_case, load_cases, merge_load_cases, raise_for_line_pressures, remove_load,
    remove_load_case, set_case_tables, set_load_case_field, set_load_field, store_given_cases,
    take_line_load_cases,
};
pub use missing::{Missing, Need, Place, equipment_lacks, missing, next_level, next_level_of};
pub use ohl_files::{
    Brought, NotBrought, NotWritten, WhenTaken, free_name, write_over, write_whole,
};
pub use other_side::{mirror_points, without_other_side};
pub use propose::{ArmLevel, BodyPlan, propose};
pub use rebuild::{Report, apply, rebuild, rebuild_all, remove_generator};

#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod generators_tests;
#[cfg(test)]
mod pole_extension_tests;
#[cfg(test)]
mod propose_tests;
#[cfg(test)]
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
#[cfg(test)]
mod tests;
