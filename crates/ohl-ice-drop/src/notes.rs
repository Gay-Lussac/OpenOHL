// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What to know of a jump: what is left out, on which side it is, and what
//! makes it safe.

use crate::follow::{PERIODS, PULLS_OVER, SAME};
use crate::jump::{Options, Proof, SpanJump};
use crate::section::{ObjectIce, Prepared, Stretch};

/// Said of every jump.
pub const LEFT_OUT: [&str; 5] = [
    "NOT ON THE SAFE SIDE: the structures do not move in this calculation. Left out: crossarms \
     and poles that bend give way when the wire pulls and swing back, so the wire can come \
     higher or lower. To be safe: a margin on the distance where the structures are slender.",
    "NOT ON THE SAFE SIDE: all the ice of a span falls at the same moment. Left out: ice that \
     falls in pieces, or runs off along the span, sets other swings going, and one place can come \
     higher. To be safe: also calculate one span shedding alone and several together, and take \
     the worst.",
    "NOT ON THE SAFE SIDE: the wind is steady. Left out: a gust while the wire is up drives it \
     further sideways. To be safe: a case with more wind.",
    "A strike of the wire on another wire, a structure or the ground is not followed: it moves on \
     as if nothing were there.",
    "What hangs on the clamps (jumpers, counterweights) is a steady weight that moves with them.",
];

pub(crate) fn notes(
    prepared: &Prepared,
    options: &Options,
    spans: &[SpanJump],
    proof: &Proof,
) -> Vec<String> {
    let mut out: Vec<String> = LEFT_OUT.iter().map(|n| (*n).to_owned()).collect();
    if prepared.bundle() > 1.0 {
        out.push(
            "NOT ON THE SAFE SIDE: the wires of a bundle move as one. Left out: ice that falls \
             off some of them only turns the bundle over, and one wire can come higher than its \
             middle. To be safe: add the bundle's radius to the distance."
                .into(),
        );
    }
    out.push(match &options.damping {
        None => "No damping: air and strands that rub would take some of the swing away. \
                 Conservative."
            .into(),
        Some(d) => format!(
            "Damping of your own: {} % of the critical one at the slowest swing ({}). It lowers \
             the jump: the result is as good as this value.",
            100.0 * d.share,
            d.source.trim()
        ),
    });
    if options.held_ends {
        out.push("The clamps of dead ends are held where they are.".into());
    }
    if options.stretch == Stretch::FinalModulus {
        out.push(
            "NOT ON THE SAFE SIDE (small) for the height: the wire stretches along one straight \
             line, its final modulus. Left out: ice heavier than any before stretches it for good \
             on its initial curve, and the jump came up to 3 % higher so. To be safe: take the \
             height with the wire's own curves. The pulls are on the safe side: a wire that has \
             carried this ice before."
                .into(),
        );
    } else if prepared.curved {
        out.push(
            "NOT ON THE SAFE SIDE for the pulls: a pull above the one with the ice stretches the \
             wire up its curve, as the first such ice does. Left out: a wire that has carried \
             more before is stiffer, and pulled up to 12 % harder in our trials. To be safe: \
             take the pulls with the final modulus."
                .into(),
        );
    }
    if prepared.iced_objects {
        out.push(match options.objects {
            ObjectIce::Falls => "The ice on the objects of a span that sheds (marker balls, \
                                 weights, dampers) falls with the wire's."
                .into(),
            ObjectIce::Stays => "The ice on the objects of a span that sheds (marker balls, \
                                 weights, dampers) stays on them."
                .into(),
        });
    }
    if prepared.stretched {
        out.push(format!(
            "This ice pulls the wire past what it has carried before: it keeps a longer length \
             after the drop, and hangs up to {:.2} m from where the line's own solve without ice \
             puts it.",
            proof.rest_off
        ));
    }
    let slack: Vec<String> = spans
        .iter()
        .enumerate()
        .filter(|(_, s)| s.slack)
        .map(|(k, _)| (k + 1).to_string())
        .collect();
    if !slack.is_empty() && spans.iter().all(|s| s.pull.is_some()) {
        out.push(format!(
            "NOT ON THE SAFE SIDE for the pulls: the wire goes slack for a moment in span {}, \
             then tightens with a jerk. The pulls are means over {PULLS_OVER} s. Left out: the \
             peak of a shorter jerk, which no division of the wire shows (its stiffness against \
             bending, left out too, would soften it). To be safe: a margin on the pulls of these \
             spans.",
            slack.join(", ")
        ));
    }
    let shedding = spans.iter().filter(|s| s.shed).count();
    let whole = PERIODS[PERIODS.len() - 1];
    if shedding > 1 && proof.periods < whole {
        out.push(format!(
            "NOT ON THE SAFE SIDE: followed for {:.0} s, {} times the slowest swing. Left out: \
             where several spans shed at once without damping, their swings pass from one span to \
             another later on, and one can come higher; no calculation follows that for long. To \
             be safe: also calculate each span shedding alone and take the worst, with a margin \
             where the spans are unequal: 11 of 30 such spans came higher with every span \
             shedding in our trials.",
            proof.seconds, proof.periods
        ));
    }
    if shedding == 1 && proof.periods <= PERIODS[0] {
        out.push(format!(
            "NOT ON THE SAFE SIDE: followed for {:.0} s, {} times the slowest swing. Left out: \
             a later swing that comes higher (by up to 6 % in our trials). To be safe: a margin \
             of 10 %.",
            proof.seconds, proof.periods
        ));
    }
    let more = 100.0 * proof.change;
    let shown = spans.iter().all(|s| s.pull.is_some());
    out.push(if shown {
        format!(
            "The height and the pulls hold what a division of the wire twice as fine still \
             changed ({more:.1} % of the largest rise, {:.1} % of the largest pull): what a still \
             finer one may add.",
            100.0 * proof.pull_change
        )
    } else {
        format!(
            "No pulls are shown: the jerks of a wire that was slack still changed them by {:.1} % \
             with a division twice as fine. The height holds what that changed ({more:.1} % of \
             the largest rise): what a still finer one may add.",
            100.0 * proof.pull_change
        )
    });
    for (what, late, shown) in [
        ("height", proof.late, true),
        ("pull", proof.late_pull, shown),
    ] {
        if shown && late > SAME {
            out.push(format!(
                "NOT ON THE SAFE SIDE (small): in the second half of the {:.0} s followed a span's \
                 {what} still grew by {:.1} % of the largest one. Without damping the swings can \
                 meet still better later; damping takes them away in a real line. To be safe: a \
                 margin of the same size.",
                proof.seconds,
                100.0 * late
            ));
        }
    }
    out
}
