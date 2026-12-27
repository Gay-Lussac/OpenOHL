// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! For the tests of both applications: every character a program writes
//! has a glyph in the fonts it uses (egui's default fonts), no □ in a tool
//! icon, an arrow or a symbol.

use eframe::egui;

/// The Rust files in `dir` and the folders in it, tests and measurements
/// left out.
fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for path in std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
    {
        let name = path.file_name().unwrap().to_string_lossy();
        if path.is_dir() {
            if !["tests", "target"].contains(&&*name) {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") && !name.starts_with("bench")
        {
            out.push(path);
        }
    }
}

/// The characters beyond ASCII in the string and character literals of
/// the Rust files in `dir` and the folders in it (comments and tests left
/// out): (file:line, character).
pub fn literal_chars(dir: &std::path::Path) -> Vec<(String, char)> {
    let mut out = Vec::new();
    let mut files = Vec::new();
    sources(dir, &mut files);
    files.sort();
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        let name = path.strip_prefix(dir).unwrap_or(&path).display();
        let mut in_string = false;
        let mut test = false;
        for (k, line) in text.lines().enumerate() {
            // A file's own tests stand at its end.
            if test && line.starts_with("mod ") && line.ends_with('{') {
                break;
            }
            test = line == "#[cfg(test)]";
            if !in_string && line.trim_start().starts_with("//") {
                continue;
            }
            let chars: Vec<char> = line.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                let c = chars[i];
                if !in_string && c == '/' && chars.get(i + 1) == Some(&'/') {
                    break;
                }
                if !in_string && c == '\'' && chars.get(i + 2) == Some(&'\'') {
                    if !chars[i + 1].is_ascii() {
                        out.push((format!("{name}:{}", k + 1), chars[i + 1]));
                    }
                    i += 3;
                    continue;
                }
                if c == '\\' && in_string {
                    // An escape, "\u{2192}" too: the character it is.
                    let code: String = (chars[(i + 2).min(chars.len())..].iter())
                        .skip_while(|c| **c == '{')
                        .take_while(|c| c.is_ascii_hexdigit())
                        .collect();
                    if chars.get(i + 1) == Some(&'u')
                        && let Some(c) =
                            u32::from_str_radix(&code, 16).ok().and_then(char::from_u32)
                        && !c.is_ascii()
                    {
                        out.push((format!("{name}:{}", k + 1), c));
                    }
                    i += 2;
                    continue;
                }
                if c == '"' {
                    in_string = !in_string;
                } else if in_string && !c.is_ascii() {
                    out.push((format!("{name}:{}", k + 1), c));
                }
                i += 1;
            }
        }
    }
    out
}

/// The characters of `chars` without a glyph in egui's default fonts:
/// those drawn as the replacement glyph (as a private-use character, which
/// no font has). (`has_glyph` says no for every character of the first
/// font: it is the one giving the replacement glyph.)
pub fn missing_glyphs(chars: &[(String, char)]) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let font = egui::FontId::proportional(14.0);
    let mut out: Vec<String> = Vec::new();
    ctx.fonts_mut(|f| {
        let mut uv = |c: char| {
            let g = f.layout_no_wrap(c.to_string(), font.clone(), egui::Color32::WHITE);
            g.rows
                .first()
                .and_then(|r| r.glyphs.first())
                .map(|g| g.uv_rect)
        };
        let replacement = uv('\u{E000}');
        for (at, c) in chars {
            if uv(*c) == replacement {
                out.push(format!("{at}: {c} (U+{:04X})", *c as u32));
            }
        }
    });
    ctx.tex_manager().write().take_delta().clear();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Characters without a glyph that no window shows: where, and which.
    const NOT_SHOWN: [(&str, &str); 6] = [
        // What a command line writes.
        ("ohl-cli/", "→←"),
        ("ohl-foundation-cli/", "→"),
        ("ohl-structure-export/", "→"),
        ("ohl-line/rod.rs", "→"),
        // A character read, not written.
        ("ohl-drawing/dxf.rs", "⌀"),
        // Look-alike letters refused in names.
        ("ohl-server/lib.rs", "ԁԛԝ"),
    ];

    /// The characters of every program's, crate's and plugin's texts have a
    /// glyph: a report, a check or a message of any of them is shown in a
    /// window sooner or later.
    #[test]
    fn every_text_character_has_a_glyph() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let folders = |dir: std::path::PathBuf| -> Vec<std::path::PathBuf> {
            std::fs::read_dir(dir)
                .unwrap()
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_dir())
                .collect()
        };
        let mut crates = folders(root.join("crates"));
        for of in folders(root.join("apps"))
            .into_iter()
            .chain([root.join("plugins/codes"), root.join("plugins/examples")])
        {
            crates.extend(folders(of));
        }
        let mut chars = Vec::new();
        for dir in crates.iter().filter(|d| d.join("Cargo.toml").exists()) {
            let name = dir.file_name().unwrap().to_string_lossy();
            for (at, c) in literal_chars(&dir.join("src")) {
                let at = format!("{name}/{at}");
                if !(NOT_SHOWN.iter()).any(|(f, known)| at.starts_with(f) && known.contains(c)) {
                    chars.push((at, c));
                }
            }
        }
        assert!(crates.len() > 40 && chars.len() > 1000, "{}", crates.len());
        let missing = missing_glyphs(&chars);
        assert!(missing.is_empty(), "no glyph:\n{}", missing.join("\n"));
    }
}
