// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Chapter 13 of the tutorial (working together): the project hosted by
//! this application, a second OHL-Design on the same computer that joins
//! with the invitation as "reviewer", its edit seen by the first and undone,
//! the server stopped. Goes on with the project of the chapters before.

use super::*;

use crate::tests::objects::use_tool;
use crate::tests::plugins_hosting::run_until;

/// The user names connected to the server, as `a` knows them.
fn people(a: &mut App) -> Vec<(String, ohl_session::Role)> {
    let Some(r) = a.ready() else {
        return Vec::new();
    };
    let remote = r.model.remote.as_ref();
    remote.map_or_else(Vec::new, |r| {
        r.peers.iter().map(|p| (p.user.clone(), p.role)).collect()
    })
}

/// Joined to the server and solved.
fn joined(a: &mut App) -> bool {
    a.ready()
        .is_some_and(|r| r.model.remote.is_some() && !r.model.cases.is_empty())
}

/// The People page alone as `name`.
fn shot_people(h: &mut Harness<'_, App>, name: &str) {
    h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::People, None));
    h.run_steps(8);
    shot(h, name);
}

/// The chapter, on the open project whose files are in `dir`.
pub(super) fn chapter(h: &mut Harness<'_, App>, dir: &std::path::Path) {
    let gpu = ohl_render::headless_device().is_ok();
    h.state_mut().joined_dir = dir.join("joined");
    // File › Host this project…: who may join, Start hosting.
    click(h, "File");
    click(h, "Host this project…");
    {
        let w = h.state_mut().host_window.as_mut().unwrap();
        assert_eq!((w.port, w.web), (4433, false));
        w.newcomers = Some(ohl_session::Role::Designer);
    }
    h.run();
    shot_of(h, "host-project", "Host this project");
    {
        // (Any free port, and this computer only: the tests run beside
        // each other.)
        let w = h.state_mut().host_window.as_mut().unwrap();
        w.port = 0;
        w.bind = std::net::IpAddr::from([127, 0, 0, 1]);
    }
    h.step();
    h.get_by_label("Start hosting").click();
    run_until(h, |a| {
        if let Some(e) = a.host_window.as_ref().and_then(|w| w.error.clone()) {
            panic!("hosting: {e}");
        }
        a.hosting.is_some() && joined(a)
    });
    h.run_steps(4);
    shot_people(h, "people-hosting");
    let invitation = {
        let server = h.state().hosting.as_ref().unwrap();
        server.invitation.to_string()
    };

    // The second OHL-Design, on the start page: Connect to…, the
    // invitation pasted, another user name.
    let mut builder = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .with_max_steps(64);
    if gpu {
        builder = builder.wgpu();
    }
    let second = dir.join("joined-second");
    let mut b = builder.build_eframe(move |cc| {
        let template = Sources {
            point_budget: 100_000,
            corridor: 60.0,
            ..Sources::default()
        };
        let mut app = App::empty(template, cc.wgpu_render_state.clone());
        app.joined_dir = second;
        app
    });
    b.run();
    click(&mut b, "Connect to…");
    {
        let w = b.state_mut().connect_window.as_mut().unwrap();
        w.invitation = invitation;
        w.user = "reviewer".into();
    }
    run_until(&mut b, |a| {
        a.connect_window.as_ref().unwrap().kind().is_some()
    });
    b.run_steps(3);
    shot_of(&mut b, "connect-to", crate::connect::TITLE);
    b.get_by_label("Connect").click();
    run_until(&mut b, joined);
    run_until(h, |a| people(a).len() == 2);
    let there = people(h.state_mut());
    let user = crate::files::user();
    assert!(there.contains(&("reviewer".into(), ohl_session::Role::Designer)));
    assert!(
        there.contains(&(user, ohl_session::Role::Admin)),
        "{there:?}"
    );

    // T5 clicked in the second window, its height typed in Properties 10 m
    // higher, Move: the first window has it, solved again.
    let height = |a: &mut App| {
        a.ready()
            .unwrap()
            .model
            .line
            .structure("T5")
            .unwrap()
            .position[2]
    };
    let before = height(h.state_mut());
    use_tool(
        &mut b,
        Tool::Select,
        Selection::Structure("T5".into()),
        None,
    );
    b.state_mut().show_tab(crate::app::Tab::Properties);
    b.run();
    let mut raised = above(&mut b, "T5", 0.0);
    raised[2] = 516.4;
    b.state_mut().ready().unwrap().edit_position = Some(("T5".into(), raised));
    b.run();
    click(&mut b, "Move");
    run_until(&mut b, |a| height(a) == 516.4);
    // Properties: the base raised, the ground where it was.
    b.get_by_label("516.400 m");
    b.get_by_label("506.411 m (base 9.989 m above)");
    run_until(h, |a| height(a) == 516.4);
    // What the reviewer has selected reaches the first window's People page
    // (sent at most twice a second).
    let selected = |a: &mut App| {
        let r = a.ready().unwrap().model.remote.as_ref().unwrap();
        r.peers
            .iter()
            .any(|p| p.user == "reviewer" && p.presence.selection == "structure T5")
    };
    let started = std::time::Instant::now();
    while !selected(h.state_mut()) {
        assert!(started.elapsed().as_secs() < 30, "the selection not shown");
        b.step();
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    b.run_steps(10);
    h.run_steps(10);
    shot(&mut b, "second-window");
    shot_people(h, "people-two");
    // Undone where it was made; the first window's own Undo would take
    // back its own last edit.
    click(&mut b, "Edit");
    // (The menu's, over the quick bar's button of the same name.)
    b.query_all_by_label_contains("Undo")
        .last()
        .unwrap()
        .click();
    b.run();
    run_until(h, |a| height(a) == before);

    // File › Stop hosting: asked first.
    click(h, "File");
    click(h, "Stop hosting");
    h.run_steps(3);
    shot_of(h, "stop-hosting", "Stop hosting");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Stop hosting")
        .click_accesskit();
    run_until(h, |a| {
        a.hosting.is_none() && a.ready().is_some_and(|r| r.model.remote.is_none())
    });
    // The project file has it all: T5 where it stood, the move and its undo
    // under the reviewer's name.
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.model.line.structure("T5").unwrap().position[2], before);
        let log = r.model.session().unwrap().log().unwrap();
        let theirs: Vec<&str> = (log.iter())
            .filter(|e| e.user == "reviewer")
            .map(|e| e.kind.as_str())
            .collect();
        assert_eq!(theirs, ["do", "undo"]);
    }
    run_until(&mut b, |a| {
        let r = a.ready().unwrap().model.remote.as_ref();
        r.is_none_or(|r| r.closed.is_some())
    });
}
