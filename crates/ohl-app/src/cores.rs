// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Work split over every core, one way for the whole application (code
//! review 2026-12-20, C1): [`ohl_terrain::pieces::on_every_core`] over
//! parts of the items.

/// `f` of each of `items`, in their order, worked out on every core by
/// parts of `per` items (at least one), each part taken in turn by one of
/// as many threads as cores; each answer is the one `f` gives alone. A
/// panic in one is raised again here.
pub fn map_by_parts<T: Sync, U: Send>(
    items: &[T],
    per: usize,
    f: impl Fn(&T) -> U + Sync,
) -> Vec<U> {
    let parts: Vec<&[T]> = items.chunks(per.max(1)).collect();
    each_part(&parts, |part| part.iter().map(&f).collect::<Vec<U>>())
        .into_iter()
        .flatten()
        .collect()
}

/// `f` of each of `parts`, in their order, worked out on every core (one
/// thread a core, each part taken in turn).
pub fn each_part<T: Sync, U: Send>(parts: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let made =
        ohl_terrain::pieces::on_every_core(parts, |p| Ok::<_, std::convert::Infallible>(f(p)));
    let Ok(made) = made;
    made
}

/// The number of cores (one where it cannot be told).
pub fn count() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

#[cfg(test)]
mod tests {
    /// In their order, each as alone, whatever the parts; a panic raised
    /// again with its own message.
    #[test]
    fn parts_give_each_answer_in_order() {
        let items: Vec<u64> = (0..10_007).collect();
        let want: Vec<u64> = items.iter().map(|k| k * k + 1).collect();
        for per in [0, 1, 3, 1000, 20_000] {
            assert_eq!(
                super::map_by_parts(&items, per, |k| k * k + 1),
                want,
                "{per}"
            );
        }
        assert!(super::map_by_parts(&[] as &[u8], 4, |k| *k).is_empty());
        let raised = std::panic::catch_unwind(|| {
            super::map_by_parts(&items, 10, |k| {
                assert!(*k != 5_000, "the item 5000");
                *k
            })
        });
        let message = raised.unwrap_err();
        let text = message
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| message.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default();
        assert!(text.contains("the item 5000"), "{text}");
    }
}
