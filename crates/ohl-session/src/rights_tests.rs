// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The rights' one function (phase 7): default deny, the union of grants,
//! `see` needed, denies over grants whatever the order, regions on the
//! safe side, routes and their parts, the line's settings, the line and
//! the network as wholes; property tests over random roles, assignments
//! and targets.

use std::collections::{BTreeSet, HashSet};

use ohl_core::grid::Bounds;

use crate::in_place_tests::Rng;
use crate::rights::*;
use crate::{Kind, Role};

fn data(assignments: Vec<Assignment>) -> RightsData {
    let mut d = RightsData::shipped();
    for u in ["ann", "bob", "cid"] {
        d.users.insert(u.into(), true);
    }
    d.groups
        .insert("crew".into(), ["bob".to_owned(), "cid".to_owned()].into());
    d.assignments = assignments;
    d
}

fn grant(id: i64, subject: &str, role: &str, scope: Scope) -> Assignment {
    Assignment {
        id,
        subject: Subject::parse(subject).unwrap(),
        role: Some(role.into()),
        deny: false,
        scope,
        by: "test".into(),
        note: String::new(),
    }
}

fn deny(id: i64, subject: &str, role: Option<&str>, scope: Scope) -> Assignment {
    Assignment {
        id,
        subject: Subject::parse(subject).unwrap(),
        role: role.map(str::to_owned),
        deny: true,
        scope,
        by: "test".into(),
        note: String::new(),
    }
}

fn at(x: f64, y: f64) -> Placement<'static> {
    Placement {
        bounds: Some(Bounds::new([x, y], [x, y])),
        routes: &[],
    }
}

fn structure<'a>(line: &'a str, id: &'a str, p: Placement<'a>) -> Target<'a> {
    Target::Object {
        line,
        kind: Kind::Structure,
        id,
        at: p,
    }
}

/// Route parts resolved from a fixed list.
struct Parts(Vec<(Kind, String)>, BTreeSet<String>);

impl Resolve for Parts {
    fn route_part(&self, _: &str, _: &str, _: &str, _: &str) -> Option<HashSet<(Kind, String)>> {
        Some(self.0.iter().cloned().collect())
    }

    fn region_lines(&self, _: &[[f64; 2]]) -> BTreeSet<String> {
        self.1.clone()
    }
}

#[test]
fn shipped_roles_hold_the_adr_permissions() {
    let d = RightsData::shipped();
    let p = |r: &str| d.roles[r].0;
    assert_eq!(p("viewer"), Perms::of(&[Permission::See]));
    assert!(p("designer").contains(Permission::Request));
    assert!(!p("designer").contains(Permission::Review));
    assert!(p("checker").contains(Permission::Review) && !p("checker").contains(Permission::Edit));
    assert!(p("library_maintainer").contains(Permission::Lock));
    assert_eq!(p("route_admin"), Perms::ALL);
    assert_eq!(p("network_admin"), Perms::ALL);
    assert_eq!(network_role(Role::Admin), "route_admin");
    for perm in Permission::ALL {
        assert_eq!(Permission::parse(perm.as_str()), Some(perm));
    }
}

#[test]
fn default_deny_union_and_see_needed() {
    let t = structure("A", "T1", at(5.0, 5.0));
    // Nothing without a grant.
    let d = data(vec![]);
    let ann = d.compile("ann", &NoModels);
    for p in Permission::ALL {
        assert!(!ann.allows(p, &t), "{p:?}");
    }
    // A user unknown to the network, or disabled: nothing whatever is set.
    let mut d = data(vec![grant(
        1,
        "user:zed",
        "network_admin",
        Scope::network(),
    )]);
    assert!(!d.compile("zed", &NoModels).allows(Permission::See, &t));
    d.users.insert("zed".into(), false);
    assert!(!d.compile("zed", &NoModels).allows(Permission::See, &t));
    d.users.insert("zed".into(), true);
    assert!(d.compile("zed", &NoModels).allows(Permission::See, &t));
    // The union of the user's and the groups' grants.
    let mut s = Scope::line("A");
    s.kind = Some("structure".into());
    let d = data(vec![
        grant(1, "group:crew", "viewer", Scope::line("A")),
        grant(2, "user:bob", "designer", s),
    ]);
    let bob = d.compile("bob", &NoModels);
    let cid = d.compile("cid", &NoModels);
    assert!(bob.allows(Permission::Edit, &t) && cid.allows(Permission::See, &t));
    assert!(!cid.allows(Permission::Edit, &t));
    assert!(!bob.allows(Permission::Edit, &structure("B", "T1", at(5.0, 5.0))));
    // Edit needs see: a role of edit only gives nothing.
    let mut d = data(vec![grant(1, "user:ann", "editor", Scope::network())]);
    d.roles
        .insert("editor".into(), (Perms::of(&[Permission::Edit]), false));
    assert!(!d.compile("ann", &NoModels).allows(Permission::Edit, &t));
    // A lock or a request needs no see.
    d.roles
        .insert("editor".into(), (Perms::of(&[Permission::Lock]), false));
    assert!(d.compile("ann", &NoModels).allows(Permission::Lock, &t));
}

#[test]
fn a_deny_wins_whatever_the_order() {
    let t = Target::Library {
        line: "B",
        kind: "costs",
        file: "rates",
        entry: None,
    };
    let other = Target::Library {
        line: "B",
        kind: "cables",
        file: "acsr",
        entry: None,
    };
    let costs = Scope {
        line: Some("B".into()),
        library_kind: Some("costs".into()),
        ..Scope::default()
    };
    for order in [false, true] {
        let mut v = vec![
            grant(1, "group:crew", "designer", Scope::network()),
            deny(2, "group:crew", None, costs.clone()),
        ];
        if order {
            v.reverse();
        }
        let d = data(v);
        let bob = d.compile("bob", &NoModels);
        assert!(!bob.allows(Permission::See, &t));
        assert!(!bob.allows(Permission::Edit, &t));
        assert!(bob.allows(Permission::Edit, &other));
        // Not seeing everything, nor line B whole (merges refused).
        assert!(!bob.sees_everything());
        assert!(!bob.sees_whole_line("B") && bob.sees_whole_line("A"));
        let (ok, grants, denies) = bob.explain(Permission::See, &t);
        assert!(!ok && grants == vec![1] && denies == vec![2]);
    }
    // A deny of the viewer role takes see, and so every permission
    // needing it, but leaves a lock.
    let d = data(vec![
        grant(1, "user:ann", "route_admin", Scope::line("B")),
        deny(2, "user:ann", Some("viewer"), costs),
    ]);
    let ann = d.compile("ann", &NoModels);
    assert!(!ann.allows(Permission::Edit, &t) && ann.allows(Permission::Lock, &t));
    // The decided 2026-11-20 (phase 9's question 10): a deny of one entry
    // of a line's file denies the file whole (until it is filtered per
    // entry); a grant of one entry does not give the file.
    let mut entry = Scope {
        line: Some("B".into()),
        library_kind: Some("cables".into()),
        library_file: Some("acsr".into()),
        library_entry: Some("old-wire".into()),
        ..Scope::default()
    };
    let d = data(vec![
        grant(1, "user:cy", "designer", Scope::network()),
        deny(2, "user:cy", None, entry.clone()),
    ]);
    let cy = d.compile("cy", &NoModels);
    assert!(!cy.allows(Permission::See, &other));
    entry.library_entry = Some("new-wire".into());
    let d = data(vec![grant(1, "user:di", "designer", entry)]);
    assert!(!d.compile("di", &NoModels).allows(Permission::See, &other));
}

#[test]
fn regions_grant_inside_and_deny_what_they_touch() {
    let square = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
    let region = Scope {
        region: Some(square.clone()),
        ..Scope::default()
    };
    let d = data(vec![grant(1, "user:ann", "designer", region.clone())]);
    let ann = d.compile("ann", &Parts(vec![], ["A".to_owned()].into()));
    let inside = Placement {
        bounds: Some(Bounds::new([10.0, 10.0], [90.0, 20.0])),
        routes: &[],
    };
    let across = Placement {
        bounds: Some(Bounds::new([90.0, 10.0], [120.0, 20.0])),
        routes: &[],
    };
    let mk = |p| Target::Object {
        line: "A",
        kind: Kind::Section,
        id: "S1",
        at: p,
    };
    assert!(ann.allows(Permission::Edit, &mk(inside)));
    assert!(!ann.allows(Permission::See, &mk(across)), "partly outside");
    assert!(
        !ann.allows(Permission::See, &mk(Placement::default())),
        "no place"
    );
    // A notch cutting through: the corners inside, an edge across.
    let notched = vec![
        [0.0, 0.0],
        [50.0, 0.0],
        [50.0, 60.0],
        [51.0, 60.0],
        [51.0, 0.0],
        [100.0, 0.0],
        [100.0, 100.0],
        [0.0, 100.0],
    ];
    let b = Bounds::new([40.0, 10.0], [60.0, 20.0]);
    assert!(!region_holds(&notched, &b) && region_touches(&notched, &b));
    // A deny touching it takes it, a grant inside the deny's box but not
    // touching it keeps it.
    let small = Scope {
        region: Some(vec![[85.0, 0.0], [95.0, 0.0], [95.0, 5.0]]),
        ..Scope::default()
    };
    let d = data(vec![
        grant(1, "user:ann", "designer", region),
        deny(2, "user:ann", None, small),
    ]);
    let ann = d.compile("ann", &Parts(vec![], ["A".to_owned()].into()));
    assert!(ann.allows(Permission::Edit, &mk(inside)));
    let near = Placement {
        bounds: Some(Bounds::new([86.0, 1.0], [99.0, 3.0])),
        routes: &[],
    };
    assert!(!ann.allows(Permission::See, &mk(near)));
    // The region's lines' settings and libraries: seen, never edited.
    let meta = Target::Object {
        line: "A",
        kind: Kind::Meta,
        id: "line",
        at: Placement::default(),
    };
    let lib = Target::object("A", Kind::Library, "cables/acsr", Placement::default());
    assert!(ann.allows(Permission::See, &meta) && !ann.allows(Permission::Edit, &meta));
    assert!(ann.allows(Permission::See, &lib) && !ann.allows(Permission::Edit, &lib));
    let meta_b = Target::Object {
        line: "B",
        kind: Kind::Meta,
        id: "line",
        at: Placement::default(),
    };
    assert!(!ann.allows(Permission::See, &meta_b));
}

#[test]
fn routes_and_their_parts() {
    let on_r1 = vec!["R1".to_owned()];
    let on_r2 = vec!["R2".to_owned()];
    let p1 = Placement {
        bounds: None,
        routes: &on_r1,
    };
    let p2 = Placement {
        bounds: None,
        routes: &on_r2,
    };
    let route = Scope {
        line: Some("A".into()),
        route: Some("R1".into()),
        ..Scope::default()
    };
    let d = data(vec![grant(1, "user:ann", "designer", route.clone())]);
    let ann = d.compile("ann", &NoModels);
    assert!(ann.allows(Permission::Edit, &structure("A", "T1", p1)));
    assert!(!ann.allows(Permission::See, &structure("A", "T2", p2)));
    // The route itself.
    let r = Target::Object {
        line: "A",
        kind: Kind::Route,
        id: "R1",
        at: Placement::default(),
    };
    assert!(ann.allows(Permission::Edit, &r));
    // Not the line whole: no merge, no rollback; a designer to the
    // session's rules.
    assert!(!ann.allows(Permission::Edit, &Target::Line("A")));
    assert_eq!(ann.model_role("A"), Some(Role::Designer));
    assert_eq!(ann.model_role("B"), None);
    // A part: its members only, resolved.
    let part = Scope {
        from_structure: Some("T1".into()),
        to_structure: Some("T5".into()),
        ..route
    };
    let d = data(vec![grant(1, "user:ann", "designer", part)]);
    let parts = Parts(
        vec![(Kind::Structure, "T1".into()), (Kind::Section, "S1".into())],
        BTreeSet::new(),
    );
    let ann = d.compile("ann", &parts);
    assert!(ann.allows(Permission::Edit, &structure("A", "T1", p1)));
    assert!(!ann.allows(Permission::See, &structure("A", "T3", p1)));
    assert!(ann.has_route_parts("A"));
    // Unresolved: nothing.
    assert!(
        !d.compile("ann", &NoModels)
            .allows(Permission::See, &structure("A", "T1", p1))
    );
}

/// A deny on a part of a route hides its part; one that cannot be worked
/// out (an end gone), the whole route.
#[test]
fn a_denied_part_not_worked_out_is_the_whole_route() {
    let (on_r1, on_r2) = (vec!["R1".to_owned()], vec!["R2".to_owned()]);
    let on = |routes| Placement {
        bounds: None,
        routes,
    };
    let part = Scope {
        line: Some("A".into()),
        route: Some("R1".into()),
        from_structure: Some("T1".into()),
        to_structure: Some("T5".into()),
        ..Scope::default()
    };
    let d = data(vec![
        grant(1, "user:ann", "designer", Scope::line("A")),
        deny(2, "user:ann", None, part),
    ]);
    let parts = Parts(vec![(Kind::Structure, "T1".into())], BTreeSet::new());
    let sees = |r: &UserRights, id: &str, routes| {
        r.allows(Permission::See, &structure("A", id, on(routes)))
    };
    let known = d.compile("ann", &parts);
    assert!(!sees(&known, "T1", &on_r1) && sees(&known, "T3", &on_r1));
    let not = d.compile("ann", &NoModels);
    assert!(!sees(&not, "T1", &on_r1) && !sees(&not, "T3", &on_r1));
    assert!(sees(&not, "T9", &on_r2));
    // Worked out again as the line changes, either way.
    assert!(known.has_route_parts("A") && not.has_route_parts("A"));
}

/// What names an object follows it: one of a kind, one of any, the ends of
/// a part, two that changed ids; what is of another line or on a branch
/// stays.
#[test]
fn rights_follow_what_is_renamed() {
    use crate::rights_renamed::Renames;
    let part = |r: &str, a: &str, b: &str| Scope {
        line: Some("A".into()),
        route: Some(r.into()),
        from_structure: Some(a.into()),
        to_structure: Some(b.into()),
        ..Scope::default()
    };
    let one = |line: &str, kind: Option<&str>, id: &str| Scope {
        line: Some(line.into()),
        kind: kind.map(str::to_owned),
        object: Some(id.into()),
        ..Scope::default()
    };
    let branch = Scope {
        branch: Some("w".into()),
        ..part("R1", "T1", "T2")
    };
    let mut d = data(vec![
        deny(1, "user:ann", None, part("R1", "T1", "T2")),
        deny(2, "user:ann", None, one("A", None, "T1")),
        grant(3, "user:bob", "viewer", one("A", Some("section"), "T1")),
        grant(4, "user:bob", "viewer", one("B", None, "T1")),
        grant(5, "user:bob", "viewer", branch),
        grant(6, "user:bob", "viewer", Scope::line("A")),
    ]);
    d.routes.insert(
        "R1".into(),
        RouteSettings {
            line: "A".into(),
            protected: true,
            ..RouteSettings::default()
        },
    );
    let named = d.named_on("A");
    assert!(named.contains(&(Kind::Route, "R1".into())));
    assert!(named.contains(&(Kind::Structure, "T2".into())));
    assert!(named.contains(&(Kind::Jumper, "T1".into())));
    assert!(!named.contains(&(Kind::Jumper, "T2".into())));
    let told = |all: &[(Kind, &str, &str)]| Renames {
        told: (all.iter())
            .map(|(k, from, to)| ((*k, (*from).to_owned()), (*to).to_owned()))
            .collect(),
        ..Renames::default()
    };
    // Two structures change ids, the route has another.
    let renamed = told(&[
        (Kind::Structure, "T1", "T2"),
        (Kind::Structure, "T2", "T1"),
        (Kind::Route, "R1", "R9"),
    ]);
    let of = |f: &crate::rights_renamed::Followed| -> Vec<(i64, bool, Scope)> {
        (f.scopes.iter())
            .map(|m| (m.id, m.beside, m.scope.clone()))
            .collect()
    };
    let f = d.follow("A", &renamed, &|_, _| false);
    assert_eq!(
        of(&f),
        vec![
            (1, false, part("R9", "T2", "T1")),
            (2, false, one("A", None, "T2")),
        ]
    );
    assert_eq!(f.routes, vec![("R1".to_owned(), "R9".to_owned())]);
    // A section of the same id stays: it stays named, the structure beside.
    let t1 = told(&[(Kind::Structure, "T1", "N")]);
    let f = d.follow("A", &t1, &|k, id| k == Kind::Section && id == "T1");
    assert_eq!(of(&f)[1..], [(2, true, one("A", Some("structure"), "N"))]);
    // A section has the new id already: the structure only.
    let f = d.follow("A", &t1, &|k, id| k == Kind::Section && id == "N");
    assert_eq!(of(&f)[1..], [(2, false, one("A", Some("structure"), "N"))]);
    let route = told(&[(Kind::Route, "R1", "R9")]);
    assert!(d.follow("B", &route, &|_, _| true).is_empty());
    // Taken back, another came back under the id: a deny is on both.
    let mut back = told(&[(Kind::Structure, "T1", "N")]);
    back.back.insert((Kind::Structure, "T1".into()));
    let f = d.follow("A", &back, &|_, id| id == "T1");
    assert!(of(&f).contains(&(1, false, part("R1", "N", "T2"))));
    assert!(of(&f).contains(&(1, true, part("R1", "T1", "T2"))));
}

/// Not told by a rename: a grant stays on its id; a deny and a protection
/// stay and come on every object that may be theirs, once.
#[test]
fn what_restricts_comes_on_all_it_may_be() {
    use crate::rights_renamed::Renames;
    let one = |kind: Option<&str>, id: &str| Scope {
        line: Some("A".into()),
        kind: kind.map(str::to_owned),
        object: Some(id.into()),
        ..Scope::default()
    };
    let part = |r: &str, a: &str| Scope {
        line: Some("A".into()),
        route: Some(r.into()),
        from_structure: Some(a.into()),
        to_structure: Some("T9".into()),
        ..Scope::default()
    };
    let mut d = data(vec![
        grant(1, "user:ann", "designer", one(None, "T1")),
        deny(2, "user:bob", None, one(None, "T1")),
        deny(3, "user:bob", None, part("R1", "T1")),
        deny(4, "user:cid", None, one(None, "T2")),
        deny(5, "user:bob", None, one(Some("structure"), "M")),
        grant(6, "user:ann", "designer", one(None, "T2")),
        grant(7, "user:ann", "designer", one(Some("section"), "T2")),
    ]);
    let own = |group: &str| RouteSettings {
        line: "A".into(),
        protected: true,
        owner_group: Some(group.into()),
        ..RouteSettings::default()
    };
    d.routes.insert("R1".into(), own("crew"));
    let mut may = Renames::default();
    let ids = |all: &[&str]| all.iter().map(|x| (*x).to_owned()).collect();
    may.may
        .insert((Kind::Structure, "T1".into()), ids(&["N", "M"]));
    may.may.insert((Kind::Route, "R1".into()), ids(&["R9"]));
    let f = d.follow("A", &may, &|_, _| true);
    let got: Vec<_> = (f.scopes.iter()).map(|m| (m.id, m.scope.clone())).collect();
    assert_eq!(
        got,
        vec![
            // (On M there is one already.)
            (2, one(Some("structure"), "N")),
            (3, part("R9", "M")),
            (3, part("R9", "N")),
        ]
    );
    assert!(f.scopes.iter().all(|m| m.beside));
    assert!(f.routes.is_empty() && f.ended.is_empty());
    assert_eq!(f.guards, vec![("R1".to_owned(), "R9".to_owned())]);
    // The id another object's now: the role given on it ends, the deny
    // stays.
    let mut may = Renames::default();
    may.may.insert((Kind::Structure, "T2".into()), ids(&["N"]));
    may.handed.insert((Kind::Structure, "T2".into()));
    let f = d.follow("A", &may, &|k, _| k == Kind::Structure);
    assert_eq!(f.ended, vec![6]);
    let got: Vec<_> = (f.scopes.iter()).map(|m| (m.id, m.beside)).collect();
    assert_eq!(got, vec![(4, true)]);
    // (A section of that id is still what it was: on it the role stays.)
    let f = d.follow("A", &may, &|_, _| true);
    assert!(f.ended.is_empty());
    let kept = |k: &str| (f.scopes.iter()).any(|m| m.id == 6 && m.scope == one(Some(k), "T2"));
    assert!(kept("section") && !kept("structure"));
}

/// What a command tells, step by step: each object by the id it had and
/// has; the undo the same turned round; the ids that are another's.
#[test]
fn ids_are_followed_step_by_step() {
    use crate::Command as C;
    use crate::rights_renamed::{Changed, Edit, Steps};
    use serde_json::{Value, json};
    use std::collections::BTreeSet;
    let s = Kind::Structure;
    let ren = |a: &str, b: &str| C::Rename {
        kind: s,
        id: a.into(),
        new_id: b.into(),
    };
    let del = |a: &str| C::Delete {
        kind: s,
        id: a.into(),
        confirm: true,
    };
    let all = |commands: Vec<C>| C::Batch { commands };
    let pole = |id: &str, x: f64| -> Option<Value> {
        Some(json!({"id": id, "position": [x, 0.0, 5.0], "name": format!("at {x}")}))
    };
    let named: BTreeSet<(Kind, String)> = ["T4", "T5", "T6", "T7", "T8"]
        .iter()
        .map(|i| (s, (*i).to_owned()))
        .collect();
    let set = |ids: &[&str]| -> BTreeSet<(Kind, String)> {
        ids.iter().map(|i| (s, (*i).to_owned())).collect()
    };
    let told = |r: &crate::rights_renamed::Renames| -> Vec<String> {
        r.told
            .iter()
            .map(|((_, a), b)| format!("{a}>{b}"))
            .collect()
    };

    // T4 deleted, the ones after it a number down; some of it one deeper.
    let command = all(vec![
        del("T4"),
        ren("T5", "T4"),
        all(vec![ren("T6", " T5 "), ren("T7", "T6")]),
    ]);
    let steps = Steps::of(&command);
    assert!(steps.renames());
    let on = [
        (s, "T4", pole("T4", 4.0), pole("T4", 5.0)),
        (s, "T5", pole("T5", 5.0), pole("T5", 6.0)),
        (s, "T6", pole("T6", 6.0), pole("T6", 7.0)),
        (s, "T7", pole("T7", 7.0), None),
    ];
    let done = Edit::Done {
        steps: &steps,
        again: false,
    };
    let r = Changed::of(&on).renames(&done, &named);
    assert_eq!(told(&r), ["T5>T4", "T6>T5", "T7>T6"]);
    // What was on T4 ends; what was on the others goes along.
    assert_eq!(r.handed, set(&["T4"]));
    assert!(r.may.is_empty() && r.back.is_empty());
    // Taken back: T4 is there again, under the id of what goes to T5.
    let off = on.clone().map(|(k, id, a, b)| (k, id, b, a));
    let r = Changed::of(&off).renames(&Edit::TakenBack(&steps), &named);
    assert_eq!(told(&r), ["T4>T5", "T5>T6", "T6>T7"]);
    assert_eq!(r.back, set(&["T4"]));
    assert_eq!(r.handed, set(&["T7"]));

    // Two change ids through a free one.
    let steps = Steps::of(&all(vec![ren("T5", "x"), ren("T6", "T5"), ren("x", "T6")]));
    let on = [
        (s, "T5", pole("T5", 5.0), pole("T5", 6.0)),
        (s, "T6", pole("T6", 6.0), pole("T6", 5.0)),
    ];
    for edit in [
        Edit::Done {
            steps: &steps,
            again: true,
        },
        Edit::TakenBack(&steps),
    ] {
        let r = Changed::of(&on).renames(&edit, &named);
        assert_eq!(told(&r), ["T5>T6", "T6>T5"]);
        assert!(r.handed.is_empty() && r.back.is_empty() && r.may.is_empty());
    }

    // Onto the id of one deleted long ago, by a rename or made anew: what
    // is left on it ends; not where it is brought back.
    let steps = Steps::of(&ren("T5", "T8"));
    let on = [
        (s, "T5", pole("T5", 5.0), None),
        (s, "T8", None, pole("T8", 5.0)),
    ];
    let done = |steps| Edit::Done {
        steps,
        again: false,
    };
    let r = Changed::of(&on).renames(&done(&steps), &named);
    assert_eq!(
        (told(&r), r.handed),
        (vec!["T5>T8".to_owned()], set(&["T8"]))
    );
    let put = |id: &str, x: f64| C::Put {
        kind: s,
        id: id.into(),
        value: pole(id, x).unwrap(),
        ord: None,
    };
    let steps = Steps::of(&put("T8", 1.0));
    assert!(!steps.renames());
    let on = [(s, "T8", None, pole("T8", 1.0))];
    let r = Changed::of(&on).renames(&done(&steps), &named);
    assert_eq!(r.handed, set(&["T8"]));
    for edit in [Edit::TakenBack(&steps), Edit::BroughtBack] {
        assert!(Changed::of(&on).renames(&edit, &named).is_empty());
    }

    // Deleted, and made under another id: it may be that one; put on an id
    // deleted before it: what was on this one ends.
    let steps = Steps::of(&all(vec![
        del("T4"),
        del("T5"),
        put("T4", 5.0),
        put("N", 4.0),
    ]));
    let on = [
        (s, "T4", pole("T4", 4.0), pole("T4", 5.0)),
        (s, "T5", pole("T5", 5.0), None),
        (s, "N", None, pole("N", 4.0)),
    ];
    let r = Changed::of(&on).renames(&done(&steps), &named);
    assert!(told(&r).is_empty());
    let may = |id: &str| {
        r.may[&(s, id.to_owned())]
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (may("T4"), may("T5")),
        (vec!["N".to_owned()], vec!["T4".to_owned()])
    );
    assert_eq!(r.handed, set(&["T4"]));
    // An object edited where it stands, or moved, stays its own.
    let steps = Steps::of(&all(vec![put("T4", 9.0), put("N", 4.0)]));
    let on = [
        (s, "T4", pole("T4", 4.0), pole("T4", 9.0)),
        (s, "N", None, pole("N", 4.0)),
    ];
    assert!(Changed::of(&on).renames(&done(&steps), &named).is_empty());
}

/// Not told: a new object with the data or at the place; never one that
/// was there before as it is; and the ids that are another's.
#[test]
fn what_an_object_may_be_under_another_id() {
    use crate::rights_renamed::{Changed, Edit};
    use serde_json::{Value, json};
    let s = Kind::Structure;
    let pole = |id: &str, x: f64, name: &str| -> Option<Value> {
        Some(json!({"id": id, "position": [x, 0.0, 5.0], "name": name}))
    };
    let may = |kind: Kind, id: &str, all: &[(Kind, &str, Option<Value>, Option<Value>)]| {
        let key = (kind, id.to_owned());
        let r = Changed::of(all).renames(&Edit::Merged, &[key.clone()].into());
        assert!(r.told.is_empty() && r.back.is_empty());
        let on = if r.handed.contains(&key) {
            " (handed on)"
        } else {
            ""
        };
        let to: Vec<String> = r.may.get(&key).into_iter().flatten().cloned().collect();
        to.join(" ") + on
    };
    let gone = (s, "T1", pole("T1", 1.0, "a"), None);
    // Really deleted; one at its place before, edited now; an equal one
    // elsewhere.
    assert_eq!(may(s, "T1", std::slice::from_ref(&gone)), "");
    let twin = (s, "T2", pole("T2", 1.0, "b"), pole("T2", 1.0, "a"));
    let far = (s, "T3", None, pole("T3", 7.0, "a"));
    assert_eq!(may(s, "T1", &[gone.clone(), twin, far]), "");
    // Two new ones it may be: both.
    let new = |id: &'static str, name: &str| (s, id, None, pole(id, 1.0, name));
    assert_eq!(
        may(s, "T1", &[gone.clone(), new("N", "a"), new("M", "c")]),
        "M N"
    );
    // Numbers moved on by one; and down by one onto one deleted.
    let on = [
        (s, "T1", pole("T1", 1.0, "a"), pole("T1", 0.5, "new")),
        (s, "T2", pole("T2", 2.0, "b"), pole("T2", 1.0, "a")),
        (s, "T3", None, pole("T3", 2.0, "b")),
    ];
    assert_eq!(may(s, "T1", &on), "T2 (handed on)");
    assert_eq!(may(s, "T2", &on), "T3 (handed on)");
    let down = [
        (s, "T1", pole("T1", 1.0, "a"), pole("T1", 2.0, "b")),
        (s, "T2", pole("T2", 2.0, "b"), None),
    ];
    assert_eq!(may(s, "T1", &down), " (handed on)");
    assert_eq!(may(s, "T2", &down), "T1");
    let on_section = |id: &str, w: &str| Some(json!({"id": id, "cable": w}));
    let down = [
        (
            Kind::Section,
            "S1",
            on_section("S1", "a"),
            on_section("S1", "b"),
        ),
        (Kind::Section, "S2", on_section("S2", "b"), None),
    ];
    assert_eq!(may(Kind::Section, "S1", &down), " (handed on)");
    // Moved only, a new one at its place: its id stays its own; the same
    // onto the place of one that is gone, and alike.
    let beside = (s, "T1", pole("T1", 1.0, "a"), pole("T1", 4.0, "a"));
    assert_eq!(may(s, "T1", &[beside, new("N", "c")]), "N");
    let onto = (s, "T1", pole("T1", 1.0, "a"), pole("T1", 2.0, "a"));
    let next = (s, "T2", pole("T2", 2.0, "a"), None);
    assert_eq!(may(s, "T1", &[onto, next, new("N", "a")]), "N (handed on)");
    // Moved and edited, none at its place: its own.
    let edited = (s, "T1", pole("T1", 1.0, "a"), pole("T1", 4.0, "z"));
    assert_eq!(may(s, "T1", &[edited]), "");
    // Edited where it stands, another beside it: itself.
    let edited = (s, "T1", pole("T1", 1.0, "a"), pole("T1", 1.0, "z"));
    assert_eq!(may(s, "T1", &[edited, new("N", "c")]), "");
    // Made under the id of one deleted long ago.
    assert_eq!(may(s, "N", &[new("N", "c")]), " (handed on)");

    // Routes without a name are alike.
    let r = Kind::Route;
    let route = |id: &str| Some(json!({"id": id}));
    let along = |route: &str| Some(json!({"id": "a1", "route": route, "points": ["p"]}));
    let gone = (r, "R1", route("R1"), None);
    assert_eq!(may(r, "R1", std::slice::from_ref(&gone)), "");
    let other = (r, "R5", Some(json!({"id": "R5", "name": "x"})), route("R5"));
    let led = (Kind::Alignment, "a1", along("R1"), along("R5"));
    assert_eq!(may(r, "R1", &[gone.clone(), other, led]), "");
    let named = (r, "R9", None, Some(json!({"id": "R9", "name": "y"})));
    let led = (Kind::Alignment, "a1", along("R1"), along("R9"));
    assert_eq!(may(r, "R1", &[gone, named.clone(), led.clone()]), "R9");
    let stays = (r, "R1", route("R1"), Some(json!({"id": "R1", "name": "z"})));
    assert_eq!(may(r, "R1", &[stays, named, led]), "");
}

#[test]
fn the_line_and_the_network_as_wholes() {
    let mut kinds = Scope::line("A");
    kinds.kind = Some("structure".into());
    let d = data(vec![
        grant(1, "user:ann", "route_admin", Scope::line("A")),
        grant(2, "user:bob", "designer", kinds),
        grant(3, "user:cid", "network_admin", Scope::network()),
    ]);
    let (ann, bob, cid) = (
        d.compile("ann", &NoModels),
        d.compile("bob", &NoModels),
        d.compile("cid", &NoModels),
    );
    assert!(ann.allows(Permission::Edit, &Target::Line("A")));
    assert_eq!(ann.model_role("A"), Some(Role::Admin));
    assert!(!ann.allows(Permission::See, &Target::Network));
    assert!(!bob.allows(Permission::See, &Target::Line("A")));
    assert!(cid.allows(Permission::ManageRights, &Target::Network) && cid.sees_everything());
    assert_eq!(d.network_admins(), vec!["cid".to_owned()]);
    // Who gives what: the line admin within line A only.
    assert!(ann.manages(&Scope::line("A")));
    assert!(ann.manages(&Scope {
        line: Some("A".into()),
        route: Some("R1".into()),
        ..Scope::default()
    }));
    assert!(!ann.manages(&Scope::line("B")) && !ann.manages(&Scope::network()));
    assert!(cid.manages(&Scope::line("B")));
    // A deny of managing a part of A takes managing A whole.
    let d = data(vec![
        grant(1, "user:ann", "route_admin", Scope::line("A")),
        deny(
            2,
            "user:ann",
            Some("route_admin"),
            Scope {
                line: Some("A".into()),
                kind: Some("section".into()),
                ..Scope::default()
            },
        ),
    ]);
    let ann = d.compile("ann", &NoModels);
    assert!(!ann.manages(&Scope::line("A")));
    assert!(!ann.allows(Permission::Edit, &Target::Line("A")));
    assert_eq!(ann.model_role("A"), Some(Role::Designer));
}

#[test]
fn see_as_a_user_is_both() {
    let d = data(vec![
        grant(1, "user:ann", "network_admin", Scope::network()),
        grant(2, "user:bob", "viewer", Scope::line("A")),
    ]);
    let both = d.compile("ann", &NoModels).and(d.compile("bob", &NoModels));
    assert_eq!(both.seeing_as(), Some("bob"));
    assert!(both.allows(Permission::See, &structure("A", "T1", at(0.0, 0.0))));
    assert!(!both.allows(Permission::See, &structure("B", "T1", at(0.0, 0.0))));
    assert!(!both.allows(Permission::Edit, &structure("A", "T1", at(0.0, 0.0))));
    assert!(!both.sees_everything());
    assert_eq!(both.model_role("A"), Some(Role::Viewer));
}

#[test]
fn scopes_are_checked() {
    let bad = [
        Scope {
            from_structure: Some("T1".into()),
            ..Scope::default()
        },
        Scope {
            library_file: Some("x".into()),
            ..Scope::default()
        },
        Scope {
            library_kind: Some("costs".into()),
            route: Some("R".into()),
            ..Scope::default()
        },
        Scope {
            kind: Some("tower".into()),
            ..Scope::default()
        },
        Scope {
            region: Some(vec![[0.0, 0.0], [1.0, f64::NAN], [1.0, 1.0]]),
            ..Scope::default()
        },
        Scope {
            line: Some(" ".into()),
            ..Scope::default()
        },
    ];
    for s in bad {
        assert!(s.check().is_err(), "{s:?}");
    }
    let good = Scope {
        line: Some("B".into()),
        library_kind: Some("costs".into()),
        ..Scope::default()
    };
    assert!(good.check().is_ok());
    assert_eq!(good.scope_kind(), "library_kind");
    assert_eq!(Scope::network().scope_kind(), "network");
    assert!(Subject::parse("crew").is_err());
}

/// A random scope over a tiny world: lines A, B; routes R1 (A), R2 (B);
/// structures T1..T4; two regions; kinds; libraries.
fn random_scope(r: &mut Rng) -> Scope {
    let mut s = Scope::default();
    if r.next().is_multiple_of(3) {
        s.line = Some(["A", "B"][(r.next() % 2) as usize].into());
    }
    match r.next() % 6 {
        0 => s.route = Some(["R1", "R2"][(r.next() % 2) as usize].into()),
        1 => {
            s.region = Some(if r.next().is_multiple_of(2) {
                vec![[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0]]
            } else {
                vec![[40.0, 40.0], [100.0, 40.0], [100.0, 100.0]]
            })
        }
        2 => s.kind = Some(["structure", "section", "meta"][(r.next() % 3) as usize].into()),
        3 => s.object = Some(format!("T{}", 1 + r.next() % 4)),
        4 => {
            s.library_kind = Some(["costs", "cables"][(r.next() % 2) as usize].into());
            if r.next().is_multiple_of(2) {
                s.library_file = Some("f1".into());
            }
        }
        _ => {}
    }
    s
}

/// A target of the tiny world: line, kind, id, bounds, routes, library.
type WorldTarget = (
    String,
    Kind,
    String,
    Option<Bounds>,
    Vec<String>,
    Option<(String, String)>,
);

/// Every target of the tiny world.
fn world() -> Vec<WorldTarget> {
    let mut v = Vec::new();
    for (line, route) in [("A", "R1"), ("B", "R2")] {
        for k in 1..=4 {
            let x = (k as f64) * 22.0;
            v.push((
                line.to_owned(),
                Kind::Structure,
                format!("T{k}"),
                Some(Bounds::new([x, x], [x + 5.0, x + 5.0])),
                vec![route.to_owned()],
                None,
            ));
        }
        v.push((
            line.to_owned(),
            Kind::Section,
            "S1".into(),
            Some(Bounds::new([20.0, 20.0], [70.0, 70.0])),
            vec![route.to_owned()],
            None,
        ));
        v.push((
            line.to_owned(),
            Kind::Meta,
            "line".into(),
            None,
            vec![],
            None,
        ));
        for (k, f) in [("costs", "f1"), ("cables", "f1"), ("cables", "f2")] {
            v.push((
                line.to_owned(),
                Kind::Library,
                format!("{k}/{f}"),
                None,
                vec![],
                Some((k.into(), f.into())),
            ));
        }
    }
    v
}

/// The property (ADR-0013 phase 7's tests): over random roles and
/// assignments, (1) a permission is allowed only with a grant covering
/// the target with it, (2) never with a deny covering it, (3) a permission
/// needing see only with see, (4) the order of assignments changes
/// nothing, (5) adding a deny never allows more, adding a grant never
/// less; (6) a user without assignments has nothing.
#[test]
fn property_random_assignments() {
    let mut r = Rng(0x5eed_7a11);
    let roles = [
        "viewer",
        "designer",
        "checker",
        "library_maintainer",
        "route_admin",
        "odd",
    ];
    let world = world();
    let resolve = Parts(
        vec![(Kind::Structure, "T1".into())],
        ["A".to_owned()].into(),
    );
    for round in 0..300 {
        let mut d = data(vec![]);
        d.roles.insert(
            "odd".into(),
            (Perms::of(&[Permission::Edit, Permission::Lock]), false),
        );
        let n = 1 + (r.next() % 6) as usize;
        for id in 0..n {
            let subject = ["user:ann", "group:crew"][(r.next() % 2) as usize];
            let role = roles[(r.next() % roles.len() as u64) as usize];
            let scope = random_scope(&mut r);
            let a = if r.next().is_multiple_of(4) {
                deny(
                    id as i64,
                    subject,
                    (r.next().is_multiple_of(2)).then_some(role),
                    scope,
                )
            } else {
                grant(id as i64, subject, role, scope)
            };
            d.assignments.push(a);
        }
        let ann = d.compile("ann", &resolve);
        let mut shuffled = d.clone();
        shuffled.assignments.reverse();
        let ann_rev = shuffled.compile("ann", &resolve);
        let mut more_deny = d.clone();
        more_deny
            .assignments
            .push(deny(99, "user:ann", None, random_scope(&mut r)));
        let ann_deny = more_deny.compile("ann", &resolve);
        let mut more_grant = d.clone();
        more_grant
            .assignments
            .push(grant(98, "user:ann", "designer", random_scope(&mut r)));
        let ann_grant = more_grant.compile("ann", &resolve);
        let none = data(vec![]).compile("ann", &resolve);
        for (line, kind, id, bounds, routes, _) in &world {
            let t = Target::object(
                line,
                *kind,
                id,
                Placement {
                    bounds: *bounds,
                    routes,
                },
            );
            for p in Permission::ALL {
                let ok = ann.allows(p, &t);
                let (_, grants, denies) = ann.explain(p, &t);
                if ok {
                    assert!(
                        !grants.is_empty(),
                        "round {round}: {p:?} {id} without a grant"
                    );
                    assert!(
                        denies.is_empty(),
                        "round {round}: {p:?} {id} denied yet allowed"
                    );
                }
                if ok && p.needs_see() {
                    assert!(
                        ann.allows(Permission::See, &t),
                        "round {round}: {p:?} without see"
                    );
                }
                assert_eq!(ok, ann_rev.allows(p, &t), "round {round}: order");
                assert!(
                    !ann_deny.allows(p, &t) || ok,
                    "round {round}: a deny allowed more"
                );
                assert!(
                    ann_grant.allows(p, &t) || !ok,
                    "round {round}: a grant allowed less"
                );
                assert!(!none.allows(p, &t));
            }
        }
        for line in ["A", "B"] {
            assert_eq!(
                ann.allows(Permission::See, &Target::Line(line)),
                ann_rev.allows(Permission::See, &Target::Line(line))
            );
            // Seeing the line whole means seeing each of its objects.
            if ann.sees_whole_line(line) {
                for (l, kind, id, bounds, routes, _) in &world {
                    if l == line {
                        let t = Target::object(
                            l,
                            *kind,
                            id,
                            Placement {
                                bounds: *bounds,
                                routes,
                            },
                        );
                        assert!(
                            ann.allows(Permission::See, &t),
                            "round {round}: {line} {id} {:#?}",
                            d.assignments
                        );
                    }
                }
            }
        }
    }
}

/// The server's unit of work (`Session::atomically`): a command refused
/// after it ran (its objects decided by the rights) leaves nothing — the
/// line in memory, the file, the log; and the roles come from the role
/// source when one is set.
#[test]
fn a_refusal_after_the_command_leaves_nothing() {
    use std::sync::Arc;
    struct Roles;
    impl crate::RoleSource for Roles {
        fn role(&self, user: &str) -> Option<Role> {
            (user == "zed").then_some(Role::Designer)
        }
    }
    let line = crate::in_place_tests::rich();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-rights-unit-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    for ext in ["", "-wal", "-shm"] {
        std::fs::remove_file(format!("{}{ext}", path.display())).ok();
    }
    let mut s = crate::Session::open(&path).unwrap();
    s.import(&line, "ana").unwrap();
    let id = s.line().structures[1].id.clone();
    let p = s.line().structures[1].position;
    let seq = s.last_seq().unwrap();
    let moved = crate::Command::MoveStructure {
        id: id.clone(),
        position: [p[0] + 3.0, p[1], p[2]],
    };
    let refused = s.atomically(|s| {
        let a = s.with_line("main", |s| s.apply("ana", moved.clone()))?;
        assert!(a.objects.contains(&(Kind::Structure, id.clone())));
        Err::<(), _>(crate::SessionError::Refused("decided after it ran".into()))
    });
    assert!(refused.is_err());
    assert_eq!(
        s.line().structure(&id).unwrap().position,
        p,
        "the line put back"
    );
    assert_eq!(s.last_seq().unwrap(), seq, "no log entry kept");
    drop(s);
    let mut s = crate::Session::open(&path).unwrap();
    assert_eq!(
        s.line().structure(&id).unwrap().position,
        p,
        "nothing in the file"
    );
    // The roles from the role source: zed is a designer, ana nobody.
    s.set_role_source(Some(Arc::new(Roles)));
    assert_eq!(s.role("zed").unwrap(), Some(Role::Designer));
    assert_eq!(s.role("ana").unwrap(), None);
    s.apply("zed", moved).unwrap();
    assert!(
        s.apply("ana", crate::Command::MoveStructure { id, position: p })
            .is_err()
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// The network's own library (phase 9): covered by scopes of no line, no
/// place and no object kind but `library`; a maintainer of one kind holds
/// nothing of another; a grant naming an entry covers only it, a deny
/// naming one covers its file and kind too.
/// An entry of a route's library set is decided as the entry of its
/// library file: by its kind, its file and its id.
#[test]
fn a_routes_library_entry_is_its_files_entry() {
    let id = crate::country::route_entry_id("cables", "acsr.ohlw", "drake", "0123456789abcdef");
    let of = |id: &str| -> [bool; 3] {
        let kind = |k: &str| Scope {
            library_kind: Some(k.into()),
            ..Scope::line("A")
        };
        let mut other = kind("cables");
        other.library_file = Some("acsr.ohlw".into());
        other.library_entry = Some("lark".into());
        let d = data(vec![
            grant(1, "user:ann", "designer", kind("cables")),
            grant(2, "user:bob", "designer", kind("costs")),
            grant(3, "user:cid", "designer", other),
        ]);
        ["ann", "bob", "cid"].map(|u| {
            let t = Target::object("A", Kind::Library, id, Placement::default());
            d.compile(u, &NoModels).allows(Permission::Edit, &t)
        })
    };
    assert_eq!(of(&id), [true, false, false]);
    assert_eq!(of("cables/acsr.ohlw"), [true, false, false]);
    assert_eq!(of(&id.replace("drake", "lark")), [true, false, true]);
}

#[test]
fn the_country_library_is_of_no_line() {
    let cables = Target::CountryLibrary {
        kind: "cables",
        file: Some("acsr.ohlw"),
        entry: Some("drake"),
    };
    let kind = Target::CountryLibrary {
        kind: "cables",
        file: None,
        entry: None,
    };
    let costs = Target::CountryLibrary {
        kind: "costs",
        file: None,
        entry: None,
    };
    let of_kind = |k: &str| Scope {
        library_kind: Some(k.into()),
        ..Scope::default()
    };
    let mut entry = of_kind("cables");
    entry.library_file = Some("acsr.ohlw".into());
    entry.library_entry = Some("drake".into());
    let mut on_line = of_kind("cables");
    on_line.line = Some("A".into());
    let d = data(vec![
        grant(1, "user:ann", "library_maintainer", of_kind("cables")),
        grant(2, "user:bob", "designer", Scope::line("A")),
        grant(3, "user:bob", "viewer", on_line),
        grant(4, "user:cid", "viewer", entry.clone()),
    ]);
    let ann = d.compile("ann", &NoModels);
    let bob = d.compile("bob", &NoModels);
    let cid = d.compile("cid", &NoModels);
    for p in [Permission::See, Permission::Review, Permission::Lock] {
        assert!(ann.allows(p, &cables) && ann.allows(p, &kind), "{p:?}");
        assert!(!ann.allows(p, &costs), "{p:?}");
    }
    // A line's designer, or a library kind on a line: not the network's.
    for t in [&cables, &kind] {
        assert!(!bob.allows(Permission::See, t));
        assert!(!bob.allows(Permission::Request, t));
    }
    // Their own line's library files: yes.
    assert!(bob.allows(
        Permission::Request,
        &Target::Library {
            line: "A",
            kind: "cables",
            file: "acsr.ohlw",
            entry: Some("drake"),
        }
    ));
    // An entry's grant: that entry only.
    assert!(cid.allows(Permission::See, &cables));
    assert!(!cid.allows(Permission::See, &kind));
    // An entry's deny: its file and kind too, whatever the order.
    for order in [false, true] {
        let mut v = vec![
            grant(1, "user:ann", "library_maintainer", of_kind("cables")),
            deny(2, "user:ann", None, entry.clone()),
        ];
        if order {
            v.reverse();
        }
        let ann = data(v).compile("ann", &NoModels);
        assert!(!ann.allows(Permission::See, &cables));
        assert!(!ann.allows(Permission::Lock, &kind));
        assert!(ann.allows(
            Permission::See,
            &Target::CountryLibrary {
                kind: "cables",
                file: Some("acsr.ohlw"),
                entry: Some("other"),
            }
        ));
    }
    // A network admin: everything.
    let d = data(vec![grant(
        1,
        "user:ann",
        "network_admin",
        Scope::network(),
    )]);
    let ann = d.compile("ann", &NoModels);
    assert!(ann.allows(Permission::Lock, &costs));
}

#[test]
fn a_region_whose_edges_cross_is_refused() {
    // 2026-11-28: a polygon drawn on OHL-Server's map.
    let square = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let bow = vec![[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]];
    let l_shape = vec![
        [0.0, 0.0],
        [5.0, 0.0],
        [10.0, 0.0],
        [10.0, 5.0],
        [5.0, 5.0],
        [5.0, 10.0],
        [0.0, 10.0],
    ];
    let back = vec![
        [0.0, 0.0],
        [10.0, 0.0],
        [10.0, 5.0],
        [12.0, 0.0],
        [12.0, 5.0],
    ];
    assert!(!region_self_crosses(&square));
    assert!(!region_self_crosses(&l_shape));
    assert!(region_self_crosses(&bow));
    assert!(region_self_crosses(&back));
    let region = |r: Vec<[f64; 2]>| Scope {
        region: Some(r),
        ..Scope::default()
    };
    assert!(region(l_shape).check().is_ok());
    assert!(region(bow).check().is_err());
}

fn on_routes<'a>(kind: Kind, id: &'a str, routes: &'a [String]) -> Target<'a> {
    Target::Object {
        line: "A",
        kind,
        id,
        at: Placement {
            bounds: Some(Bounds::new([5.0, 5.0], [6.0, 6.0])),
            routes,
        },
    }
}

fn route_scope(r: &str) -> Scope {
    Scope {
        line: Some("A".into()),
        route: Some(r.into()),
        ..Scope::default()
    }
}

/// C2 (the one country-wide model's item 5): a section, jumper or spacer
/// on several routes is edited, made or removed only with the permission
/// on each of its routes; seen with any one. A structure on several routes
/// keeps phase 8's rule (any of its routes); an object on one route as
/// before.
#[test]
fn a_section_on_several_routes_needs_edit_on_each() {
    let both: Vec<String> = vec!["R1".into(), "R2".into()];
    let one: Vec<String> = vec!["R1".into()];
    // ann: designer on R1 only; bob: designer on R1 and on R2; cid:
    // designer on R1, viewer on R2.
    let d = data(vec![
        grant(1, "user:ann", "designer", route_scope("R1")),
        grant(2, "user:bob", "designer", route_scope("R1")),
        grant(3, "user:bob", "designer", route_scope("R2")),
        grant(4, "user:cid", "designer", route_scope("R1")),
        grant(5, "user:cid", "viewer", route_scope("R2")),
    ]);
    let (ann, bob, cid) = (
        d.compile("ann", &NoModels),
        d.compile("bob", &NoModels),
        d.compile("cid", &NoModels),
    );
    for kind in ON_EACH_ROUTE {
        let shared = on_routes(kind, "S1", &both);
        let alone = on_routes(kind, "S2", &one);
        for p in [Permission::Edit, Permission::Create, Permission::Delete] {
            assert!(!ann.allows(p, &shared), "{kind:?} {p:?}");
            assert!(bob.allows(p, &shared), "{kind:?} {p:?}");
            assert!(!cid.allows(p, &shared), "{kind:?} {p:?}");
            assert!(ann.allows(p, &alone) && cid.allows(p, &alone));
        }
        // Seen with any one of its routes.
        for u in [&ann, &bob, &cid] {
            assert!(u.allows(Permission::See, &shared));
        }
    }
    // A tower on both routes: any of them (phase 8's rules decide the
    // rest).
    let tower = on_routes(Kind::Structure, "T1", &both);
    assert!(ann.allows(Permission::Edit, &tower));
    // A grant naming no route (the line, the network, a region holding
    // it, a kind) covers every route at once.
    let d = data(vec![
        grant(1, "user:ann", "designer", Scope::line("A")),
        grant(
            2,
            "user:bob",
            "designer",
            Scope {
                region: Some(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]),
                ..Scope::default()
            },
        ),
        grant(
            3,
            "user:cid",
            "designer",
            Scope {
                line: Some("A".into()),
                kind: Some("section".into()),
                ..Scope::default()
            },
        ),
    ]);
    let shared = on_routes(Kind::Section, "S1", &both);
    for u in ["ann", "bob", "cid"] {
        assert!(
            d.compile(u, &NoModels).allows(Permission::Edit, &shared),
            "{u}"
        );
    }
    // A part of R1 holding the section and a grant on R2: both needed —
    // the part alone does not cover the section on R2.
    let part = || Scope {
        line: Some("A".into()),
        route: Some("R1".into()),
        from_structure: Some("T1".into()),
        to_structure: Some("T9".into()),
        ..Scope::default()
    };
    let d = data(vec![grant(1, "user:ann", "designer", part())]);
    let resolve = Parts(vec![(Kind::Section, "S1".into())], BTreeSet::new());
    let ann = d.compile("ann", &resolve);
    assert!(!ann.allows(Permission::Edit, &shared));
    assert!(ann.allows(Permission::See, &shared));
    let d = data(vec![
        grant(1, "user:ann", "designer", part()),
        grant(2, "user:ann", "designer", route_scope("R2")),
    ]);
    assert!(d.compile("ann", &resolve).allows(Permission::Edit, &shared));
    // A deny on one of its routes denies it, whatever is granted.
    let d = data(vec![
        grant(1, "user:ann", "designer", Scope::line("A")),
        deny(2, "user:ann", Some("designer"), route_scope("R2")),
    ]);
    let ann = d.compile("ann", &NoModels);
    assert!(!ann.allows(Permission::Edit, &shared));
    assert!(ann.allows(Permission::Edit, &on_routes(Kind::Section, "S2", &one)));
}

/// C2: a route as a whole — granted by a scope of the route whole, its
/// line or the network; not by a part of it, a region, a kind or an
/// object on it; denied by any deny that may touch it. The shipped
/// route admin (line_admin before C2, its old name taken for one release)
/// manages rights on its route.
#[test]
fn a_route_whole_and_its_admin() {
    let d = data(vec![
        grant(1, "user:ann", "route_admin", route_scope("R1")),
        grant(2, "user:bob", "route_admin", Scope::line("A")),
        grant(
            3,
            "user:cid",
            "route_admin",
            Scope {
                line: Some("A".into()),
                route: Some("R1".into()),
                kind: Some("structure".into()),
                ..Scope::default()
            },
        ),
    ]);
    let r1 = Target::Route {
        line: "A",
        route: "R1",
    };
    let r2 = Target::Route {
        line: "A",
        route: "R2",
    };
    let other = Target::Route {
        line: "B",
        route: "R9",
    };
    let (ann, bob, cid) = (
        d.compile("ann", &NoModels),
        d.compile("bob", &NoModels),
        d.compile("cid", &NoModels),
    );
    for p in [Permission::ManageRights, Permission::Lock, Permission::Edit] {
        assert!(ann.allows(p, &r1) && !ann.allows(p, &r2) && !ann.allows(p, &other));
        assert!(bob.allows(p, &r1) && bob.allows(p, &r2) && !bob.allows(p, &other));
        assert!(
            !cid.allows(p, &r1),
            "a kind on a route is not the route whole"
        );
    }
    assert!(ann.manages(&route_scope("R1")) && !ann.manages(&route_scope("R2")));
    // A deny that may touch the route: a region on its line, the route.
    let d = data(vec![
        grant(1, "user:ann", "route_admin", route_scope("R1")),
        deny(
            2,
            "user:ann",
            Some("viewer"),
            Scope {
                region: Some(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]),
                ..Scope::default()
            },
        ),
    ]);
    assert!(!d.compile("ann", &NoModels).allows(Permission::See, &r1));
    // The shipped roles: line_admin is route_admin, the old name an alias.
    assert_eq!(role_alias("line_admin"), "route_admin");
    assert_eq!(role_alias("designer"), "designer");
    assert!(!RightsData::shipped().roles.contains_key("line_admin"));
}

/// C2: the routes that are built or protected, by model.
#[test]
fn guarded_routes_of_a_model() {
    let mut d = data(vec![]);
    for (id, line, built, protected) in [
        ("R1", "A", true, false),
        ("R2", "A", false, true),
        ("R3", "A", false, false),
        ("R4", "B", true, true),
    ] {
        d.routes.insert(
            id.into(),
            RouteSettings {
                line: line.into(),
                owner_group: None,
                built,
                protected,
                by: "test".into(),
            },
        );
    }
    let a: Vec<&str> = d.guarded_routes("A").into_keys().collect();
    assert_eq!(a, ["R1", "R2"]);
    assert_eq!(d.routes["R1"].guard_word(), "built");
    assert_eq!(d.routes["R4"].guard_word(), "built and protected");
    assert_eq!(d.routes["R3"].guard_word(), "");
}
