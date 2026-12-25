// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A structure's members as the ASCE 10-97 check reads them: the records both
//! lattice codes share, in `ohl-lattice-common` (`plugins/codes/
//! lattice-common`; a member's design data, its ends and the member itself
//! there too since 2026-12-25).

pub use ohl_lattice_common::model::{
    Analysis, Bolts, Condition, ConnectedLeg, DefaultBolt, EndBolts, EndConditions, EndDesign,
    Ends, Grade, Member, MemberClass, MemberDesign, MemberForces, MemberKind, Onto, OntoLeg,
    Section, Source, Supported,
};
