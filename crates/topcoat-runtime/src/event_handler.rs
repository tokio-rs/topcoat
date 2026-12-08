use topcoat_core::context::Cx;
use topcoat_view::{Attribute, AttributeFragment, AttributeKeyFragment, Formatter, Unescaped};

use crate::{Event, Expr};

pub trait EventHandlerFn {}

impl<T, R> EventHandlerFn for T where T: FnOnce(Event) -> R {}

/// An attribute that attaches a browser event handler to an element.
pub struct EventHandler<K, F> {
    key: K,
    value: Expr<F>,
}

impl<K, F> EventHandler<K, F>
where
    F: EventHandlerFn,
{
    #[inline]
    pub fn new(key: K, value: Expr<F>) -> Self {
        Self { key, value }
    }
}

impl<K, F> AttributeFragment for EventHandler<K, F>
where
    K: AttributeKeyFragment + Clone,
{
    fn size_hint(&self) -> usize {
        /// The space before the key, `="` and the closing quote.
        const AROUND: usize = 4;

        "data-topcoat-on:".len()
            + self.key.size_hint()
            + topcoat_view::AttributeValueFragment::size_hint(&self.value.js)
            + AROUND
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        Attribute::new(
            (Unescaped::new_unchecked("data-topcoat-on:"), self.key),
            self.value.js,
        )
        .fmt(cx, f);
    }
}
