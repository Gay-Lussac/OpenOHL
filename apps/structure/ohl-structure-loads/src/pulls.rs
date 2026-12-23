// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **One wire's pull in a load case** (`[[load_case.pull]]`, version 5 of
//! the structure load-case file, 2026-12-22): of the pull the line solved
//! for a wire set on one side, the share taken and, when given, the
//! direction it acts in instead of along the wire. The case's line forces
//! hold every wire's pull; a wire not named keeps its own. Per point:
//!
//! force(T, L) = sent(T, L) + Σ over the wires named (share · R · pull − pull)
//!
//! with R turning the wire's whole pull at the structure into the direction
//! given (none: no turn). The weight, the ice and the wind across the wire
//! stay as solved. The back and ahead shares of `[[load_case.line]]`
//! ([`LineForces::back`]) are one pair for every wire of the points; the
//! two are not used together in a case.

use serde::{Deserialize, Deserializer, Serialize};

use crate::parts::{LineForces, SPAN_SHARE_ASSUMPTION};
use crate::placed::SpanSide;
use crate::recipe::{LineQuantity, parse_share};
use crate::table::{LineValues, Target};

fn one() -> f64 {
    1.0
}

/// A share: a number (0.5) or a percentage (`"50 %"`).
fn de_share<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given {
        Number(f64),
        Text(String),
    }
    match Given::deserialize(d)? {
        Given::Number(x) => Ok(x),
        Given::Text(t) => parse_share(&t).map_err(serde::de::Error::custom),
    }
}

/// The pull of one wire set on one side of the structure.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WirePull {
    /// The wire set.
    pub set: u32,
    /// Its side of its wire point, by the order of its section's points
    /// (as the line values' wire ends name it).
    pub side: SpanSide,
    /// The share of the solved pull taken, 0 to 1 (0: the wire does not
    /// pull).
    #[serde(default = "one", deserialize_with = "de_share")]
    pub share: f64,
    /// The way it acts instead of along the wire, degrees: 0 to the right
    /// of the line, 90 ahead, 180 to the left, 270 back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<f64>,
    /// The design code and clause it is from (empty: an assumption of the
    /// case's own, said NOT ON THE SAFE SIDE).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

impl WirePull {
    /// It changes nothing: the whole pull along the wire.
    pub fn is_as_solved(&self) -> bool {
        self.share == 1.0 && self.direction.is_none()
    }

    /// An assumption no design code is named for.
    pub fn is_own_assumption(&self) -> bool {
        !self.is_as_solved() && self.by.trim().is_empty()
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if !(0.0..=1.0).contains(&self.share) {
            return Err(format!(
                "share {}: of the solved pull, 0 to 1 (\"0 %\" to \"100 %\")",
                self.share
            ));
        }
        if let Some(d) = self.direction
            && !d.is_finite()
        {
            return Err(format!(
                "direction {d}: degrees (0 to the right of the line, 90 ahead)"
            ));
        }
        Ok(())
    }
}

/// Checks a case's wire pulls: each, each wire once, with line forces to
/// act on and no back or ahead share beside them.
pub(crate) fn check(pulls: &[WirePull], line: &[LineForces]) -> Result<(), String> {
    if pulls.is_empty() {
        return Ok(());
    }
    if line.is_empty() {
        return Err("a [[load_case.pull]] needs [[load_case.line]]: it changes its forces".into());
    }
    if line.iter().any(LineForces::uses_span_shares) {
        return Err(
            "give the wires' pulls by [[load_case.pull]] or by back and ahead of \
             [[load_case.line]], not both"
                .into(),
        );
    }
    for (k, p) in pulls.iter().enumerate() {
        p.check().map_err(|e| format!("pull {}: {e}", k + 1))?;
        if pulls[..k]
            .iter()
            .any(|q| q.set == p.set && q.side == p.side)
        {
            return Err(format!(
                "pull {}: set {} {} given twice",
                k + 1,
                p.set,
                p.side.as_str()
            ));
        }
    }
    Ok(())
}

/// A wire's pull in words: "set 3 ahead: 50 % of its pull towards 90°".
pub fn wire_pull_text(p: &WirePull) -> String {
    let mut s = format!("set {} {}: ", p.set, p.side.as_str());
    if p.share == 0.0 {
        s.push_str("no pull");
        return s;
    }
    let percent = format!("{:.1}", p.share * 100.0);
    s.push_str(&format!("{} % of its pull", percent.trim_end_matches(".0")));
    if let Some(d) = p.direction {
        let d = format!("{d:.1}");
        s.push_str(&format!(" towards {}°", d.trim_end_matches(".0")));
    }
    s
}

/// The case's wire pulls in words, those alike together: "no pull: set 1
/// back, set 2 back" (none: empty).
pub fn wire_pulls_text(pulls: &[WirePull]) -> String {
    let mut out: Vec<String> = Vec::new();
    let off: Vec<String> = pulls
        .iter()
        .filter(|p| p.share == 0.0)
        .map(|p| format!("set {} {}", p.set, p.side.as_str()))
        .collect();
    if !off.is_empty() {
        out.push(format!("no pull: {}", off.join(", ")));
    }
    out.extend(pulls.iter().filter(|p| p.share != 0.0).map(wire_pull_text));
    out.join("; ")
}

/// What the wire pulls add to the force sent at point `t` for line forces
/// `l` (transverse, longitudinal; N, before the factors), and the note of
/// the row. None: no wire of the point is named. Err: the line did not send
/// the pulls needed (the row's "missing").
pub(crate) fn change_at(
    pulls: &[WirePull],
    l: &LineForces,
    t: &Target,
    targets: &[Target],
    line: &LineValues,
) -> Option<Result<([f64; 2], String), String>> {
    let here: Vec<&WirePull> = pulls
        .iter()
        .filter(|p| t.sets.contains(&p.set))
        .filter(|p| l.sets.is_empty() || l.sets.contains(&p.set))
        .collect();
    if here.is_empty() {
        return None;
    }
    let mut add = [0.0; 2];
    for p in &here {
        let part = match pull_at(p, l, t, line) {
            Ok(x) => x,
            Err(e) => return Some(Err(e)),
        };
        let turned = match p.direction {
            None => part,
            Some(d) => {
                // The whole pull of the wire at the structure turned; a
                // wire held at two points (a V) keeps the split.
                let mut whole = [0.0; 2];
                for q in targets.iter().filter(|q| q.sets.contains(&p.set)) {
                    if let Ok(x) = pull_at(p, l, q, line) {
                        whole[0] += x[0];
                        whole[1] += x[1];
                    }
                }
                let size = whole[0].hypot(whole[1]);
                if size <= 0.0 {
                    return Some(Err(format!(
                        "no line value: set {} has no pull {} in \"{}\" to turn",
                        p.set,
                        p.side.as_str(),
                        l.result
                    )));
                }
                let (sin, cos) = d.to_radians().sin_cos();
                let [x, y] = whole.map(|v| v / size);
                // R = the turn from (x, y) to (cos, sin).
                let (c, s) = (x * cos + y * sin, x * sin - y * cos);
                [c * part[0] - s * part[1], s * part[0] + c * part[1]]
            }
        };
        for k in 0..2 {
            add[k] += p.share * turned[k] - part[k];
        }
    }
    let changed: Vec<WirePull> = here
        .iter()
        .filter(|p| !p.is_as_solved())
        .map(|p| (*p).clone())
        .collect();
    let mut note = String::new();
    if !changed.is_empty() {
        note.push_str(&wire_pulls_text(&changed));
        let mut by: Vec<&str> = changed.iter().map(|p| p.by.trim()).collect();
        by.sort_unstable();
        by.dedup();
        if changed.iter().any(WirePull::is_own_assumption) {
            note.push_str(&format!("; NOT ON THE SAFE SIDE: {SPAN_SHARE_ASSUMPTION}"));
        } else {
            note.push_str(&format!(
                " (by {}: a load assumption, not an equilibrium state)",
                by.join(", ")
            ));
        }
    }
    Some(Ok((add, note)))
}

/// The solved horizontal pull of wire `p` at point `t` in the result of
/// `l`: the point's own when it holds that set only, else the set's part.
fn pull_at(
    p: &WirePull,
    l: &LineForces,
    t: &Target,
    line: &LineValues,
) -> Result<[f64; 2], String> {
    let quantities = match p.side {
        SpanSide::Back => LineQuantity::PULL_BACK,
        SpanSide::Ahead => LineQuantity::PULL_AHEAD,
    };
    let mut out = [0.0; 2];
    for (k, q) in quantities.into_iter().enumerate() {
        let v = match t.sets.as_slice() {
            [_] => line.get(&l.result, &t.label, &t.sets, q),
            _ => line.pull_of_set(&l.result, &t.label, p.set, q),
        };
        out[k] = v.ok_or_else(|| {
            format!(
                "no line value: {} of set {} at {} in \"{}\" (the wires' pulls come with the \
                 line values from OHL-Design, version 7 or newer)",
                q.as_str(),
                p.set,
                t.label,
                l.result
            )
        })?;
    }
    Ok(out)
}

/// The wire pulls of `pulls` naming a wire that no point has, or a side
/// with no pull in any of the line results: each in words, so that a case
/// never runs as if they were there.
pub(crate) fn not_there(
    pulls: &[WirePull],
    line_forces: &[LineForces],
    targets: &[Target],
    line: &LineValues,
) -> Vec<String> {
    let mut out = Vec::new();
    for (k, p) in pulls.iter().enumerate() {
        let what = format!("pull {}: set {} {}", k + 1, p.set, p.side.as_str());
        let holding: Vec<&Target> = targets.iter().filter(|t| t.sets.contains(&p.set)).collect();
        if holding.is_empty() {
            out.push(format!("{what}: no point of the structure holds the set"));
            continue;
        }
        let taking: Vec<&LineForces> = line_forces
            .iter()
            .filter(|l| l.sets.is_empty() || l.sets.contains(&p.set))
            .collect();
        if taking.is_empty() {
            out.push(format!("{what}: no line forces of the case take the set"));
            continue;
        }
        let pulls_somewhere = taking.iter().any(|l| {
            holding.iter().any(|t| {
                // (Not sent: said on the point's own row.)
                pull_at(p, l, t, line) != Ok([0.0; 2])
            })
        });
        if !pulls_somewhere {
            out.push(format!("{what}: the line gives no pull on that side"));
        }
    }
    out
}
