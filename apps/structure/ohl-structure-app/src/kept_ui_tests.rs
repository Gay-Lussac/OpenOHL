// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Kept details through their windows (2026-12-21): members kept with a name
//! are a file beside the structure; listed with the invented examples, the
//! one chosen is put down as a paste of it would. With `OHL_RENDER_PNG` set,
//! the pictures for the guide.

use egui_kittest::kittest::{NodeT, Queryable};
use ohl_structure_edit::Handle;

/// The windows' User guide buttons lead to their section.
#[test]
fn the_guide_button_leads_to_the_section() {
    let (page, anchor) = crate::kept_details::KEPT_PAGE;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs");
    let text = std::fs::read_to_string(root.join(format!("{page}.md"))).unwrap();
    assert!(ohl_ui::tool_window::has_heading(&text, anchor));
}

#[test]
fn members_kept_are_found_and_used_again() {
    let (mut h, dir) = crate::apply_ui_tests::open("kept");
    h.state_mut().selected = (0..4)
        .flat_map(|c| [format!("L1{c}"), format!("D1{c}"), format!("H2{c}")])
        .map(Handle::Member)
        .collect();
    h.step();
    h.state_mut().open_keep_window();
    h.run_steps(2);
    // No name yet: the button is greyed.
    assert!(h.get_by_label("Keep it").accesskit_node().is_disabled());
    {
        let w = h.state_mut().keep_window.as_mut().unwrap();
        w.name = "Second panel".into();
        w.description = "a panel of the invented body".into();
        w.tags = "panel, body".into();
    }
    h.run_steps(2);
    crate::tool_window_tests::window_shot(&mut h, "Keep as a detail", "keep-detail");
    h.get_by_label("Keep it").click();
    h.run_steps(2);
    let file = dir.join("Details/Second panel.ohlkd");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("tags = [\"panel\", \"body\"]"), "{text}");
    // The same name again is refused.
    h.state_mut().open_keep_window();
    h.state_mut().keep_window.as_mut().unwrap().name = "Second panel".into();
    h.run_steps(2);
    assert!(h.get_by_label("Keep it").accesskit_node().is_disabled());
    h.state_mut().keep_window = None;
    // Listed first, then the examples; searched; used.
    h.state_mut().open_use_window();
    h.run_steps(2);
    let found = &h.state().use_window.as_ref().unwrap().found;
    assert_eq!(found.len(), 4);
    assert!(!found[0].example && found[1..].iter().all(|f| f.example));
    assert!(found.iter().all(|f| f.kept.is_ok()));
    h.state_mut().use_window.as_mut().unwrap().chosen = Some(0);
    h.run_steps(2);
    crate::tool_window_tests::window_shot(&mut h, "Use a kept detail", "use-kept");
    h.state_mut().use_window.as_mut().unwrap().search = "peak".into();
    h.run_steps(2);
    assert!(h.query_by_label_contains("Second panel — ").is_none());
    assert!(
        h.query_by_label_contains("Peak (invented example)")
            .is_some()
    );
    h.state_mut().use_window.as_mut().unwrap().search.clear();
    h.run_steps(2);
    h.get_by_label("Use it").click();
    h.run_steps(3);
    assert!(h.state().use_window.is_none());
    assert!(h.state().paste_window.is_some());
    std::fs::remove_dir_all(dir).ok();
}
