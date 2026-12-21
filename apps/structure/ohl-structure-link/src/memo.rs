// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The layout's repeated work kept within one run** (2026-11-28; speed
//! only: every result the same).
//!
//! A run of Lay out joints lays the tower out several times (the turns
//! weighed with and without, L19, L25, L28) and plans most joints many
//! times with exactly what it planned them with before; it also reads the
//! same text of the file into the joints in detail more than once. Both
//! are pure functions of what they are given, so within one run
//! ([`Scope`]) their answers are kept and given again:
//!
//! - [`plan`]: a joint's plan ([`crate::joint_layout::plan_joint_ctx`]) by
//!   the joint in detail, the settings and what the run tells the plan. The
//!   code's edge distances are asked of the model while planning, so each
//!   kept plan keeps what it asked and what it was answered: it is given
//!   again only where the same questions get the same answers now.
//! - [`details`]: the joints in detail and their model
//!   ([`crate::joints::joint_details_and_model`]) by the text of the file,
//!   the joints asked and the libraries (the same ones during a run).
//!
//! - [`warm`]: the plans a pass over the joints is about to ask for,
//!   worked out side by side on the machine's cores ([`set_threads`]) and
//!   kept, so that the pass — which stays in its order — finds them. A plan
//!   is a function of what it is given only: worked out on another thread
//!   it is the same plan.
//! - [`beside`] (O44 L35, 2026-12-06): two pieces of a run's work that
//!   read only what they are given worked out at the same time, one on
//!   another thread with its own kept work, which is then added to this
//!   thread's: the same answers as one after the other.
//!
//! "The same" is exact: a key of 128 bits made of every digit of every
//! number (a number's shortest text that reads back as the same number —
//! `0.0` and `-0.0` differ), and for a plan every value compared again
//! with what was kept. Nothing is kept beyond the run: outside a
//! [`Scope`] every call works its answer out.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt::Write as _;
use std::hash::Hasher;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ohl_structures::bolts::BoltLibrary;
use ohl_structures_fe::model::Model;

use crate::SectionLibrary;
use crate::joint_layout::{EdgeRule, JointPlan, LayoutSettings, PlanCtx};
use crate::joints::{Arrival, JointDetail, JointDetails};

/// A key of 128 bits.
pub(crate) type Key = (u64, u64);

/// The key of `bytes`: two hashes of them (the second one salted first, so
/// that the two are as good as independent).
fn key_of(bytes: &[u8]) -> Key {
    let mut a = std::collections::hash_map::DefaultHasher::new();
    let mut b = std::collections::hash_map::DefaultHasher::new();
    b.write_u64(0x9e37_79b9_7f4a_7c15);
    a.write(bytes);
    b.write(bytes);
    (a.finish(), b.finish())
}

/// The key of a joint in detail: of every value of it as text (a number's
/// shortest text that reads back as the same number).
fn joint_key(j: &JointDetail) -> Key {
    let mut text = String::with_capacity(32 << 10);
    let _ = write!(text, "{j:?}");
    key_of(text.as_bytes())
}

/// The key of a plan: the joint's and everything else it is made of.
fn plan_key(
    joint: Key,
    s: &LayoutSettings,
    except: &BTreeMap<String, String>,
    floors: &BTreeMap<String, (f64, String)>,
    limit: usize,
    ctx: &PlanCtx,
) -> Key {
    let mut text = String::with_capacity(4 << 10);
    let _ = write!(
        text,
        "{:x}.{:x}\u{1}{s:?}\u{1}{except:?}\u{1}{floors:?}\u{1}{limit}\u{1}{ctx:?}",
        joint.0, joint.1
    );
    key_of(text.as_bytes())
}

/// The code's edge rule as [`warm`] asks it from several threads.
pub(crate) type SharedEdge<'a> = &'a (dyn Fn(&Arrival, f64) -> Option<(f64, f64)> + Sync);

/// How many threads [`warm`] plans on (0: one per core of the machine).
static THREADS: AtomicUsize = AtomicUsize::new(0);

/// How many threads the layout plans joints on side by side (0, the
/// default: one per core of the machine; 1: one after another). The plans
/// are the same on any number.
pub fn set_threads(n: usize) {
    THREADS.store(n, Ordering::Relaxed);
}

pub(crate) fn threads() -> usize {
    match THREADS.load(Ordering::Relaxed) {
        0 => std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
        n => n,
    }
}

/// What a plan asked the code's edge rule, and its answer.
type Asked = (Arrival, u64, Option<(u64, u64)>);

/// A plan kept, with everything it was made of.
struct PlanKept {
    joint: JointDetail,
    settings: Arc<LayoutSettings>,
    except: BTreeMap<String, String>,
    floors: BTreeMap<String, (f64, String)>,
    limit: usize,
    ctx: PlanCtx,
    asked: Vec<Asked>,
    plan: JointPlan,
}

/// The joints in detail kept.
type DetailsKept = Result<(JointDetails, Option<Model>), String>;

/// The most text (bytes, summed over the entries) whose joints in detail
/// are kept: the oldest go first. A large tower's file is about 1 MB and
/// its joints in detail several times that in memory.
const DETAILS_BYTES: usize = 48 << 20;

#[derive(Default)]
struct Kept {
    plans: HashMap<Key, Vec<PlanKept>>,
    /// The last settings kept (the same ones over and over: shared).
    settings: Option<Arc<LayoutSettings>>,
    details: HashMap<Key, Arc<DetailsKept>>,
    /// The details' keys in the order kept, with their texts' lengths.
    order: VecDeque<(Key, usize)>,
    bytes: usize,
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// The tests' switch: no run on this thread keeps anything.
    static OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `f` with nothing kept (every plan and every joint in detail worked out
/// each time, as before 2026-11-28): for the tests comparing the two.
#[cfg(test)]
pub(crate) fn without<R>(f: impl FnOnce() -> R) -> R {
    OFF.with(|o| o.set(true));
    let r = f();
    OFF.with(|o| o.set(false));
    r
}

/// One run: while it lives (on this thread), the repeated work is kept;
/// dropped, everything kept is let go. A scope inside another is the outer
/// one.
pub(crate) struct Scope {
    owner: bool,
}

impl Scope {
    /// The run starts.
    pub(crate) fn enter() -> Self {
        #[cfg(test)]
        if OFF.with(std::cell::Cell::get) {
            return Self { owner: false };
        }
        KEPT.with(|k| {
            let mut k = k.borrow_mut();
            if k.is_some() {
                Self { owner: false }
            } else {
                *k = Some(Kept::default());
                Self { owner: true }
            }
        })
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if self.owner {
            KEPT.with(|k| *k.borrow_mut() = None);
        }
    }
}

fn bits(x: Option<(f64, f64)>) -> Option<(u64, u64)> {
    x.map(|(a, b)| (a.to_bits(), b.to_bits()))
}

/// The plan kept under `key` for exactly these, the edge rule answering
/// now what it answered then.
#[allow(clippy::too_many_arguments)]
fn kept_plan<'a>(
    plans: &'a HashMap<Key, Vec<PlanKept>>,
    key: Key,
    j: &JointDetail,
    s: &LayoutSettings,
    edge: EdgeRule<'_>,
    except: &BTreeMap<String, String>,
    floors: &BTreeMap<String, (f64, String)>,
    limit: usize,
    ctx: &PlanCtx,
) -> Option<&'a JointPlan> {
    plans
        .get(&key)?
        .iter()
        .find(|e| {
            e.limit == limit
                && e.ctx == *ctx
                && e.except == *except
                && e.floors == *floors
                && (std::ptr::eq(&raw const *e.settings, s) || *e.settings == *s)
                && e.joint == *j
                && e.asked
                    .iter()
                    .all(|(a, thick, was)| bits(edge(a, f64::from_bits(*thick))) == *was)
        })
        .map(|e| &e.plan)
}

/// `work`'s plan, with what it asked the edge rule.
fn noted(
    edge: EdgeRule<'_>,
    work: impl FnOnce(EdgeRule<'_>) -> JointPlan,
) -> (JointPlan, Vec<Asked>) {
    let asked: RefCell<Vec<Asked>> = RefCell::new(Vec::new());
    let noting = |a: &Arrival, thick: f64| -> Option<(f64, f64)> {
        let r = edge(a, thick);
        let t = thick.to_bits();
        let mut list = asked.borrow_mut();
        if !list
            .iter()
            .any(|(b, u, _)| *u == t && b.end == a.end && b.member == a.member && b == a)
        {
            list.push((a.clone(), t, bits(r)));
        }
        r
    };
    let p = work(&noting);
    (p, asked.into_inner())
}

impl Kept {
    /// The settings, shared with the last ones kept when the same.
    fn settings_of(&mut self, s: &LayoutSettings) -> Arc<LayoutSettings> {
        match &self.settings {
            Some(x) if **x == *s => Arc::clone(x),
            _ => {
                let x = Arc::new(s.clone());
                self.settings = Some(Arc::clone(&x));
                x
            }
        }
    }
}

/// [`crate::joint_layout::plan_joint_ctx`]'s plan by `work`, or the one
/// kept for exactly these (see the module). `key`: the plan's key where
/// [`warm`] gave it (made of these very values).
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan(
    key: Option<Key>,
    j: &JointDetail,
    s: &LayoutSettings,
    edge: EdgeRule<'_>,
    except: &BTreeMap<String, String>,
    floors: &BTreeMap<String, (f64, String)>,
    limit: usize,
    ctx: &PlanCtx,
    work: impl FnOnce(EdgeRule<'_>) -> JointPlan,
) -> JointPlan {
    // (2026-12-11) A Cancel stops the run here ([`crate::progress`]).
    crate::progress::stop_if_asked();
    if KEPT.with(|k| k.borrow().is_none()) {
        return work(edge);
    }
    let key = key.unwrap_or_else(|| plan_key(joint_key(j), s, except, floors, limit, ctx));
    let found = KEPT.with(|k| {
        let k = k.borrow();
        kept_plan(
            &k.as_ref()?.plans,
            key,
            j,
            s,
            edge,
            except,
            floors,
            limit,
            ctx,
        )
        .cloned()
    });
    if let Some(p) = found {
        return p;
    }
    let (p, asked) = noted(edge, work);
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        let Some(k) = k.as_mut() else { return };
        let settings = k.settings_of(s);
        k.plans.entry(key).or_default().push(PlanKept {
            joint: j.clone(),
            settings,
            except: except.clone(),
            floors: floors.clone(),
            limit,
            ctx: ctx.clone(),
            asked,
            plan: p.clone(),
        });
    });
    p
}

/// The plans of `items` (a joint with what the run tells its plans, none
/// left out and no least cuts) worked out side by side and kept, those not
/// kept yet; each plan's key, for [`plan`] (item by item, in the order
/// given). Outside a run ([`Scope`]): nothing done, no keys.
pub(crate) fn warm(
    items: &[(&JointDetail, Vec<PlanCtx>)],
    s: &LayoutSettings,
    edge: SharedEdge<'_>,
    limit: usize,
    work: &(dyn Fn(&JointDetail, EdgeRule<'_>, &PlanCtx) -> JointPlan + Sync),
) -> Vec<Vec<Key>> {
    // (The plans kept taken out while the threads read them.)
    let Some(mut plans) = KEPT.with(|k| {
        k.borrow_mut()
            .as_mut()
            .map(|k| std::mem::take(&mut k.plans))
    }) else {
        return Vec::new();
    };
    // (2026-12-11) Each joint planned counted, and a Cancel stops it
    // ([`crate::progress`]).
    let progress = crate::progress::current();
    let planned = || {
        if let Some(p) = &progress {
            p.planned_one();
        }
    };
    let none = BTreeMap::new();
    let no_floors = BTreeMap::new();
    type Made = (Vec<Key>, Vec<(usize, JointPlan, Vec<Asked>)>);
    let one = |(j, ctxs): &(&JointDetail, Vec<PlanCtx>)| -> Made {
        let jk = joint_key(j);
        let mut keys = Vec::with_capacity(ctxs.len());
        let mut made = Vec::new();
        for (c, ctx) in ctxs.iter().enumerate() {
            let key = plan_key(jk, s, &none, &no_floors, limit, ctx);
            keys.push(key);
            if kept_plan(
                &plans,
                key,
                j,
                s,
                &|a, t| edge(a, t),
                &none,
                &no_floors,
                limit,
                ctx,
            )
            .is_none()
            {
                let (p, asked) = noted(&|a, t| edge(a, t), |e| work(j, e, ctx));
                made.push((c, p, asked));
            }
        }
        (keys, made)
    };
    let n = threads().min(items.len()).max(1);
    let mut out: Vec<Option<Made>> = Vec::new();
    out.resize_with(items.len(), || None);
    if n == 1 {
        for (k, item) in items.iter().enumerate() {
            out[k] = Some(one(item));
            planned();
        }
    } else {
        let next = AtomicUsize::new(0);
        let run = || {
            let mut mine = Vec::new();
            loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= items.len() {
                    break;
                }
                mine.push((k, one(&items[k])));
                planned();
            }
            mine
        };
        std::thread::scope(|sc| {
            let handles: Vec<_> = (0..n).map(|_| sc.spawn(run)).collect();
            for h in handles {
                match h.join() {
                    Ok(list) => {
                        for (k, m) in list {
                            out[k] = Some(m);
                        }
                    }
                    Err(e) => std::panic::resume_unwind(e),
                }
            }
        });
    }
    let mut keys = Vec::with_capacity(items.len());
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        let Some(k) = k.as_mut() else { return };
        let settings = k.settings_of(s);
        for ((j, ctxs), made) in items.iter().zip(out) {
            let (ks, made) = made.unwrap_or_default();
            for (c, plan, asked) in made {
                plans.entry(ks[c]).or_default().push(PlanKept {
                    joint: (*j).clone(),
                    settings: Arc::clone(&settings),
                    except: BTreeMap::new(),
                    floors: BTreeMap::new(),
                    limit,
                    ctx: ctxs[c].clone(),
                    asked,
                    plan,
                });
            }
            keys.push(ks);
        }
        k.plans = plans;
    });
    keys
}

/// A plan asked with members left out and least cuts: the joint, the
/// members left with why, the least cuts and what the run tells the plan.
pub(crate) type Ask<'a> = (
    &'a JointDetail,
    &'a BTreeMap<String, String>,
    &'a BTreeMap<String, (f64, String)>,
    PlanCtx,
);

/// A plan's work as [`warm_each`] asks it: the joint, the edge rule, the
/// members left out, the least cuts and what the run tells the plan.
pub(crate) type EachWork<'a> = dyn Fn(
        &JointDetail,
        EdgeRule<'_>,
        &BTreeMap<String, String>,
        &BTreeMap<String, (f64, String)>,
        &PlanCtx,
    ) -> JointPlan
    + Sync
    + 'a;

/// The plans of `items` (each with its members left out and least cuts)
/// worked out side by side and kept, those not kept yet (O44 L35,
/// 2026-12-06: the clash rounds' plans of a round), for [`plan`] to find —
/// as [`warm`]. Outside a run ([`Scope`]): nothing done.
pub(crate) fn warm_each(
    items: &[Ask<'_>],
    s: &LayoutSettings,
    edge: SharedEdge<'_>,
    limit: usize,
    work: &EachWork<'_>,
) {
    let Some(mut plans) = KEPT.with(|k| {
        k.borrow_mut()
            .as_mut()
            .map(|k| std::mem::take(&mut k.plans))
    }) else {
        return;
    };
    // (2026-12-11) Each joint planned counted, and a Cancel stops it
    // ([`crate::progress`]).
    let progress = crate::progress::current();
    let made = side_by_side(items, 2, |(j, except, floors, ctx)| {
        if let Some(p) = &progress {
            p.planned_one();
        }
        let key = plan_key(joint_key(j), s, except, floors, limit, ctx);
        if kept_plan(
            &plans,
            key,
            j,
            s,
            &|a, t| edge(a, t),
            except,
            floors,
            limit,
            ctx,
        )
        .is_some()
        {
            return None;
        }
        let (p, asked) = noted(&|a, t| edge(a, t), |e| work(j, e, except, floors, ctx));
        Some((key, p, asked))
    });
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        let Some(k) = k.as_mut() else { return };
        let settings = k.settings_of(s);
        for ((j, except, floors, ctx), m) in items.iter().zip(made) {
            let Some((key, plan, asked)) = m else {
                continue;
            };
            plans.entry(key).or_default().push(PlanKept {
                joint: (*j).clone(),
                settings: Arc::clone(&settings),
                except: (*except).clone(),
                floors: (*floors).clone(),
                limit,
                ctx: ctx.clone(),
                asked,
                plan,
            });
        }
        k.plans = plans;
    });
}

/// [`crate::joints::joint_details_and_model`]'s answer by `work`, or the
/// one kept for exactly this text, these joints and these libraries (the
/// run's own: the same ones while its scope lives).
pub(crate) fn details(
    text: &str,
    library: &SectionLibrary,
    bolts: &BoltLibrary,
    only: Option<&BTreeSet<String>>,
    work: impl FnOnce() -> DetailsKept,
) -> DetailsKept {
    if KEPT.with(|k| k.borrow().is_none()) {
        return work();
    }
    // (The text's own key, then with the joints asked and the libraries.)
    let of_text = key_of(text.as_bytes());
    let mut more = String::with_capacity(256);
    let _ = write!(
        more,
        "{:x}.{:x}.{}.{:x}.{:x}\u{1}{only:?}",
        of_text.0,
        of_text.1,
        text.len(),
        std::ptr::from_ref(library) as usize,
        std::ptr::from_ref(bolts) as usize
    );
    let key = key_of(more.as_bytes());
    let found = KEPT.with(|k| k.borrow().as_ref()?.details.get(&key).cloned());
    if let Some(r) = found {
        return (*r).clone();
    }
    let r = work();
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        let Some(k) = k.as_mut() else { return };
        k.keep_details(key, text.len(), Arc::new(r.clone()));
    });
    r
}

impl Kept {
    /// The joints in detail `r` of a text of `len` bytes kept under `key`,
    /// the oldest let go first beyond [`DETAILS_BYTES`].
    fn keep_details(&mut self, key: Key, len: usize, r: Arc<DetailsKept>) {
        if len > DETAILS_BYTES || self.details.contains_key(&key) {
            return;
        }
        while self.bytes + len > DETAILS_BYTES {
            let Some((old, n)) = self.order.pop_front() else {
                break;
            };
            self.details.remove(&old);
            self.bytes -= n;
        }
        self.details.insert(key, r);
        self.order.push_back((key, len));
        self.bytes += len;
    }

    /// What another thread's run kept (`other`) added to this: its plans
    /// after those kept here under the same key (in the order of the keys),
    /// its joints in detail not kept here (in the order it kept them). A
    /// kept answer is only ever given for exactly what it was made of, so
    /// which of two equal ones is found changes nothing.
    fn add(&mut self, other: Kept) {
        let mut plans: Vec<(Key, Vec<PlanKept>)> = other.plans.into_iter().collect();
        plans.sort_unstable_by_key(|(k, _)| *k);
        for (k, v) in plans {
            self.plans.entry(k).or_default().extend(v);
        }
        let Kept {
            mut details, order, ..
        } = other;
        for (key, len) in order {
            if let Some(r) = details.remove(&key) {
                self.keep_details(key, len, r);
            }
        }
    }
}

/// `other` and `mine` (O44 L35, 2026-12-06): `mine` on this thread and
/// `other` at the same time on another, with what a run keeps
/// ([`Scope`]): `other` starts with nothing kept and what it keeps is added
/// to this thread's afterwards ([`Kept::add`]). For two pieces of work
/// that read only what they are given — each the same answer as worked out
/// one after the other (`mine` first: so on one thread, [`set_threads`]).
pub(crate) fn beside<A: Send, B>(
    other: impl FnOnce() -> A + Send,
    mine: impl FnOnce() -> B,
) -> (A, B) {
    if threads() <= 1 {
        let b = mine();
        return (other(), b);
    }
    let kept_here = KEPT.with(|k| k.borrow().is_some());
    // (2026-12-11) The other thread counted into the same progress.
    let progress = crate::progress::current();
    std::thread::scope(|sc| {
        // (A layout's whole run on that thread: the main thread's stack.)
        let h = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(sc, move || {
                let _watched = progress.as_ref().map(crate::progress::watch);
                if kept_here {
                    KEPT.with(|k| *k.borrow_mut() = Some(Kept::default()));
                }
                let a = other();
                (a, KEPT.with(|k| k.borrow_mut().take()))
            })
            .expect("a thread for the layout");
        let b = mine();
        let (a, theirs) = match h.join() {
            Ok(x) => x,
            Err(e) => std::panic::resume_unwind(e),
        };
        if let Some(theirs) = theirs {
            KEPT.with(|k| {
                if let Some(k) = k.borrow_mut().as_mut() {
                    k.add(theirs);
                }
            });
        }
        (a, b)
    })
}

/// The stack of [`beside`]'s other thread (bytes): as a program's main
/// thread has, and more.
const STACK: usize = 64 << 20;

/// `f` of each of `items`, in their order — worked out side by side on the
/// machine's cores ([`set_threads`]) where there are at least `least` of
/// them, else one after another. For work that is a function of its item
/// alone: the same answers either way.
pub(crate) fn side_by_side<T: Sync, R: Send>(
    items: &[T],
    least: usize,
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let n = threads().min(items.len());
    if n <= 1 || items.len() < least {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let run = || {
        let mut mine = Vec::new();
        loop {
            let k = next.fetch_add(1, Ordering::Relaxed);
            if k >= items.len() {
                break;
            }
            mine.push((k, f(&items[k])));
        }
        mine
    };
    let mut out: Vec<Option<R>> = Vec::new();
    out.resize_with(items.len(), || None);
    std::thread::scope(|sc| {
        let handles: Vec<_> = (0..n).map(|_| sc.spawn(run)).collect();
        for h in handles {
            match h.join() {
                Ok(list) => {
                    for (k, r) in list {
                        out[k] = Some(r);
                    }
                }
                Err(e) => std::panic::resume_unwind(e),
            }
        }
    });
    out.into_iter().flatten().collect()
}
