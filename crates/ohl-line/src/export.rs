// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Exports of a solved line: wire points as CSV and a standalone 3D viewer.

use std::fmt::Write as _;

use crate::jumper::JumperShape;
use crate::solve::SectionShape;
use crate::{Line, Point};

/// Wire points as CSV (`section,span,index,x,y,z`), in the line's CRS.
pub fn wires_csv(shapes: &[SectionShape]) -> String {
    let mut out = String::from("section,span,index,x,y,z\n");
    for shape in shapes {
        for (s, span) in shape.spans.iter().enumerate() {
            for (k, p) in span.points.iter().enumerate() {
                let _ = writeln!(
                    out,
                    "{},{},{},{:.4},{:.4},{:.4}",
                    shape.section, s, k, p[0], p[1], p[2]
                );
            }
        }
    }
    out
}

/// One row per span: tensions, sag, mid-point (half the horizontal clamp
/// distance) and lowest point, in the line's CRS.
pub fn spans_csv(shapes: &[SectionShape]) -> String {
    let mut out = String::from(
        "section,span,horizontal_tension_n,max_tension_n,sag_m,mid_x,mid_y,mid_z,low_x,low_y,low_z\n",
    );
    for shape in shapes {
        for (s, span) in shape.spans.iter().enumerate() {
            let (m, l) = (span.mid_point, span.low_point);
            let _ = writeln!(
                out,
                "{},{},{:.2},{:.2},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
                shape.section,
                s,
                span.horizontal_tension,
                span.max_tension,
                span.sag,
                m[0],
                m[1],
                m[2],
                l[0],
                l[1],
                l[2]
            );
        }
    }
    out
}

/// A self-contained HTML page showing structures, insulators and wires in
/// 3D. Its drawing code is in it (`viewer.js`, plain WebGL): opened, it asks
/// nothing of any server, and its Content-Security-Policy forbids it to.
/// Coordinates are shifted to a local origin (the first structure) so that
/// the graphics card's 32-bit floats keep millimetre precision even with
/// national-grid coordinates (~2.6e6 m).
///
/// Wires are coloured by phase ([`Line::section_color`]) with a legend;
/// insulators of solved sections are drawn to their solved clamps (V-string
/// legs included, slack legs highlighted), others to their wire point.
/// `shapes` are matched to the line's sections by id.
pub fn viewer_html(line: &Line, shapes: &[SectionShape], title: &str) -> String {
    viewer_html_with(line, shapes, title, &ViewerExtras::default())
}

/// Largest ground surface drawn by the viewer, triangles: beyond this the
/// page gets too heavy for a standalone file (streaming comes with the
/// application renderer, ADR-0006).
pub const MAX_VIEWER_TRIANGLES: usize = 400_000;

/// Optional layers of the viewer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ViewerExtras {
    /// Ground surface: points and triangles (indices into the points).
    pub ground: Option<(Vec<Point>, Vec<[usize; 3]>)>,
    /// Marked points with labels (e.g. clearance violations), drawn as red
    /// spheres and listed.
    pub markers: Vec<(Point, String)>,
    /// Solved jumpers, drawn as wires (with their support strings).
    pub jumpers: Vec<JumperShape>,
}

/// [`viewer_html`] with extra layers.
pub fn viewer_html_with(
    line: &Line,
    shapes: &[SectionShape],
    title: &str,
    extras: &ViewerExtras,
) -> String {
    let origin = line.structures.first().map_or([0.0; 3], |s| s.position);
    let local = |p: &Point| [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    let fmt = |p: [f64; 3]| format!("[{:.3},{:.3},{:.3}]", p[0], p[1], p[2]);

    let mut structures = Vec::new();
    let mut insulators = Vec::new();
    let mut solved_points = std::collections::BTreeSet::new();
    for shape in shapes {
        let Some(section) = line.sections.iter().find(|s| s.id == shape.section) else {
            continue;
        };
        for (k, point) in section.points.iter().enumerate() {
            solved_points.insert((point.structure.clone(), point.set));
            for st in shape.strings.get(k).into_iter().flatten() {
                insulators.push(format!(
                    "[{},{},{}]",
                    fmt(local(&st.top)),
                    fmt(local(&st.bottom)),
                    u8::from(st.slack)
                ));
            }
        }
    }
    for s in &line.structures {
        let top = s
            .points
            .iter()
            .map(|p| p.position[2])
            .fold(s.position[2], f64::max);
        // Stick drawing when the structure has one, else a mast line.
        let sticks: Vec<String> = s
            .members
            .iter()
            .map(|m| {
                format!(
                    "[{}]",
                    m.iter()
                        .map(|p| fmt(local(p)))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
            .collect();
        structures.push(format!(
            "{{\"id\":{},\"base\":{},\"top\":{},\"sticks\":[{}]}}",
            json_string(&s.id),
            fmt(local(&s.position)),
            fmt(local(&[s.position[0], s.position[1], top])),
            sticks.join(",")
        ));
        // Strings no solved section hangs on: as given.
        for st in &s.strings {
            let solved = s
                .component(&st.wire)
                .wires
                .iter()
                .filter_map(|&w| s.wires[w].set)
                .any(|set| solved_points.contains(&(s.id.clone(), set)));
            if solved {
                continue;
            }
            if let (Some(a), Some(b)) = (s.node(&st.top), s.wire(&st.wire)) {
                insulators.push(format!(
                    "[{},{},0]",
                    fmt(local(&a.position())),
                    fmt(local(&b.position))
                ));
            }
        }
    }
    let mut wires = Vec::new();
    let mut legend: Vec<(String, String)> = Vec::new();
    for shape in shapes {
        let section = line.sections.iter().find(|s| s.id == shape.section);
        let color = section.map_or_else(
            || crate::NEUTRAL_COLOR.to_owned(),
            |s| line.section_color(s),
        );
        let label = section.map_or_else(String::new, |s| {
            let text = format!("{} {}", s.circuit_name, s.phase_label);
            match text.trim() {
                "" => format!("section {}", s.id),
                t => t.to_owned(),
            }
        });
        if !legend.iter().any(|(l, c)| *l == label && *c == color) {
            legend.push((label, color.clone()));
        }
        for span in &shape.spans {
            let points: Vec<String> = span.points.iter().map(|p| fmt(local(p))).collect();
            wires.push(format!(
                "{{\"c\":{},\"p\":[{}]}}",
                json_string(&color),
                points.join(",")
            ));
        }
    }
    for shape in &extras.jumpers {
        let jumper = line.jumpers.iter().find(|j| j.id == shape.jumper);
        let color = jumper
            .and_then(|j| j.color.clone())
            .or_else(|| {
                let section = line.jumper_section(jumper?)?;
                Some(line.section_color(section))
            })
            .unwrap_or_else(|| crate::NEUTRAL_COLOR.to_owned());
        let points: Vec<String> = shape.points.iter().map(|p| fmt(local(p))).collect();
        wires.push(format!(
            "{{\"c\":{},\"p\":[{}]}}",
            json_string(&color),
            points.join(",")
        ));
        for support in &shape.supports {
            for s in &support.strings {
                insulators.push(format!(
                    "[{},{},{}]",
                    fmt(local(&s.top)),
                    fmt(local(&support.clamp)),
                    // (Slack; a post never is.)
                    u8::from(s.force <= 0.0 && s.on_post.is_none())
                ));
            }
        }
    }
    let legend: Vec<String> = legend
        .iter()
        .map(|(l, c)| format!("[{},{}]", json_string(l), json_string(c)))
        .collect();
    // Ground: flat arrays (x, y, z per point; three indices per triangle).
    let (mut ground_points, mut ground_triangles) = (String::new(), String::new());
    if let Some((points, triangles)) = extras
        .ground
        .as_ref()
        .filter(|(_, t)| t.len() <= MAX_VIEWER_TRIANGLES)
    {
        for p in points {
            let q = local(p);
            let _ = write!(ground_points, "{:.2},{:.2},{:.2},", q[0], q[1], q[2]);
        }
        for t in triangles {
            let _ = write!(ground_triangles, "{},{},{},", t[0], t[1], t[2]);
        }
        ground_points.pop();
        ground_triangles.pop();
    }
    let markers: Vec<String> = extras
        .markers
        .iter()
        .map(|(p, label)| format!("[{},{}]", fmt(local(p)), json_string(label)))
        .collect();
    let data = format!(
        "{{\"structures\":[{}],\"insulators\":[{}],\"wires\":[{}],\"legend\":[{}],\"ground\":{{\"p\":[{}],\"t\":[{}]}},\"markers\":[{}]}}",
        structures.join(","),
        insulators.join(","),
        wires.join(","),
        legend.join(","),
        ground_points,
        ground_triangles,
        markers.join(",")
    );
    let (title, policy) = (html_escape(title), script_hash(VIEWER_SCRIPT));
    // The template's words between `__` in one pass: what is put in is not
    // searched again (a title may say `__DATA__`).
    let mut page = String::with_capacity(data.len() + 32 * 1024);
    for (k, part) in VIEWER_TEMPLATE.split("__").enumerate() {
        page.push_str(match part {
            _ if k % 2 == 0 => part,
            "TITLE" => &title,
            "POLICY" => &policy,
            "SCRIPT" => VIEWER_SCRIPT,
            "DATA" => &data,
            other => unreachable!("the viewer's template says __{other}__"),
        });
    }
    page
}

/// A JSON string literal safe inside a `<script>` element: without `<`
/// neither `</script>` nor `<!--` can be read out of a name.
fn json_string(text: &str) -> String {
    serde_json::to_string(text)
        .expect("strings serialise")
        .replace('<', "\\u003c")
}

/// What a Content-Security-Policy calls the script `text`, the only one it
/// lets run: `sha256-` and the hash in base 64.
fn script_hash(text: &str) -> String {
    use sha2_hw::{Digest, Sha256};
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::from("sha256-");
    for three in Sha256::digest(text.as_bytes()).chunks(3) {
        let byte = |k: usize| u32::from(three.get(k).copied().unwrap_or(0));
        let bits = (byte(0) << 16) | (byte(1) << 8) | byte(2);
        for k in 0..4 {
            let digit = DIGITS[((bits >> (18 - 6 * k)) & 63) as usize];
            out.push(if k <= three.len() { digit as char } else { '=' });
        }
    }
    out
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The page's drawing code.
const VIEWER_SCRIPT: &str = include_str!("viewer.js");

const VIEWER_TEMPLATE: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src '__POLICY__'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__TITLE__</title>
<style>
  html, body { margin: 0; height: 100%; overflow: hidden; background: #10151c; color: #dfe6ee; font: 13px system-ui, sans-serif; }
  [hidden] { display: none !important; }
  #view { position: fixed; inset: 0; width: 100%; height: 100%; display: block; touch-action: none; }
  #info { position: absolute; top: 8px; left: 10px; max-width: calc(100% - 40px); background: rgba(16,21,28,.8); padding: 6px 10px; border-radius: 6px; }
  #none { max-width: 34em; margin: 6px 0 0; }
  #legend { margin-top: 4px; }
  #legend span { display: inline-block; margin-right: 10px; white-space: nowrap; }
  #markers { margin-top: 4px; color: #ff8080; max-height: 30vh; overflow: auto; }
  #legend i { display: inline-block; width: 14px; height: 3px; background: #fff; margin-right: 4px; vertical-align: middle; }
  .fingers { display: none; }
  @media (pointer: coarse) { .mouse { display: none; } .fingers { display: inline; } }
</style>
</head>
<body>
<canvas id="view" role="img" aria-label="The line in 3D"></canvas>
<div id="info"><b>__TITLE__</b><br><span id="counts"></span>
<div id="controls"><span class="mouse">drag: rotate · right-drag: pan · wheel: zoom</span><span class="fingers">one finger: rotate · two fingers: pan and zoom</span><br>
<label>vertical exaggeration <input id="exag" type="range" min="1" max="10" step="1" value="1" autocomplete="off"> <span id="exagv">×1</span></label></div>
<p id="none" hidden>This browser cannot draw the line in 3D: WebGL 2 is missing or turned off. Open the page in a current browser with hardware acceleration turned on.</p>
<noscript><p>The line is drawn by the script in this page, and scripts are turned off in this browser.</p></noscript>
<div id="legend"></div><div id="markers"></div></div>
<script type="application/json" id="data">__DATA__</script>
<script>__SCRIPT__</script>
</body>
</html>
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solve::solve_line;
    use ohl_core::units::Temperature;
    use ohl_weather::WeatherCase;
    use std::path::Path;

    #[test]
    fn exports_contain_all_spans() {
        let line = crate::tests::example();
        let library = ohl_cables::Library::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap();
        let shapes: Vec<_> = solve_line(
            &line,
            &library,
            &WeatherCase::still("15", Temperature::from_celsius(15.0)),
        )
        .into_iter()
        .map(Result::unwrap)
        .collect();
        let csv = wires_csv(&shapes);
        let spans: usize = shapes.iter().map(|s| s.spans.len()).sum();
        assert_eq!(
            csv.lines().count() - 1,
            shapes
                .iter()
                .flat_map(|s| &s.spans)
                .map(|s| s.points.len())
                .sum::<usize>()
        );
        let html = viewer_html(&line, &shapes, "Test <line>");
        assert!(html.contains("Test &lt;line&gt;"));
        assert_eq!(html.matches("\"wires\":[").count(), 1);
        assert!(spans > 0 && !html.contains("__DATA__"));
        // Default phase colours: phases 1 and 2 of the example.
        assert!(html.contains(crate::DEFAULT_PHASE_COLORS[0]));
        assert!(html.contains(crate::DEFAULT_PHASE_COLORS[1]));
    }

    /// The data of a page, as the browser finds it: up to the first `</`.
    fn data(html: &str) -> serde_json::Value {
        let (_, rest) = html.split_once("id=\"data\">").unwrap();
        serde_json::from_str(rest.split_once("</").unwrap().0).unwrap()
    }

    /// The page asks nothing of any server: no address in it, and a policy
    /// that lets only its own script run.
    #[test]
    fn the_viewer_loads_nothing_from_outside() {
        let html = viewer_html(&crate::tests::example(), &[], "x");
        for far in [
            "http:", "https:", "ws:", "wss:", "=\"//", "(//", " src", "href", "import ", "import(",
            "url(",
        ] {
            assert!(!html.contains(far), "{far}");
        }
        assert!(html.contains("default-src 'none'"));
        // (The hash of a text of its own, as `openssl dgst -sha256 -binary |
        // base64` gives it.)
        assert_eq!(
            script_hash("alert(1)"),
            "sha256-bhHHL3z2vDgxUt0W3dWQOrprscmda2Y5pLsLg4GF+pI="
        );
        let (_, rest) = html.split_once("<script>").unwrap();
        let (script, _) = rest.split_once("</script>").unwrap();
        assert!(html.contains(&format!("script-src '{}';", script_hash(script))));
        assert_eq!(html.matches("<script").count(), 2);
    }

    /// Names that would end the script, open a comment in it or stand for
    /// one of the template's words stay names.
    #[test]
    fn names_stay_names_in_the_viewer() {
        let mut line = crate::tests::example();
        let bad = "</script><!--<script>\"\\ __DATA__ __SCRIPT__ é";
        line.structures[0].id = bad.into();
        let extras = ViewerExtras {
            ground: Some((
                vec![line.structures[0].position; 70_000],
                vec![[0, 1, 69_999]],
            )),
            markers: vec![(line.structures[0].position, bad.into())],
            ..ViewerExtras::default()
        };
        let html = viewer_html_with(&line, &[], bad, &extras);
        assert_eq!(html.matches("</script>").count(), 2);
        assert!(!html.contains("<!--"));
        let data = data(&html);
        assert_eq!(data["structures"][0]["id"], bad);
        assert_eq!(data["markers"][0][1], bad);
        assert_eq!(data["ground"]["t"][2], 69_999);
        assert_eq!(
            data["structures"][0]["base"],
            serde_json::json!([0.0, 0.0, 0.0])
        );
    }
}
