// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The network windows against their help (the help review's batch V1,
//! decided 2026-12-06: "Unless it's very critical go ahead with
//! recommendations"): every window's **Title: user guide ↗** opens its own
//! page at a section that is a heading of it — Host this project, the
//! People and Roles pages, Pick a working set, Import bundle here;
//! the Working set window in `network.rs` (it needs a network's server).
//! With `OHL_RENDER_PNG` naming a folder (and a GPU) each is rendered as a
//! user sees it (`<name>.png`, the window or page alone) with the controls
//! it shows, read from its accessibility tree (`<name>-controls.txt`), to
//! count them against the page; the People and Roles pages of a hosted
//! project with a second user joined. Made as `USER=tester`.

use super::*;

use egui_kittest::kittest::NodeT;

/// Clicks **`title`: user guide ↗** in `h` and checks what it opened.
pub(super) fn opens(h: &mut Harness<'_, App>, title: &str, guide: (&str, &str)) {
    let label = format!("{title}: user guide ↗");
    h.get_by_label(&label).scroll_to_me();
    h.run();
    h.get_by_label(&label).click_accesskit();
    h.run();
    let ctx = h.ctx.clone();
    opened(&ctx, title, guide);
}

/// A bundle of the synthetic project's line `main` written beside it
/// (committed first: a bundle carries revisions).
fn bundle_of(r: &mut crate::app::Ready) -> PathBuf {
    r.model
        .project_op(
            "committed",
            ohl_server::Op::Commit {
                message: "start".into(),
            },
        )
        .unwrap();
    let file = r.model.sources.file.with_extension("bundle.json");
    crate::offline_copy::export_to(&r.model, "main", &file).unwrap();
    file
}

/// A window of the batch: its name, title, and how it is opened on the
/// synthetic line (no server).
struct Shot {
    name: &'static str,
    title: &'static str,
    guide: (&'static str, &'static str),
    open: fn(&mut Harness<'_, App>),
}

const SHOTS: &[Shot] = &[
    Shot {
        name: "host-this-project",
        title: "Host this project",
        guide: crate::remote::HOST_GUIDE,
        open: |h| h.state_mut().host_window = Some(Default::default()),
    },
    Shot {
        name: "pick-a-working-set",
        title: "Pick a working set",
        guide: crate::network_window::PICK_GUIDE,
        open: |h| {
            let mut w = super::connect::window("", "tester");
            w.network = crate::network_window::JoinNetworkWindow::sample();
            h.state_mut().connect_window = Some(w);
        },
    },
    Shot {
        name: "import-bundle",
        title: "Import bundle",
        guide: crate::offline_copy::IMPORT_GUIDE,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let file = bundle_of(r);
            crate::offline_copy::open(r, file);
        },
    },
    Shot {
        name: "roles-page-alone",
        title: "Roles",
        guide: crate::remote::ROLES_GUIDE,
        open: |h| {
            h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::Roles, None));
        },
    },
    Shot {
        name: "people-page-alone",
        title: "People",
        guide: crate::remote::PEOPLE_GUIDE,
        open: |h| {
            h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::People, None));
        },
    },
];

/// Each network window's **user guide ↗** opens its own section of the
/// manual (a heading of the page it names).
#[test]
fn each_network_window_opens_its_own_section() {
    for shot in SHOTS {
        let model = synthetic_project(&format!("v1-guide-{}", shot.name));
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 950.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        (shot.open)(&mut h);
        h.run_steps(4);
        opens(&mut h, shot.title, shot.guide);
    }
}

/// The rectangle of a page of the dock holding **`title`: user guide ↗**:
/// the first of the button's containers at least 400 × 150 points.
pub(super) fn page_rect(h: &Harness<'_, App>, title: &str) -> Option<egui::Rect> {
    let ppp = h.ctx.pixels_per_point();
    let label = format!("{title}: user guide ↗");
    let n = h.query_by_label(&label)?;
    let mut a = n.accesskit_node();
    loop {
        a = a.parent()?;
        if let Some(b) = a.bounding_box() {
            let r = egui::Rect::from_min_max(
                egui::pos2(b.x0 as f32 / ppp, b.y0 as f32 / ppp),
                egui::pos2(b.x1 as f32 / ppp, b.y1 as f32 / ppp),
            );
            if r.width() >= 400.0 && r.height() >= 150.0 {
                return Some(r);
            }
        }
    }
}

/// Saves what `h` shows of `title` (its window, else its page) as
/// `<name>.png` in `dir`, with its controls in `<name>-controls.txt`.
fn save(h: &mut Harness<'_, App>, dir: &Path, name: &str, title: &str, size: egui::Vec2) {
    h.event(egui::Event::PointerGone);
    h.run_steps(2);
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / size.x;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let rect = page_rect(h, title)
        .filter(|_| matches!(title, "People" | "Roles"))
        .or_else(|| super::tool_shots::window_rect(h, title).filter(|r| r.area() > 20_000.0));
    let (image, rect) = match rect {
        Some(r) => (super::tool_shots::crop(&image, r, ppp), r),
        None => (image, screen),
    };
    crate::write_png(
        &dir.join(format!("{name}.png")),
        image.width(),
        image.height(),
        image.as_raw(),
    )
    .unwrap();
    std::fs::write(dir.join(format!("{name}-controls.txt")), controls(h, rect)).unwrap();
}

/// Every window of the batch as a PNG and its controls in
/// `OHL_RENDER_PNG` (made as `USER=tester`); then the People and Roles
/// pages of a project this application hosts, a second user joined.
#[test]
fn network_windows_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    let wanted = |name: &str| {
        only.as_deref()
            .is_none_or(|o| o.split(',').any(|x| x == name))
    };
    let size = egui::vec2(1400.0, 950.0);
    for shot in SHOTS {
        if !wanted(shot.name) {
            continue;
        }
        let model = synthetic_project(&format!("v1-shots-{}", shot.name));
        let mut h = Harness::builder()
            .with_size(size)
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        h.run();
        (shot.open)(&mut h);
        h.run_steps(8);
        save(&mut h, &dir, shot.name, shot.title, size);
    }
    if !wanted("people-page") {
        return;
    }
    // Hosted: this application's server, joined by itself (tester, the
    // project's admin) and by a second application as bob (a newcomer:
    // a viewer).
    let model = synthetic_project("v1-shots-hosted");
    let file = model.sources.file.clone();
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu()
        .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    {
        let app = h.state_mut();
        app.joined_dir = file.parent().unwrap().join("joined");
        app.template.user = Some("tester".into());
        app.file_action = Some(crate::files::FileAction::Host);
    }
    h.step();
    {
        let w = h.state_mut().host_window.as_mut().unwrap();
        w.port = 0;
        w.bind = std::net::IpAddr::from([127, 0, 0, 1]);
    }
    h.step();
    h.get_by_label("Start hosting").click();
    run_until(&mut h, |a| {
        if let Some(e) = a.host_window.as_ref().and_then(|w| w.error.clone()) {
            panic!("hosting: {e}");
        }
        a.hosting.is_some()
            && a.ready()
                .is_some_and(|r| r.model.remote.is_some() && !r.model.cases.is_empty())
    });
    let mut general = h.state().hosting.as_ref().unwrap().invitation.clone();
    general.address = format!(
        "127.0.0.1:{}",
        h.state().hosting.as_ref().unwrap().local_addr.port()
    );
    let mut bob = App::empty(Sources::default(), None);
    bob.joined_dir = file.parent().unwrap().join("joined-bob");
    bob.connect_window = Some(super::connect::window(&general.to_string(), "bob"));
    let mut b = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_eframe(|_| bob);
    super::connect::press(&mut b);
    run_until(&mut b, |a| {
        a.ready()
            .is_some_and(|r| r.model.remote.is_some() && !r.model.cases.is_empty())
    });
    run_until(&mut h, |a| {
        a.ready()
            .unwrap()
            .model
            .remote
            .as_ref()
            .unwrap()
            .peers
            .len()
            == 2
    });
    h.state_mut()
        .ready()
        .unwrap()
        .model
        .remote
        .as_mut()
        .unwrap()
        .invite_name = "carla".into();
    for (tab, title, name) in [
        (crate::app::Tab::People, "People", "people-page"),
        (crate::app::Tab::Roles, "Roles", "roles-page"),
    ] {
        h.state_mut().ready().unwrap().open_page = Some((tab, None));
        h.run_steps(8);
        save(&mut h, &dir, name, title, size);
    }
    // 2026-12-08: the plugin set — an invented plugin required that this
    // computer has not installed: the host itself works read-only, said in
    // red on the People page.
    h.state_mut()
        .ready()
        .unwrap()
        .model
        .remote
        .as_mut()
        .unwrap()
        .plugin_change = Some(ohl_server::PluginChange::Require {
        name: "code-example".into(),
        version: "1.2.0".into(),
        hash: "1a".repeat(32),
    });
    h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::People, None));
    run_until(&mut h, |a| {
        a.ready()
            .and_then(|r| r.model.remote.as_ref())
            .and_then(|r| r.plugins.as_ref())
            .is_some_and(|s| s.read_only.is_some())
    });
    h.run_steps(8);
    save(&mut h, &dir, "people-plugins", "People", size);
    // V1-1: File › Close while hosting asks first, naming bob.
    h.state_mut().file_action = Some(crate::files::FileAction::Close);
    h.run_steps(6);
    save(&mut h, &dir, "stop-hosting", "Stop hosting", size);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    drop(b);
    stop_hosting(&mut h);
}

/// File › Stop hosting, confirmed in the Stop hosting window.
fn stop_hosting(h: &mut Harness<'_, App>) {
    h.state_mut().file_action = Some(crate::files::FileAction::Leave);
    h.run_steps(3);
    // Pressed by its id, not by a pointer at where it was drawn: the
    // window names who is connected, so its buttons move when the
    // server's word that someone left arrives between the frame the
    // button was found in and the frame of the press.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Stop hosting")
        .click_accesskit();
    let started = std::time::Instant::now();
    while h.state().hosting.is_some() {
        if started.elapsed() > std::time::Duration::from_secs(30) {
            let a = h.state();
            panic!(
                "still hosting after Stop hosting: asking {:?}, discard {:?}, file action {:?}, \
                 buttons {:?}",
                a.confirm_stop_hosting
                    .as_ref()
                    .map(|c| format!("{:?}", c.0)),
                a.confirm_discard.as_ref().map(|c| format!("{c:?}")),
                a.file_action.as_ref().map(|c| format!("{c:?}")),
                h.query_all_by_role(egui::accesskit::Role::Button)
                    .map(|n| format!("{:?}", n.accesskit_node().label()))
                    .collect::<Vec<_>>(),
            );
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Help review V1-1 and V1-3 (decided 2026-12-07: "go ahead with
/// recommendations"): while hosting, Close, Open and Stop hosting ask
/// first, naming who is connected — Escape and Cancel keep hosting —;
/// and a join keeps the copy of the last join beside it, under a dated
/// name, when it was worked on offline (never when it holds just what
/// the server gave it).
#[test]
fn hosting_stops_only_when_asked_and_offline_work_is_kept() {
    let model = synthetic_project("v1-followups-host");
    let file = model.sources.file.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    {
        let app = h.state_mut();
        app.joined_dir = file.parent().unwrap().join("joined");
        app.template.user = Some("tester".into());
        app.file_action = Some(crate::files::FileAction::Host);
    }
    h.step();
    {
        let w = h.state_mut().host_window.as_mut().unwrap();
        w.port = 0;
        w.bind = std::net::IpAddr::from([127, 0, 0, 1]);
    }
    h.step();
    h.get_by_label("Start hosting").click();
    run_until(&mut h, |a| {
        if let Some(e) = a.host_window.as_ref().and_then(|w| w.error.clone()) {
            panic!("hosting: {e}");
        }
        a.hosting.is_some()
            && a.ready()
                .is_some_and(|r| r.model.remote.is_some() && !r.model.cases.is_empty())
    });
    let mut general = h.state().hosting.as_ref().unwrap().invitation.clone();
    general.address = format!(
        "127.0.0.1:{}",
        h.state().hosting.as_ref().unwrap().local_addr.port()
    );
    // Bob joins with the general invitation (a newcomer: a viewer), then
    // with his personal one (a user of the project now).
    let mut personal = h.state().hosting.as_ref().unwrap().invitation_for("bob");
    personal.address = general.address.clone();
    let bob_dir = file.parent().unwrap().join("joined-bob");
    let _ = std::fs::remove_dir_all(&bob_dir);
    let bob_file = crate::remote::joined_file(&bob_dir, &general, "bob");
    let joins = std::cell::Cell::new(0);
    let join_bob = || {
        let mut bob = App::empty(Sources::default(), None);
        bob.joined_dir = bob_dir.clone();
        let invitation = if joins.replace(joins.get() + 1) == 0 {
            &general
        } else {
            &personal
        };
        bob.connect_window = Some(super::connect::window(&invitation.to_string(), "bob"));
        let mut b = Harness::builder()
            .with_size(egui::vec2(1000.0, 700.0))
            .build_eframe(|_| bob);
        super::connect::press(&mut b);
        run_until(&mut b, |a| {
            if let Some(e) = a.connect_window.as_ref().and_then(|w| w.error.clone()) {
                panic!("joining: {e}");
            }
            if let Some(e) = a.failed() {
                panic!("opening the joined copy: {e}");
            }
            a.ready()
                .is_some_and(|r| r.model.remote.is_some() && !r.model.cases.is_empty())
        });
        b
    };
    let mut b = join_bob();
    let peers = |h: &mut Harness<'_, App>| {
        h.state_mut()
            .ready()
            .unwrap()
            .model
            .remote
            .as_ref()
            .unwrap()
            .peers
            .len()
    };
    run_until(&mut h, |a| {
        a.ready()
            .unwrap()
            .model
            .remote
            .as_ref()
            .unwrap()
            .peers
            .len()
            == 2
    });
    assert_eq!(peers(&mut h), 2);
    // V1-1: Close asks, naming bob; Escape keeps hosting.
    h.state_mut().file_action = Some(crate::files::FileAction::Close);
    h.run_steps(3);
    assert!(h.state().confirm_stop_hosting.is_some());
    assert!(h.query_by_label("• bob (viewer)").is_some(), "bob named");
    assert!(h.query_by_label("Stop hosting and close").is_some());
    // Its user guide ↗ opens its own section (stepped: a hosted
    // project's frames never settle).
    h.get_by_label("Stop hosting: user guide ↗")
        .click_accesskit();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    opened(
        &ctx,
        "Stop hosting",
        crate::app::stop_hosting::STOP_HOSTING_GUIDE,
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().confirm_stop_hosting.is_none());
    assert!(h.state().hosting.is_some(), "Escape keeps hosting");
    assert!(
        h.state_mut()
            .ready()
            .is_some_and(|r| r.model.remote.is_some()),
        "the hosted project still open"
    );
    // Open asks too; Cancel keeps hosting.
    h.state_mut().file_action = Some(crate::files::FileAction::Open(Some(file.clone())));
    h.run_steps(3);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(h.state().hosting.is_some(), "Cancel keeps hosting");
    // V1-3: bob closes his copy (noted beside it) and joins again —
    // nothing kept: it held just what the server gave it.
    b.state_mut().file_action = Some(crate::files::FileAction::Close);
    b.run_steps(3);
    drop(b);
    assert!(crate::joined_copy::note_path(&bob_file).is_file());
    let kept = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.to_string_lossy().contains("-kept-"))
            .collect()
    };
    let mut b = join_bob();
    assert!(
        b.state_mut()
            .ready()
            .unwrap()
            .model
            .remote
            .as_ref()
            .unwrap()
            .kept
            .is_none()
    );
    assert!(
        kept(&bob_dir).is_empty(),
        "nothing kept: {:?}",
        kept(&bob_dir)
    );
    b.state_mut().file_action = Some(crate::files::FileAction::Close);
    b.run_steps(3);
    drop(b);
    // Offline work in bob's copy (File › Open, a structure moved): the
    // next join keeps it beside it, dated, and says so.
    let (moved, offline_seq) = {
        let mut s = ohl_session::Session::open(&bob_file).unwrap();
        let st = s.line().structures[0].clone();
        let to = [st.position[0], st.position[1] + 2.0, st.position[2]];
        s.apply(
            "tester",
            ohl_session::Command::MoveStructure {
                id: st.id.clone(),
                position: to,
            },
        )
        .unwrap();
        s.checkpoint().unwrap();
        ((st.id, to), s.last_seq().unwrap())
    };
    let mut b = join_bob();
    let k = b
        .state_mut()
        .ready()
        .unwrap()
        .model
        .remote
        .as_ref()
        .unwrap()
        .kept
        .clone()
        .expect("the copy with offline work kept");
    assert!(k.why.contains("edits"), "{}", k.why);
    assert_eq!(kept(&bob_dir), vec![k.path.clone()]);
    let status = b.state_mut().ready().unwrap().status.clone().unwrap().0;
    assert!(status.contains("kept as"), "{status}");
    {
        let s = ohl_session::Session::open_read_only(&k.path).unwrap();
        assert_eq!(s.last_seq().unwrap(), offline_seq);
        assert_eq!(
            s.line().structure(&moved.0).unwrap().position,
            moved.1,
            "the offline edit is in the kept copy"
        );
    }
    // The server's copy replaced the joined one: without the offline edit.
    assert_ne!(
        b.state_mut()
            .ready()
            .unwrap()
            .model
            .line
            .structure(&moved.0)
            .unwrap()
            .position,
        moved.1
    );
    // V1-1: Stop hosting, its window opened while bob is connected (named
    // in it), confirmed after he left: the window lists nobody then, its
    // buttons laid out higher — the press still stops hosting (it was
    // lost when the buttons' identity followed the list above them).
    h.state_mut().file_action = Some(crate::files::FileAction::Leave);
    h.run_steps(3);
    assert!(!h.state().hosting_others().is_empty(), "bob named");
    let stop = h.get_by_role_and_label(egui::accesskit::Role::Button, "Stop hosting");
    drop(b);
    // The server lets him go; the host hears it in the frame of the press.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    stop.click_accesskit();
    h.run_steps(2);
    assert!(
        h.state().hosting.is_none(),
        "the press stopped hosting (asking {:?})",
        h.state()
            .confirm_stop_hosting
            .as_ref()
            .map(|c| format!("{:?}", c.0))
    );
    assert!(kept(&bob_dir).len() == 1, "a kept copy is never deleted");
    // Leaving opens the project file again, no longer hosted, on a thread
    // of its own: waited for, so that nothing is written into the test's
    // folder once it is removed.
    run_until(&mut h, |a| a.ready().is_some() || a.failed().is_some());
    assert!(h.state().failed().is_none(), "{:?}", h.state().failed());
}

/// A join whose thread ends without an answer (it failed on its way) is
/// said in the Connect to… window, never waited for in silence.
#[test]
fn a_join_ending_without_an_answer_says_so() {
    let (tx, rx) = std::sync::mpsc::channel::<crate::remote::JoinEvent>();
    drop(tx);
    let said = crate::remote::join_events(&rx, &mut None)
        .expect("an answer")
        .err();
    assert_eq!(said.as_deref(), Some(crate::remote::JOIN_STOPPED));
    let (tx, rx) = std::sync::mpsc::channel::<crate::remote::JoinEvent>();
    drop(tx);
    let mut app = App::empty(Sources::default(), None);
    let mut w = super::connect::window("ohl://192.0.2.1:4433/x", "bob");
    w.running = Some(crate::remote::Joining {
        rx,
        stop: Default::default(),
    });
    app.connect_window = Some(w);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_eframe(|_| app);
    h.run_steps(2);
    let w = h
        .state()
        .connect_window
        .as_ref()
        .expect("the window stays open");
    assert_eq!(w.error.as_deref(), Some(crate::remote::JOIN_STOPPED));
    assert!(w.running.is_none(), "no longer waiting");
}

/// The number of objects read without one of their routes stands once, the one
/// told last, and goes when there are none; the other notes stay.
#[test]
fn the_number_read_without_a_route_is_the_one_told_last() {
    let mut n = crate::network_window::NetState::default();
    let note = |k: usize| {
        let on = ohl_server::ON_OTHER_ROUTES;
        format!("NOT ON THE SAFE SIDE: {k} {on}\nThese are read without.")
    };
    n.tell("NOT ON THE SAFE SIDE: 3 object(s) near\nLeft out.".into());
    n.tell(note(5));
    n.tell(note(6));
    assert_eq!(n.told.len(), 2);
    assert_eq!(n.told[1], note(6));
    n.tell(ohl_server::ON_NO_OTHER_ROUTE.into());
    assert_eq!(n.told.len(), 1);
    assert_eq!(n.note, Some((ohl_server::ON_NO_OTHER_ROUTE.into(), false)));
}
