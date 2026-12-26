// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! File › Connect to… (2026-12-26): what the server of an invitation is
//! asked and said in the window, a project opened whole, a server that does
//! not say what it is left to the user, an answer that counts for its own
//! server only. (A network's: `signing_in_to_a_local_network` in
//! `network.rs`.) The servers run on this computer; the names are invented.

use super::plugins_hosting::run_until;
use super::*;
use crate::connect::{ConnectWindow, words};
use ohl_server::server::{Options, Server};
use ohl_server::sign_in::{ServerKind, SignInOptions};

/// The window filled in.
pub(super) fn window(invitation: &str, user: &str) -> ConnectWindow {
    let mut w = ConnectWindow::new(user.into());
    w.invitation = invitation.into();
    w
}

/// Connect pressed once the server said what it is.
pub(super) fn press(h: &mut Harness<'_, App>) {
    run_until(h, |a| a.connect_window.as_ref().unwrap().kind().is_some());
    h.step();
    h.get_by_label("Connect").click();
}

/// A synthetic project shared on this computer.
fn shared(name: &str) -> Server {
    let model = synthetic_project(name);
    let file = model.sources.file.clone();
    drop(model);
    let options = Options {
        bind: "127.0.0.1:0".parse().unwrap(),
        ..Default::default()
    };
    Server::start(&file, options).unwrap()
}

fn app(w: ConnectWindow, name: &str) -> Harness<'static, App> {
    let mut app = App::empty(Sources::default(), None);
    app.joined_dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{name}-{}", std::process::id())),
    );
    app.connect_window = Some(w);
    Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_eframe(|_| app)
}

/// Escape pressed (in the next frame).
fn escape(h: &mut Harness<'_, App>) {
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
}

fn of(a: &App) -> &ConnectWindow {
    a.connect_window.as_ref().unwrap()
}

fn can_connect(h: &Harness<'_, App>) -> bool {
    !h.get_by_label("Connect").accesskit_node().is_disabled()
}

fn opened(a: &mut App) -> bool {
    a.ready()
        .is_some_and(|r| r.model.remote.is_some() && !r.model.cases.is_empty())
}

/// A shared project: said, and opened whole. An answer counts for the
/// server it came from: another invitation typed meanwhile (one whose
/// server never answers) is not a project because the one before was, and
/// what was typed stays through it all.
#[test]
fn a_shared_project_is_recognised_and_opened() {
    let server = shared("connect-project");
    let good = server.invitation.to_string();
    // A port that takes everything and answers nothing.
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let dead = format!(
        "ohl://{}/{}",
        silent.local_addr().unwrap(),
        good.splitn(4, '/').nth(3).unwrap()
    );
    let mut h = app(window(&dead, "bob"), "connect-project");
    for _ in 0..30 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(h.query_by_label_contains("asking the server").is_some());
    assert!(!can_connect(&h));
    // The invitation corrected while the first server is still being asked.
    h.state_mut().connect_window.as_mut().unwrap().invitation = good.clone();
    run_until(&mut h, |a| of(a).kind() == Some(ServerKind::Project));
    h.step();
    assert!(
        h.query_by_label(words(ServerKind::Project).0).is_some()
            && h.query_by_label(words(ServerKind::Network).0).is_none()
    );
    assert!(can_connect(&h));
    // The other one again: the project's answer does not count for it.
    h.state_mut().connect_window.as_mut().unwrap().invitation = dead;
    h.run_steps(2);
    assert_eq!(of(h.state()).kind(), None);
    assert!(!can_connect(&h));
    assert_eq!(of(h.state()).user, "bob");

    h.state_mut().connect_window.as_mut().unwrap().invitation = good;
    press(&mut h);
    run_until(&mut h, opened);
    assert!(h.state().connect_window.is_none());
    server.stop();
}

/// A server of before does not say what it is: nothing is guessed, the
/// user chooses; a wrong choice is said, joins nothing and can be
/// corrected in the same window.
#[test]
fn a_server_that_does_not_say_what_it_is() {
    let server = shared("connect-unsaid");
    for (old, user) in [(None, "bob"), (Some(ServerKind::Other), "carol")] {
        let mut w = window(&server.invitation.to_string(), user);
        w.answered(SignInOptions {
            oidc: None,
            kind: old,
        });
        let mut h = app(w, "connect-unsaid");
        h.run_steps(2);
        assert!(
            h.query_by_label_contains("does not say what it is")
                .is_some()
        );
        assert_eq!(of(h.state()).kind(), None);
        assert!(!can_connect(&h));
        if old.is_none() {
            // A project taken for a network.
            h.get_by_label(words(ServerKind::Network).0).click();
            h.run_steps(2);
            h.get_by_label("Connect").click();
            run_until(&mut h, |a| of(a).error.is_some());
            let e = of(h.state()).error.clone().unwrap();
            assert!(e.contains("project"), "{e}");
            assert_eq!(of(h.state()).invitation, server.invitation.to_string());
            // The general invitation let that name in: it is taken now.
            assert!(e.contains("give another one"), "{e}");
            h.state_mut().connect_window.as_mut().unwrap().user = "dora".into();
        }
        h.get_by_label(words(ServerKind::Project).0).click();
        h.run_steps(2);
        h.get_by_label("Connect").click();
        run_until(&mut h, opened);
    }
    server.stop();
}

/// Another server than the invitation's, an invitation that is none and
/// Escape: said, nothing joined.
#[test]
fn what_cannot_be_connected_to_is_said() {
    let server = shared("connect-refused");
    let mut other = server.invitation.clone();
    other.fingerprint = [7; 32];
    let mut h = app(window(&other.to_string(), "bob"), "connect-refused");
    let shown = |h: &mut Harness<'_, App>, part: &str| {
        let t0 = std::time::Instant::now();
        while h.query_by_label_contains(part).is_none() {
            assert!(t0.elapsed() < std::time::Duration::from_secs(60), "{part}");
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    shown(&mut h, "Another server answers at this address");
    assert!(!can_connect(&h));
    assert!(h.query_by_label("Ask again").is_some());
    h.state_mut().connect_window.as_mut().unwrap().invitation = "https://example.org".into();
    shown(&mut h, "not an invitation");
    assert!(!can_connect(&h));
    assert!(h.query_by_label("Ask again").is_none());
    escape(&mut h);
    h.run_steps(2);
    assert!(h.state().connect_window.is_none());
    server.stop();
}

/// An answer that comes after the invitation was changed to another valid
/// one is not the new one's: another address, and the same address with
/// another certificate; also when it was there, unread, as the invitation
/// changed.
#[test]
fn a_late_answer_does_not_count_for_the_invitation_changed_meanwhile() {
    // Ports that take everything and answer nothing.
    let quiet = [(); 2].map(|()| std::net::UdpSocket::bind("127.0.0.1:0").unwrap());
    let invitation = |k: usize, certificate: u8| {
        ohl_server::Invitation {
            address: quiet[k].local_addr().unwrap().to_string(),
            code: "0123456789ab".into(),
            fingerprint: [certificate; 32],
        }
        .to_string()
    };
    let network = || {
        Ok(SignInOptions {
            oidc: None,
            kind: Some(ServerKind::Network),
        })
    };
    let first = invitation(0, 7);
    for changed in [invitation(1, 7), invitation(0, 8)] {
        for before in [true, false] {
            let (tx, rx) = std::sync::mpsc::channel();
            let mut w = window(&first, "bob");
            w.asked(rx);
            let mut h = app(w, "connect-late");
            h.run_steps(2);
            assert_eq!(of(h.state()).kind(), None);
            if before {
                tx.send(network()).unwrap();
            }
            h.state_mut().connect_window.as_mut().unwrap().invitation = changed.clone();
            if !before {
                h.run_steps(2);
                let _ = tx.send(network());
            }
            h.run_steps(3);
            assert_eq!(of(h.state()).kind(), None, "{changed} {before}");
            assert!(!can_connect(&h));
            assert!(h.query_by_label_contains("asking the server").is_some());
            assert!(h.query_by_label(words(ServerKind::Network).0).is_none());
        }
    }
    // For its own invitation it counts.
    let (tx, rx) = std::sync::mpsc::channel();
    let mut w = window(&first, "bob");
    w.asked(rx);
    let mut h = app(w, "connect-late");
    tx.send(network()).unwrap();
    h.run_steps(3);
    assert_eq!(of(h.state()).kind(), Some(ServerKind::Network));
}

/// The window closed while it joins: the join ends, nothing opens later,
/// also when the project had just arrived; the server sees the user leave.
#[test]
fn closing_the_window_ends_the_join() {
    let server = shared("connect-closed");
    let nothing_opens = |h: &mut Harness<'_, App>| {
        for _ in 0..40 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(25));
            assert!(h.state().connect_window.is_none());
            assert!(h.state_mut().ready().is_none(), "opened unasked");
        }
    };
    // Arrived, not yet taken by a frame, as Escape is pressed.
    let mut h = app(
        window(&server.invitation.to_string(), "bob"),
        "connect-closed",
    );
    let dir = h.state().joined_dir.clone();
    press(&mut h);
    h.step();
    assert!(of(h.state()).running.is_some());
    let arrived = || {
        std::fs::read_dir(&dir).is_ok_and(|mut d| {
            d.any(|e| {
                e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".joined")
            })
        })
    };
    let t0 = std::time::Instant::now();
    while !arrived() {
        assert!(t0.elapsed() < std::time::Duration::from_secs(60));
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    escape(&mut h);
    nothing_opens(&mut h);

    // Under way: a server that does not answer.
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut other = server.invitation.clone();
    other.address = silent.local_addr().unwrap().to_string();
    let mut w = window(&other.to_string(), "carol");
    w.answered(SignInOptions {
        oidc: None,
        kind: Some(ServerKind::Project),
    });
    h.state_mut().connect_window = Some(w);
    h.run_steps(2);
    h.get_by_label("Connect").click();
    h.run_steps(2);
    let stop = of(h.state()).running.as_ref().unwrap().stop.clone();
    assert!(!stop.is_stopped());
    escape(&mut h);
    nothing_opens(&mut h);
    assert!(stop.is_stopped());

    // The next one connects as ever.
    h.state_mut().connect_window = Some(window(&server.invitation.to_string(), "dora"));
    press(&mut h);
    run_until(&mut h, opened);
    let there: Vec<String> = h
        .state_mut()
        .ready()
        .unwrap()
        .model
        .remote
        .as_ref()
        .unwrap()
        .peers
        .iter()
        .map(|p| p.user.clone())
        .collect();
    assert!(!there.contains(&"bob".to_owned()), "{there:?}");
    server.stop();
}

/// The user guide's pictures of the window (`OHL_SHOTS`, made as
/// `USER=tester`): a project recognised, a server that does not say.
#[test]
fn connect_window_images() {
    let Ok(dir) = ohl_core::env::var("OHL_SHOTS") else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    for (name, kind) in [
        ("connect-to-a-project", Some(ServerKind::Project)),
        ("connect-to-an-older-server", None),
    ] {
        // A documentation address (TEST-NET-1), an invented code.
        let mut w = window(
            &format!(
                "ohl://192.0.2.20:4433/3f2a9c1b07de/{}",
                "80854a1c9e5b7d02".repeat(4)
            ),
            "tester",
        );
        w.answered(SignInOptions { oidc: None, kind });
        let mut h = app(w, name);
        h.run_steps(8);
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / 1000.0;
        let rect = super::tool_shots::window_rect(&h, crate::connect::TITLE).unwrap();
        super::tool_shots::crop(&image, rect, ppp)
            .save(format!("{dir}/{name}.png"))
            .unwrap();
    }
}
