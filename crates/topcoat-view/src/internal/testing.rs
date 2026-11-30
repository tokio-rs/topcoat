//! Views and helpers shared by the tests of this module.

use std::{
    pin::Pin,
    task::{Context, Poll, Waker},
};

use topcoat_core::{
    error::{Error, Result},
    identity::{Identity, SiteKey},
};

use crate::{Liveness, RegionId, Rendered, View};

/// Returns a region that differs for every `ordinal`.
pub(crate) fn region(ordinal: u32) -> RegionId {
    RegionId::new(Identity::ROOT, SiteKey::new(file!(), 0, 0, ordinal))
}

/// Returns the HTML `content` between the markers of `region`.
pub(crate) fn marked(region: RegionId, content: &str) -> String {
    Rendered::capture(|| {
        Rendered::write(|f| {
            f.write_region_start(region);
            f.write_str_unescaped(content);
            f.write_region_end(region);
        });
    })
    .html
}

/// A view that writes `text`, and `text` followed by `!` for each of its
/// replacements.
pub(crate) struct Leaf {
    text: &'static str,
    /// The polls that return pending before the first content is ready.
    pending: usize,
    /// The replacements left, or `None` for a static leaf.
    replacements: Option<usize>,
    region: RegionId,
}

impl Leaf {
    pub(crate) fn new(text: &'static str) -> Self {
        Self {
            text,
            pending: 0,
            replacements: None,
            region: region(0),
        }
    }

    pub(crate) fn pending(mut self, polls: usize) -> Self {
        self.pending = polls;
        self
    }

    pub(crate) fn live(mut self, region: RegionId, replacements: usize) -> Self {
        self.region = region;
        self.replacements = Some(replacements);
        self
    }
}

impl View for Leaf {
    fn poll_first(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
        if self.pending > 0 {
            self.pending -= 1;
            return Poll::Pending;
        }
        Poll::Ready(Ok(match self.replacements {
            Some(_) => Liveness::Live,
            None => Liveness::Static,
        }))
    }

    fn fmt_first(self: Pin<&mut Self>) {
        Rendered::write(|f| f.write_str(self.text));
    }

    fn poll_swap(
        mut self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
    ) -> Poll<Result<Option<RegionId>>> {
        match &mut self.replacements {
            Some(left) if *left > 0 => {
                *left -= 1;
                Poll::Ready(Ok(Some(self.region)))
            }
            _ => Poll::Ready(Ok(None)),
        }
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        Rendered::write(|f| {
            f.write_str(self.text);
            f.write_str("!");
        });
    }
}

/// A view that fails.
pub(crate) struct Fails;

impl View for Fails {
    fn poll_first(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
        Poll::Ready(Err(Error::msg("boom")))
    }

    fn fmt_first(self: Pin<&mut Self>) {}

    fn poll_swap(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Option<RegionId>>> {
        Poll::Ready(Ok(None))
    }

    fn fmt_swap(self: Pin<&mut Self>) {}
}

/// Polls `view` once for its first content.
pub(crate) fn poll_first(view: Pin<&mut impl View>) -> Poll<Result<Liveness>> {
    view.poll_first(&mut Context::from_waker(Waker::noop()))
}

/// Polls `view` once for a replacement.
pub(crate) fn poll_swap(view: Pin<&mut impl View>) -> Poll<Result<Option<RegionId>>> {
    view.poll_swap(&mut Context::from_waker(Waker::noop()))
}

/// Returns the first content `view` writes.
pub(crate) fn fmt_first(mut view: Pin<&mut impl View>) -> String {
    Rendered::capture(|| view.as_mut().fmt_first()).html
}

/// Returns the replacement `view` writes.
pub(crate) fn fmt_swap(mut view: Pin<&mut impl View>) -> String {
    Rendered::capture(|| view.as_mut().fmt_swap()).html
}
