// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;

fn codes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/codes")
}

/// The plugin in `plugins/codes/<name>` if built, `None` to skip.
fn built(name: &str) -> Option<PathBuf> {
    let dir = codes().join(name);
    let m = ohl_plugins::Manifest::load(&dir).unwrap();
    if m.entry_path().is_file() {
        return Some(dir);
    }
    assert!(
        ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "design-code plugin not built: {}",
        m.entry_path().display()
    );
    eprintln!("skipping: {name} not built");
    None
}

fn example(host: &WasmHost, name: &str) -> Option<Generated> {
    let dir = built(name)?;
    let text = std::fs::read_to_string(dir.join("example-parameters.toml")).unwrap();
    // One compilation: the template is the example file, which reads.
    let mut plugin = host.load_code(&dir).unwrap();
    assert_eq!(plugin.describe().unwrap().parameters_template, text);
    let g = plugin.generate(&text).unwrap().unwrap();
    Some(
        Generated::check(
            name,
            g.weather_cases,
            g.load_cases,
            g.notes,
            g.clearance_presets,
        )
        .unwrap(),
    )
}

fn case<'a>(g: &'a Generated, name: &str) -> &'a ohl_weather::WeatherCase {
    g.weather
        .cases
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no weather case {name}"))
}

fn load<'a>(g: &'a Generated, name: &str) -> &'a ohl_loads::LoadCase {
    g.load_cases
        .cases
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no load case {name}"))
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-6 * expected.abs().max(1.0),
        "{actual} ≠ {expected}"
    );
}

#[test]
fn every_code_plugin_is_listed() {
    let found = list(&[codes()]);
    let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "asce-mop74",
            "csa-c22-3",
            "en50341",
            "go95",
            "iec60826",
            "nesc"
        ]
    );
    // A root that is a plugin directory lists itself; the same name
    // again is left out.
    assert_eq!(list(&[codes().join("nesc"), codes()]).len(), 6);
}

/// Every plugin's example parameters give cases that read; each
/// plugin refuses a broken file with its own error.
#[test]
fn every_example_generates() {
    let host = WasmHost::new().unwrap();
    for c in list(&[codes()]) {
        let Some(g) = example(&host, &c.name) else {
            continue;
        };
        assert!(!g.weather.cases.is_empty(), "{}", c.name);
        assert!(g.load_cases.cases.len() >= 2, "{}", c.name);
        assert!(!g.notes.is_empty(), "{}", c.name);
        assert!(g.weather_text.contains("design-code plugin"), "{}", c.name);
        // No clearance preset from these.
        assert!(g.presets.is_empty(), "{}", c.name);
        let e = generate(&host, &c.dir, "[project]\nname = 1").unwrap_err();
        assert!(e.contains(&format!("plugin {}", c.name)), "{e}");
        // No wind factors for structures from these (their
        // `structure-wind` stub gives none; built before it, none
        // either).
        let text = std::fs::read_to_string(c.dir.join("example-parameters.toml")).unwrap();
        let full = generate(&host, &c.dir, &text).unwrap();
        assert!(full.structure_wind.is_none(), "{}", c.name);
        assert!(full.structure_wind_note().contains("no wind factors"));
    }
}

/// A plugin's wind factors for structures: a `[wind]` table only,
/// read as the section library reads it, written as
/// `<plugin>-wind.ohlsec` (numbers invented).
#[test]
fn structure_wind_is_checked_and_written() {
    let text = "[wind]\nsource = \"invented\"\ndrag = { equal_angle = 2.0 }\n";
    let w = check_structure_wind("p", text).unwrap();
    assert_eq!(w.drag_of("equal_angle"), Some(2.0));
    for (bad, says) in [
        ("", "no [wind] table"),
        ("[wind]\ndrag = { angle = 2 }", "not a shape"),
        (
            "[wind]\n[[material]]\nid = \"s\"\nelasticity = \"210 GPa\"\n",
            "besides the [wind] table",
        ),
    ] {
        let e = check_structure_wind("p", bad).unwrap_err();
        assert!(e.contains("plugin p") && e.contains(says), "{e}");
    }
    let mut g = Generated::check(
        "p",
        "[[case]]\nname = \"w\"\ntemperature = \"10 °C\"\n".into(),
        "[[case]]\nname = \"l\"\nweather = \"w\"\n".into(),
        Vec::new(),
        Vec::new(),
    )
    .unwrap();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-io-wind-{}", std::process::id())),
    );
    assert_eq!(g.write_structure_wind(&dir).unwrap(), None);
    assert!(g.structure_wind_note().contains("no wind factors"));
    g.structure_wind = Some((text.to_owned(), w));
    let path = g
        .write_structure_wind(&dir.join("Sections"))
        .unwrap()
        .unwrap();
    assert_eq!(path.file_name().unwrap(), "p-wind.ohlsec");
    let lib = ohl_sections::SectionLibrary::load(path.parent().unwrap()).unwrap();
    assert_eq!(lib.wind.unwrap().source, "invented");
    assert!(g.structure_wind_note().contains("drag for 1 shape"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// EN 50341: the NNA's basic wind velocity replaces the general one;
/// q = c_e·½ρv_b²·G_c·C_c = 2.1 · ½·1.25·26² · 0.8 · 1.0 = 709.8 Pa;
/// partial factors on the load cases, 1/γ_M as strength.
#[test]
fn en50341_example_by_hand() {
    let host = WasmHost::new().unwrap();
    let Some(g) = example(&host, "en50341") else {
        return;
    };
    let wind = case(&g, "EN extreme wind");
    close(wind.wind_pressure.pascals(), 709.8);
    close(wind.temperature.celsius(), 10.0);
    // With ice: (0.6 v_b)², C_c 1.1: 709.8 · 0.36 · 1.1.
    let iw = case(&g, "EN ice with wind");
    close(iw.wind_pressure.pascals(), 709.8 * 0.36 * 1.1);
    close(iw.ice_load.unwrap().newtons_per_meter(), 15.0);
    let lc = load(&g, "EN 3a ice dominant with wind");
    // Across, the iced wires' pull at an angle takes γ_I 1.3, more than the
    // wind's 1.2 · 0.5 (2026-12-24; before, 0.6 for both); in EN 3b the
    // weight γ_G 1.0, not γ_I ψ_I = 1.3 · 0.4 = 0.52.
    close(lc.vertical, 1.3);
    close(lc.transverse, 1.3);
    close(lc.longitudinal, 1.3);
    let lc = load(&g, "EN 3b wind dominant with ice");
    close(lc.vertical, 1.0);
    close(lc.transverse, 1.2);
    close(lc.strength, 1.0 / 1.1);
    // The NNA's own case.
    assert_eq!(load(&g, "NNA wet snow").weather, "NNA heavy wet snow");
    assert!(g.notes.iter().any(|n| n.contains("wind.basic_velocity")));
}

/// NESC: the heavy district's 3.5 psf (invented) in pascals; extreme
/// wind 0.00256·k_z·G·C_f·V² psf.
#[test]
fn nesc_example_by_hand() {
    let host = WasmHost::new().unwrap();
    let Some(g) = example(&host, "nesc") else {
        return;
    };
    let psf = 4.448_221_615_260_5 / (0.3048 * 0.3048);
    let district = case(&g, "NESC district (heavy-example)");
    close(district.wind_pressure.pascals(), 3.5 * psf);
    close(district.ice_thickness.millimeters(), 0.4 * 25.4);
    close(district.temperature.celsius(), (5.0 - 32.0) / 1.8);
    let extreme = case(&g, "NESC extreme wind");
    close(
        extreme.wind_pressure.pascals(),
        0.00256 * 1.1 * 0.9 * 1.0 * 95.0 * 95.0 * psf,
    );
    let lc = load(&g, "NESC 250B district loading");
    close(lc.transverse, 1.75);
    close(lc.strength, 0.65);
}

/// The Swiss LeV plugin, kept apart from the public code: the private
/// plugin of `local-data/check` when this checkout has it (else the
/// test is skipped, even when the plugin tests are required; required
/// to be built when the folder is there).
fn lev_plugin() -> Option<PathBuf> {
    let Some(dir) =
        ohl_core::env::private_plugin(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
    else {
        eprintln!("skipping: no private plugin");
        return None;
    };
    let m = ohl_plugins::Manifest::load(&dir).unwrap();
    if m.entry_path().is_file() {
        return Some(dir);
    }
    assert!(
        ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "design-code plugin not built: {}",
        m.entry_path().display()
    );
    None
}

/// The Swiss LeV plugin (when this checkout has it): its example
/// generates load cases and the two clearance presets, each checked,
/// solved by finite elements with the wind from both sides.
#[test]
fn lev_example_generates_clearance_presets() {
    let Some(dir) = lev_plugin() else {
        return;
    };
    let host = WasmHost::new().unwrap();
    let text = std::fs::read_to_string(dir.join("example-parameters.toml")).unwrap();
    let g = generate(&host, &dir, &text).unwrap();
    assert!(g.load_cases.cases.len() >= 2);
    let measures: Vec<Measure> = g.presets.iter().map(|p| p.measure).collect();
    assert_eq!(measures, [Measure::Vertical, Measure::Radial]);
    for p in &g.presets {
        let check = p.rules.check.as_ref().unwrap();
        assert_eq!(check.method, Some(ohl_line::condition::Method::Fe));
        assert_eq!(check.search_distance, Some(30.0));
        assert_eq!(p.rules.wind.unwrap().sides, ohl_clearance::WindSides::Both);
        assert_eq!(p.weather.cases.len(), 3, "{}", p.weather_text);
        assert!(!p.rules.rules.is_empty());
    }
}

/// The Swiss LeV plugin's rule presets (when this checkout has it and
/// it is built with the `rule-presets` export): read through the
/// interface and checked as rule files; their ground rules at least
/// the law's ground clearance of a span line, 7.5 m + 0.01 m/kV:
/// 11.3 m at 380 kV, 7.5 m for an earth wire (0 kV).
#[test]
fn lev_rule_presets_load() {
    let Some(dir) = lev_plugin() else {
        return;
    };
    let host = WasmHost::new().unwrap();
    if !host.load_code(&dir).unwrap().has_rule_presets() {
        eprintln!("skipping: the private plugin has no rule-presets");
        return;
    }
    let text = std::fs::read_to_string(dir.join("example-parameters.toml")).unwrap();
    let list = rule_presets(&host, &dir, &text).unwrap();
    // The presets offered combine the law's with a utility's practice
    // (the stricter governs, decided 2026-10-21): their ground rules are
    // at least the law's for a span line.
    let ground: Vec<&ohl_clearance::Rule> = list
        .iter()
        .flat_map(|p| &p.rules.rules)
        .filter(|r| r.target == ohl_clearance::rules::Target::Ground)
        .collect();
    assert!(!ground.is_empty(), "no ground rule in the presets");
    let most = |kv: Option<f64>| {
        ground
            .iter()
            .filter_map(|r| r.required(kv, 0.0).vertical)
            .fold(0.0f64, f64::max)
    };
    assert!(most(Some(380.0)) >= 11.3 - 1e-9, "{}", most(Some(380.0)));
    assert!(most(None) >= 7.5 - 1e-9, "{}", most(None));
    assert!(list.iter().any(|p| p.weather.is_some()));
    // Without a parameter file: its built-in values, said in each
    // preset's description.
    let bare = rule_presets(&host, &dir, "").unwrap();
    assert!(!bare.is_empty());
    assert!(
        bare.iter()
            .all(|p| p.description.contains("No parameter file chosen")),
        "{:?}",
        bare.iter().map(|p| &p.description).collect::<Vec<_>>()
    );
}

/// The other codes' first wind cases, by hand from their examples.
#[test]
fn other_examples_by_hand() {
    let host = WasmHost::new().unwrap();
    if let Some(g) = example(&host, "iec60826") {
        // ½·τ·μ·(K_R·V_R)² · C_xc · G_c · G_L
        let q0 = 0.5 * 1.0 * 1.225 * (1.0 * 30.0f64).powi(2);
        close(
            case(&g, "IEC wind").wind_pressure.pascals(),
            q0 * 1.0 * 1.9 * 0.95,
        );
    }
    if let Some(g) = example(&host, "asce-mop74") {
        // Q·k_z·K_zt·V²·G·C_f
        close(
            case(&g, "MOP 74 extreme wind").wind_pressure.pascals(),
            0.613 * 1.1 * 1.0 * 40.0 * 40.0 * 0.85 * 1.0,
        );
        // Ice with concurrent wind: one factor across for the wind and the
        // iced wires' pull at an angle, the larger (2026-12-24; before, the
        // concurrent wind's alone, 1.0 for 1.4).
        let dir = codes().join("asce-mop74");
        let text = std::fs::read_to_string(dir.join("example-parameters.toml")).unwrap();
        assert!(text.contains("\nice = 1.0"));
        let g = generate(&host, &dir, &text.replace("\nice = 1.0", "\nice = 1.4")).unwrap();
        close(load(&g, "MOP 74 ice with concurrent wind").transverse, 1.4);
    }
    if let Some(g) = example(&host, "csa-c22-3") {
        close(
            case(&g, "CSA zone (heavy-example)")
                .ice_thickness
                .millimeters(),
            11.0,
        );
        close(load(&g, "CSA zone loading").vertical, 1.4);
    }
    if let Some(g) = example(&host, "go95") {
        // 1000 ft is above the 800 ft (invented) limit: the heavy
        // district.
        let psf = 4.448_221_615_260_5 / (0.3048 * 0.3048);
        close(
            case(&g, "GO 95 heavy-example loading")
                .wind_pressure
                .pascals(),
            5.0 * psf,
        );
        close(load(&g, "GO 95 at replacement").strength, 1.0 / 1.4);
    }
}

#[test]
fn outputs_are_checked() {
    let w = "format = \"ohl-weather-cases\"\nversion = 1\n[[case]]\nname = \"a\"\ntemperature = \"5 °C\"\n";
    let l = |weather: &str| {
        format!(
            "format = \"ohl-load-cases\"\nversion = 1\n[[case]]\nname = \"x\"\nweather = \"{weather}\"\n"
        )
    };
    assert!(Generated::check("p", w.into(), l("a"), vec![], vec![]).is_ok());
    let e = Generated::check("p", w.into(), l("b"), vec![], vec![]).unwrap_err();
    assert!(e.contains("no weather case \"b\""), "{e}");
    assert!(Generated::check("p", "x = ".into(), l("a"), vec![], vec![]).is_err());
}

/// Clearance presets: the rule file read, a rule of the window's
/// measure, the weather cases its rules name among the preset's; an
/// error names the file. Written as `<plugin>-<name>.ohlr / .ohlwc`.
#[test]
fn clearance_presets_are_checked() {
    let w = "format = \"ohl-weather-cases\"\nversion = 1\n[[case]]\nname = \"a\"\ntemperature = \"5 °C\"\n";
    let l = "format = \"ohl-load-cases\"\nversion = 1\n[[case]]\nname = \"x\"\nweather = \"a\"\n";
    let hot = "format = \"ohl-weather-cases\"\nversion = 1\n[[case]]\nname = \"hot\"\ntemperature = \"80 °C\"\n";
    let rules = |body: &str| {
        format!(
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"p\"\n\
                 [check]\nmethod = \"fe\"\nsearch_distance = \"30 m\"\n\
                 [[rule]]\nname = \"r\"\ntarget = \"points\"\nclasses = [6]\n{body}"
        )
    };
    let preset = |measure, body: &str| ClearancePreset {
        name: "vertical one".into(),
        measure,
        rules: rules(body),
        weather_cases: hot.into(),
    };
    let run = |presets: Vec<ClearancePreset>| {
        Generated::check("code", w.into(), l.into(), vec![], presets)
    };
    let good =
        "vertical = \"7 m\"\nvertical_band = \"3 m\"\nvoltages = [380.0]\ncases = [\"hot\"]\n";
    let g = run(vec![preset(ClearanceMeasure::Vertical, good)]).unwrap();
    assert_eq!(g.presets[0].measure, Measure::Vertical);
    assert_eq!(g.presets[0].rules.rules[0].vertical_band, 3.0);
    // No rule of the window's measure.
    let e = run(vec![preset(ClearanceMeasure::Radial, good)]).unwrap_err();
    assert!(
        e.contains("code-vertical-one.ohlr") && e.contains("no rule with a radial"),
        "{e}"
    );
    // A weather case not in the preset.
    let e = run(vec![preset(
        ClearanceMeasure::Vertical,
        "vertical = \"7 m\"\ncases = [\"cold\"]\n",
    )])
    .unwrap_err();
    assert!(e.contains("no weather case \"cold\""), "{e}");
    // A broken rule file.
    let e = run(vec![preset(
        ClearanceMeasure::Vertical,
        "vertical = \"x\"\n",
    )])
    .unwrap_err();
    assert!(e.contains("code-vertical-one.ohlr"), "{e}");
    // Twice.
    let e = run(vec![
        preset(ClearanceMeasure::Vertical, good),
        preset(ClearanceMeasure::Vertical, good),
    ])
    .unwrap_err();
    assert!(e.contains("twice"), "{e}");
    // Written as files.
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-presets-{}", std::process::id())),
    );
    let files = g
        .write_presets(&dir.join("rules"), &dir.join("weather"))
        .unwrap();
    assert!(files[0].0.ends_with("rules/code-vertical-one.ohlr"));
    assert!(RuleSet::load(&files[0].0).is_ok());
    assert!(WeatherCases::load(&files[0].1).is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A test plugin in `plugins/tests/<name>` if built, `None` to skip.
fn test_plugin(name: &str) -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/tests")
        .join(name);
    let m = ohl_plugins::Manifest::load(&dir).unwrap();
    if m.entry_path().is_file() {
        return Some(dir);
    }
    assert!(
        ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "test plugin not built: {}",
        m.entry_path().display()
    );
    eprintln!("skipping: {name} not built");
    None
}

/// A plugin with the `rule-presets` export gives its preset (checked,
/// with its requirements by voltage), at generation too; its own
/// error comes back as such.
#[test]
fn a_plugin_gives_rule_presets() {
    let Some(dir) = test_plugin("code-presets") else {
        return;
    };
    let host = WasmHost::new().unwrap();
    assert!(host.load_code(&dir).unwrap().has_rule_presets());
    let list = rule_presets(&host, &dir, "").unwrap();
    assert_eq!(list.len(), 2);
    // Its vegetation preset: classes 42 and 43, no rule, two cases.
    let trees = &list[1];
    let v = trees.rules.vegetation.as_ref().unwrap();
    assert_eq!(v.classes, [42, 43]);
    assert_eq!(v.clearance.as_ref().unwrap().at(220.0), Ok(7.0));
    assert!(trees.rules.rules.is_empty());
    let names: Vec<&str> = trees
        .weather
        .as_ref()
        .unwrap()
        .cases
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["max temperature", "Test warm wind"]);
    let p = &list[0];
    assert_eq!(p.name, "ground");
    // 6 m + 0.01 m/kV · 380 kV = 9.8 m; crossings at 220 kV: the
    // 420 kV row, 4.5 m.
    let ground = &p.rules.rules[0];
    assert!((ground.required(Some(380.0), 0.0).vertical.unwrap() - 9.8).abs() < 1e-12);
    assert_eq!(
        p.rules.rules[1].required(Some(220.0), 0.0).radial,
        Some(4.5)
    );
    assert_eq!(p.weather.as_ref().unwrap().cases[0].name, "Test hot");
    let e = rule_presets(&host, &dir, "fail = true").unwrap_err();
    assert!(
        e.contains("plugin code-presets: the parameter file asks to fail"),
        "{e}"
    );
    let g = generate(&host, &dir, "").unwrap();
    assert_eq!(g.rule_presets.len(), 2);
}

/// Plugins built before the optional exports (the plain `code-plugin`
/// world) and the example codes (their stubs) load and generate as
/// before and give no rule presets.
#[test]
fn old_plugins_give_no_rule_presets() {
    let host = WasmHost::new().unwrap();
    if let Some(dir) = test_plugin("code-old") {
        let mut p = host.load_code(&dir).unwrap();
        assert!(!p.has_rule_presets() && !p.has_structure_wind());
        assert_eq!(p.describe().unwrap().name, "code-old");
        let g = generate(&host, &dir, "").unwrap();
        assert_eq!(g.weather.cases[0].name, "Old");
        assert!(g.rule_presets.is_empty() && g.structure_wind.is_none());
        assert!(rule_presets(&host, &dir, "").unwrap().is_empty());
    }
    if let Some(dir) = built("en50341") {
        assert!(host.load_code(&dir).unwrap().has_rule_presets());
        assert!(rule_presets(&host, &dir, "").unwrap().is_empty());
    }
}

/// Rule presets: any target, requirements by voltage, weather cases
/// optional (but every case a rule names among them), names unique;
/// written as `<plugin>-rules-<name>`.
#[test]
fn rule_presets_are_checked() {
    let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"p\"\n";
    let preset = |name: &str, rules: &str, weather: &str| RulePreset {
        name: name.into(),
        description: "test".into(),
        rules: format!("{head}{rules}"),
        weather_cases: weather.into(),
    };
    let ground = "[[rule]]\nname = \"g\"\ntarget = \"ground\"\n\
                      vertical = { base = \"7 m\", per_kv = \"0.01 m\", above_kv = 0 }\n";
    let wires = "[[rule]]\nname = \"x\"\ntarget = \"other_lines\"\n\
                     radial = { by_voltage = [[150, \"3 m\"], [420, \"4 m\"]] }\ncases = [\"hot\"]\n";
    let hot = "format = \"ohl-weather-cases\"\nversion = 1\n\
                   [[case]]\nname = \"hot\"\ntemperature = \"40 °C\"\n";
    let ok = check_rule_presets(
        "code",
        vec![
            preset("ground", ground, ""),
            preset("crossings", wires, hot),
        ],
    )
    .unwrap();
    assert_eq!(ok.len(), 2);
    assert!(ok[0].weather.is_none());
    assert_eq!(
        ok[0].rules.rules[0].required(Some(220.0), 0.0).vertical,
        Some(9.2)
    );
    // A case named but not given.
    let e = check_rule_presets("code", vec![preset("c", wires, "")]).unwrap_err();
    assert!(e.contains("no weather case \"hot\""), "{e}");
    let e = check_rule_presets("code", vec![preset("e", "", "")]).unwrap_err();
    assert!(e.contains("no rule"), "{e}");
    // A preset of the wire tension check alone: accepted, its case given.
    let tension = "[[tension_rule]]\nname = \"Iced\"\ncases = [\"iced\"]\nfactor = 0.5\n";
    let iced = "format = \"ohl-weather-cases\"\nversion = 1\nname = \"W\"\n\n[[case]]\nname = \"iced\"\ntemperature = \"0 °C\"\nice_load = \"20 N/m\"\n";
    let only_tension = check_rule_presets("code", vec![preset("t", tension, iced)]).unwrap();
    assert_eq!(only_tension[0].rules.tension_rules.len(), 1);
    // One of the string check alone too (2026-10-24).
    let strings = "checks = [\"strings\"]\n[[string_rule]]\nname = \"Swing\"\n\
                       strings = \"suspension\"\nmax_swing_across_deg = 55.0\n";
    let only_strings = check_rule_presets("code", vec![preset("s", strings, "")]).unwrap();
    assert_eq!(only_strings[0].rules.string_rules.len(), 1);
    assert!(
        only_strings[0]
            .rules
            .is_for(ohl_clearance::rules::PresetCheck::Strings)
    );
    let e = check_rule_presets(
        "code",
        vec![preset("g", ground, ""), preset("g", ground, "")],
    )
    .unwrap_err();
    assert!(e.contains("twice"), "{e}");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-rule-presets-{}", std::process::id())),
    );
    let files = write_rule_presets("code", &ok, &dir, &dir).unwrap();
    assert!(files[0].0.ends_with("code-rules-ground.ohlr"));
    assert!(files[0].1.is_none());
    assert!(WeatherCases::load(files[1].1.as_ref().unwrap()).is_ok());
    assert_eq!(RuleSet::load(&files[0].0).unwrap(), ok[0].rules);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A preset of the vegetation check: a `[vegetation]` table (and its
/// `[wind]`) without rules, its weather cases — what a design-code
/// plugin returns for it (invented test values; the classes 42 and 43
/// of a scheme's medium and high vegetation).
#[test]
fn a_vegetation_preset_is_a_rule_preset_with_a_vegetation_table() {
    let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"Danger trees\"\n";
    let rules = format!(
        "{head}[wind]\nsteps = true\nstep = \"100 Pa\"\n\n[vegetation]\nclasses = [42, 43]\n\
             clearance = {{ by_voltage = [[0, \"2.5 m\"], [220, \"7 m\"], [380, \"9 m\"]] }}\n\
             root_ball = 0.05\nfall_allowance = \"2 m\"\nmax_base_ground_distance = \"5 m\"\n\
             search_distance = \"50 m\"\n"
    );
    let cases = "format = \"ohl-weather-cases\"\nversion = 1\n\
                     [[case]]\nname = \"hot\"\ntemperature = \"80 °C\"\n";
    let ok = check_rule_presets(
        "code",
        vec![RulePreset {
            name: "trees".into(),
            description: "test".into(),
            rules: rules.clone(),
            weather_cases: cases.into(),
        }],
    )
    .unwrap();
    let v = ok[0].rules.vegetation.as_ref().unwrap();
    assert_eq!(v.classes, [42, 43]);
    assert_eq!(v.root_ball, Some(0.05));
    assert_eq!(
        v.fall_allowance,
        Some(ohl_clearance::rules::Requirement::Fixed(2.0))
    );
    assert_eq!(v.max_base_ground_distance, Some(5.0));
    assert_eq!(v.search_distance, Some(50.0));
    assert_eq!(v.clearance.as_ref().unwrap().at(380.0), Ok(9.0));
    assert!(ok[0].rules.rules.is_empty());
    assert_eq!(ok[0].rules.wind.unwrap().step, 100.0);
    // Written and read back the same.
    assert_eq!(RuleSet::parse(&ok[0].rules.to_toml()).unwrap(), ok[0].rules);
    // An unknown key: refused, as every rule file.
    let bad = rules.replace("root_ball", "root_bal");
    assert!(
        check_rule_presets(
            "code",
            vec![RulePreset {
                name: "trees".into(),
                description: String::new(),
                rules: bad,
                weather_cases: String::new(),
            }],
        )
        .is_err()
    );
}
