//! Hoisted parts are written before the enclosing view's next content.
//!
//! Call [`Hoist::write`] while a view is polled to collect a part. The
//! enclosing [`HoistView`] writes the collected parts before its first
//! content or next replacement, in the order they were collected.
//!
//! Each part belongs to the innermost active collection. Collections are
//! active only during their view's polls, so interleaved views do not
//! collect each other's parts.

use std::{
    cell::Cell,
    collections::HashSet,
    hash::{BuildHasherDefault, Hash, Hasher},
    mem,
    pin::Pin,
    task::{Context, Poll, ready},
};

use pin_project_lite::pin_project;
use siphasher::sip128::{Hasher128, SipHasher13};
use topcoat_core::error::Result;

use crate::{First, Formatter, Rendered, Swap, View};

thread_local! {
    /// The collection of the view being polled on the current thread, if
    /// any.
    static COLLECTING: Cell<Option<Hoist>> = const { Cell::new(None) };
}

/// The key of a part hoisted at most once per content.
///
/// Include a type or tag in the key to distinguish different kinds of part
/// that happen to share an id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HoistKey(u128);

impl HoistKey {
    /// Creates the key of the part identified by `key`.
    pub fn new(key: impl Hash) -> Self {
        let mut hasher = SipHasher13::new();
        key.hash(&mut hasher);
        Self(hasher.finish128().as_u128())
    }
}

/// Passes the bits of a [`HoistKey`] through as its hash.
///
/// A key is already a high quality hash, so hashing it again only adds
/// work.
#[derive(Debug, Default)]
struct HoistKeyHasher(u64);

impl Hasher for HoistKeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(byte);
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn write_u128(&mut self, n: u128) {
        // Half of the bits of a key are enough to tell keys apart.
        self.0 = n as u64;
    }
}

/// The parts hoisted into one piece of content.
#[derive(Debug)]
pub struct Hoist {
    /// Allocated when the first part is hoisted.
    collected: Option<Box<Collected>>,
}

impl Hoist {
    /// Creates an empty collection.
    const fn new() -> Self {
        Self { collected: None }
    }

    /// Hoists the part `build` writes into the content of the enclosing
    /// view.
    ///
    /// The part is written before the enclosing view's next content, in the
    /// order parts were hoisted.
    ///
    /// # Panics
    ///
    /// Panics if no view is collecting hoisted parts. Spawned tasks do not
    /// inherit the collection.
    #[track_caller]
    pub fn write(build: impl FnOnce(&mut Formatter<'_>)) {
        Self::current(|collected| build(&mut Formatter::new(&mut collected.out)));
    }

    /// Hoists the part `build` writes into the content of the enclosing
    /// view, unless a part with the same key was already hoisted into that
    /// content.
    ///
    /// Use this when repeated parts have the same meaning. Each replacement
    /// starts a fresh collection, so the same key may appear in a later
    /// update. `build` runs only for a part that is kept.
    ///
    /// # Panics
    ///
    /// Panics if no view is collecting hoisted parts. Spawned tasks do not
    /// inherit the collection.
    #[track_caller]
    pub fn write_once(key: HoistKey, build: impl FnOnce(&mut Formatter<'_>)) {
        Self::current(|collected| {
            if collected.keys.insert(key) {
                build(&mut Formatter::new(&mut collected.out));
            }
        });
    }

    /// Runs `f` on what the view polled on the current thread collected.
    #[track_caller]
    fn current(f: impl FnOnce(&mut Collected)) {
        // The collection is taken out while `f` runs, so a part hoisted
        // while another part is written panics instead of interleaving.
        let Some(mut hoist) = COLLECTING.take() else {
            panic!(
                "no view is collecting hoisted parts: parts can only be hoisted while a \
                 page, layout, component, or shard body runs, and not while another part \
                 is written"
            );
        };
        f(hoist.collected.get_or_insert_default());
        COLLECTING.set(Some(hoist));
    }

    /// Runs `f` and adds the parts hoisted meanwhile to this collection.
    fn collecting<R>(&mut self, f: impl FnOnce() -> R) -> R {
        let _active = ActiveHoist::start(self);
        f()
    }

    /// Returns the bytes the collected parts take.
    fn len(&self) -> usize {
        self.collected
            .as_ref()
            .map_or(0, |collected| collected.out.html.len())
    }

    /// Writes the collected parts, leaving the collection empty.
    fn flush(&mut self) {
        if let Some(collected) = self.collected.take() {
            Rendered::write(|f| f.write_rendered(collected.out));
        }
    }
}

/// What a [`Hoist`] collected.
#[derive(Debug, Default)]
struct Collected {
    /// The parts, in the order they were hoisted.
    out: Rendered,
    /// The keys of the parts hoisted at most once.
    keys: HashSet<HoistKey, BuildHasherDefault<HoistKeyHasher>>,
}

/// Makes a [`Hoist`] the current thread's collection until dropped.
///
/// On drop, the collection moves back into its view and the outer view's
/// collection is put back in place, also when the polled view panics.
struct ActiveHoist<'a> {
    hoist: &'a mut Hoist,
    outer: Option<Hoist>,
}

impl<'a> ActiveHoist<'a> {
    /// Moves `hoist` into place as the current thread's collection.
    fn start(hoist: &'a mut Hoist) -> Self {
        let outer = COLLECTING.replace(Some(mem::replace(hoist, Hoist::new())));
        Self { hoist, outer }
    }
}

impl Drop for ActiveHoist<'_> {
    fn drop(&mut self) {
        if let Some(hoist) = COLLECTING.replace(self.outer.take()) {
            *self.hoist = hoist;
        }
    }
}

pin_project! {
    /// Collects the parts hoisted while a view is polled and writes them
    /// before the view's next content.
    ///
    /// A nested `HoistView` collects its own parts while it is polled.
    pub struct HoistView<V> {
        #[pin]
        view: V,
        hoist: Hoist,
    }
}

impl<V: View> HoistView<V> {
    /// Wraps `view` to collect the parts hoisted while it is polled.
    pub fn new(view: V) -> Self {
        Self {
            view,
            hoist: Hoist::new(),
        }
    }
}

impl<V: View> View for HoistView<V> {
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        let this = self.project();
        let mut first = ready!(this.hoist.collecting(|| this.view.poll_first(cx)))?;
        first.size_hint += this.hoist.len();
        Poll::Ready(Ok(first))
    }

    fn fmt_first(self: Pin<&mut Self>) {
        let this = self.project();
        this.hoist.flush();
        this.view.fmt_first();
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        let this = self.project();
        let mut swap = ready!(this.hoist.collecting(|| this.view.poll_swap(cx)))?;
        if let Some(swap) = &mut swap {
            swap.size_hint += this.hoist.len();
        }
        Poll::Ready(Ok(swap))
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        let this = self.project();
        this.hoist.flush();
        this.view.fmt_swap();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        panic::{AssertUnwindSafe, catch_unwind},
        pin::pin,
        task::Waker,
    };

    use topcoat_core::identity::{Identity, SiteKey};

    use super::*;
    use crate::{Liveness, RegionId};

    /// Hoists a comment carrying `text`.
    fn hoist_comment(text: &str) {
        Hoist::write(|f| f.write_comment(|f| f.write_str(text)));
    }

    fn region() -> RegionId {
        RegionId::new(Identity::ROOT, SiteKey::new(file!(), line!(), column!(), 0))
    }

    /// A view that hoists on every poll, then has live content and one
    /// replacement.
    ///
    /// The first poll for the first content is pending, so a test can
    /// interleave two probes.
    struct Probe {
        name: &'static str,
        polled_first: bool,
        polled_swap: bool,
    }

    impl Probe {
        fn new(name: &'static str) -> Self {
            Self {
                name,
                polled_first: false,
                polled_swap: false,
            }
        }
    }

    impl View for Probe {
        fn poll_first(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<First>> {
            hoist_comment(self.name);
            if mem::replace(&mut self.polled_first, true) {
                Poll::Ready(Ok(First {
                    liveness: Liveness::Live,
                    size_hint: "content".len(),
                }))
            } else {
                Poll::Pending
            }
        }

        fn fmt_first(self: Pin<&mut Self>) {
            Rendered::write(|f| f.write_str("content"));
        }

        fn poll_swap(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Result<Option<Swap>>> {
            if mem::replace(&mut self.polled_swap, true) {
                return Poll::Ready(Ok(None));
            }
            hoist_comment("swap");
            Poll::Ready(Ok(Some(Swap {
                region: region(),
                size_hint: "replacement".len(),
            })))
        }

        fn fmt_swap(self: Pin<&mut Self>) {
            Rendered::write(|f| f.write_str("replacement"));
        }
    }

    /// Polls `view` until its first content is ready.
    fn ready(mut view: Pin<&mut impl View>) {
        let mut cx = Context::from_waker(Waker::noop());
        while view.as_mut().poll_first(&mut cx).is_pending() {}
    }

    /// Returns the first content of a ready `view`.
    fn first(mut view: Pin<&mut impl View>) -> String {
        Rendered::capture(|| view.as_mut().fmt_first()).html
    }

    #[test]
    #[should_panic(expected = "collecting")]
    fn hoisting_outside_a_collecting_view_panics() {
        hoist_comment("x");
    }

    #[test]
    fn hoisted_parts_are_written_ahead_of_the_first_content() {
        let mut view = pin!(HoistView::new(Probe::new("a")));
        ready(view.as_mut());
        // The probe hoists once per poll and is ready on its second poll.
        assert_eq!(first(view.as_mut()), "<!--a--><!--a-->content");
    }

    #[test]
    fn hoisted_parts_are_written_ahead_of_the_next_replacement() {
        let mut view = pin!(HoistView::new(Probe::new("a")));
        let mut cx = Context::from_waker(Waker::noop());
        ready(view.as_mut());
        first(view.as_mut());

        assert!(matches!(
            view.as_mut().poll_swap(&mut cx),
            Poll::Ready(Ok(Some(_)))
        ));
        let replacement = Rendered::capture(|| view.as_mut().fmt_swap());
        assert_eq!(replacement.html, "<!--swap-->replacement");
        assert!(matches!(
            view.as_mut().poll_swap(&mut cx),
            Poll::Ready(Ok(None))
        ));
    }

    #[test]
    fn the_size_hints_cover_the_hoisted_parts() {
        let mut view = pin!(HoistView::new(Probe::new("a")));
        let mut cx = Context::from_waker(Waker::noop());

        assert!(view.as_mut().poll_first(&mut cx).is_pending());
        let Poll::Ready(Ok(first_hint)) = view.as_mut().poll_first(&mut cx) else {
            panic!("expected the first content to be ready");
        };
        assert_eq!(first_hint.size_hint, first(view.as_mut()).len());

        let Poll::Ready(Ok(Some(swap))) = view.as_mut().poll_swap(&mut cx) else {
            panic!("expected a replacement to be ready");
        };
        let replacement = Rendered::capture(|| view.as_mut().fmt_swap());
        assert_eq!(swap.size_hint, replacement.html.len());
    }

    #[test]
    fn interleaved_siblings_each_collect_their_own_parts() {
        let mut a = pin!(HoistView::new(Probe::new("a")));
        let mut b = pin!(HoistView::new(Probe::new("b")));
        let mut cx = Context::from_waker(Waker::noop());

        assert!(a.as_mut().poll_first(&mut cx).is_pending());
        assert!(b.as_mut().poll_first(&mut cx).is_pending());
        assert!(a.as_mut().poll_first(&mut cx).is_ready());
        assert!(b.as_mut().poll_first(&mut cx).is_ready());

        assert_eq!(first(a.as_mut()), "<!--a--><!--a-->content");
        assert_eq!(first(b.as_mut()), "<!--b--><!--b-->content");
    }

    #[test]
    fn a_nested_view_collects_its_own_parts_and_restores_the_outer_ones() {
        /// Hoists into the outer collection around polling an inner view.
        struct Outer<V> {
            inner: Pin<Box<V>>,
        }

        impl<V: View> View for Outer<V> {
            fn poll_first(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
                hoist_comment("outer");
                let inner = ready!(self.inner.as_mut().poll_first(cx))?;
                hoist_comment("outer again");
                Poll::Ready(Ok(First {
                    liveness: Liveness::Static,
                    size_hint: inner.size_hint + "[]".len(),
                }))
            }

            fn fmt_first(mut self: Pin<&mut Self>) {
                Rendered::write(|f| f.write_str("["));
                self.inner.as_mut().fmt_first();
                Rendered::write(|f| f.write_str("]"));
            }

            fn poll_swap(
                self: Pin<&mut Self>,
                _cx: &mut Context<'_>,
            ) -> Poll<Result<Option<Swap>>> {
                Poll::Ready(Ok(None))
            }

            fn fmt_swap(self: Pin<&mut Self>) {}
        }

        let mut view = pin!(HoistView::new(Outer {
            inner: Box::pin(HoistView::new(Probe::new("inner"))),
        }));
        ready(view.as_mut());
        // The outer view hoists on both of its polls and the inner view on
        // both of its own. Each part lands in the content of its own view.
        assert_eq!(
            first(view.as_mut()),
            "<!--outer--><!--outer--><!--outer again-->[<!--inner--><!--inner-->content]"
        );
    }

    #[test]
    fn a_view_that_panics_leaves_the_outer_collection_in_place() {
        /// Panics when polled.
        struct Panics;

        impl View for Panics {
            fn poll_first(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<First>> {
                panic!("boom");
            }

            fn fmt_first(self: Pin<&mut Self>) {}

            fn poll_swap(
                self: Pin<&mut Self>,
                _cx: &mut Context<'_>,
            ) -> Poll<Result<Option<Swap>>> {
                Poll::Ready(Ok(None))
            }

            fn fmt_swap(self: Pin<&mut Self>) {}
        }

        let mut outer = Hoist::new();
        outer.collecting(|| {
            let panicked = catch_unwind(AssertUnwindSafe(|| {
                ready(pin!(HoistView::new(Panics)).as_mut());
            }));
            assert!(panicked.is_err());
            hoist_comment("outer");
        });

        let out = Rendered::capture(|| outer.flush());
        assert_eq!(out.html, "<!--outer-->");
    }

    #[test]
    fn a_keyed_part_is_written_once_per_content() {
        /// Hoists the comments `a` and `b` under their own keys, twice
        /// over, whenever it is polled.
        struct OnceProbe {
            polled_first: bool,
            polled_swap: bool,
        }

        impl OnceProbe {
            fn hoist_twice() {
                for text in ["a", "b", "a", "b"] {
                    Hoist::write_once(HoistKey::new(("comment", text)), |f| {
                        f.write_comment(|f| f.write_str(text));
                    });
                }
            }
        }

        impl View for OnceProbe {
            fn poll_first(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<First>> {
                Self::hoist_twice();
                if mem::replace(&mut self.polled_first, true) {
                    Poll::Ready(Ok(First {
                        liveness: Liveness::Live,
                        size_hint: 0,
                    }))
                } else {
                    Poll::Pending
                }
            }

            fn fmt_first(self: Pin<&mut Self>) {
                Rendered::write(|f| f.write_str("content"));
            }

            fn poll_swap(
                mut self: Pin<&mut Self>,
                _cx: &mut Context<'_>,
            ) -> Poll<Result<Option<Swap>>> {
                if mem::replace(&mut self.polled_swap, true) {
                    return Poll::Ready(Ok(None));
                }
                Self::hoist_twice();
                Poll::Ready(Ok(Some(Swap {
                    region: region(),
                    size_hint: 0,
                })))
            }

            fn fmt_swap(self: Pin<&mut Self>) {
                Rendered::write(|f| f.write_str("replacement"));
            }
        }

        let mut view = pin!(HoistView::new(OnceProbe {
            polled_first: false,
            polled_swap: false,
        }));
        let mut cx = Context::from_waker(Waker::noop());

        // Two polls, each hoisting both keys twice, keep one part per key.
        ready(view.as_mut());
        assert_eq!(first(view.as_mut()), "<!--a--><!--b-->content");

        // The replacement is fresh content, so the keys are hoisted again.
        assert!(matches!(
            view.as_mut().poll_swap(&mut cx),
            Poll::Ready(Ok(Some(_)))
        ));
        let replacement = Rendered::capture(|| view.as_mut().fmt_swap());
        assert_eq!(replacement.html, "<!--a--><!--b-->replacement");
    }

    #[test]
    fn keys_hash_by_value() {
        assert_eq!(HoistKey::new(("dep", 1_u8)), HoistKey::new(("dep", 1_u8)));
        assert_ne!(HoistKey::new(("dep", 1_u8)), HoistKey::new(("dep", 2_u8)));
        assert_ne!(HoistKey::new(("dep", 1_u8)), HoistKey::new(("other", 1_u8)));
    }
}
