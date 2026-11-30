use std::{
    pin::Pin,
    task::{Context, Poll, ready},
};

use pin_project_lite::pin_project;
use topcoat_core::{error::Result, identity::Identity};
use topcoat_view::{First, Formatter, Rendered, Swap, View};

use crate::Js;

pin_project! {
    /// A shard invocation's content between the markers the browser finds
    /// it by.
    ///
    /// The markers surround the shard body's first content. Later updates
    /// from a live body pass through unchanged, so a live shard keeps
    /// streaming like any other live content.
    pub struct ShardScope<V> {
        // The identity of the shard invocation, which names the scope in
        // its markers and which the browser sends back with a re-render
        // request so the shard body derives the same identities as the
        // inline render.
        identity: Identity,
        // The request URL, with route groups removed and `/` for the root.
        url: &'static str,
        exprs: Vec<Js>,
        #[pin]
        view: V,
    }
}

impl<V> ShardScope<V> {
    #[inline]
    #[must_use]
    pub fn new(identity: Identity, url: &'static str, exprs: Vec<Js>, view: V) -> Self {
        Self {
            identity,
            url,
            exprs,
            view,
        }
    }
}

impl<V: View> View for ShardScope<V> {
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        /// Roughly how many bytes the two markers around the content take.
        const MARKERS_SIZE_HINT: usize = 256;

        let mut first = ready!(self.project().view.poll_first(cx))?;
        first.size_hint += MARKERS_SIZE_HINT;
        Poll::Ready(Ok(first))
    }

    fn fmt_first(self: Pin<&mut Self>) {
        let this = self.project();
        let identity = serde_json::to_string(&this.identity.to_string()).unwrap();
        let start = StartMarker {
            url: this.url,
            identity: &identity,
            exprs: this.exprs,
        };
        Rendered::write(|f| start.write(f));
        this.view.fmt_first();
        Rendered::write(|f| EndMarker { identity }.write(f));
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        self.project().view.poll_swap(cx)
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        self.project().view.fmt_swap();
    }
}

/// The comment opening a shard's content.
///
/// The browser runtime posts re-render requests to the URL. The identity
/// is stable across renders, so a re-render of the enclosing content
/// produces the same markers and the browser can keep them. Each
/// parameter's JavaScript source is wrapped in a quoted string. The source
/// is escaped for the comment, so any `"` inside the source renders as
/// `&quot;` and the quotes stay unambiguous delimiters on the client.
struct StartMarker<'a> {
    url: &'static str,
    /// The identity as a JSON string, quotes included.
    identity: &'a str,
    exprs: &'a [Js],
}

impl StartMarker<'_> {
    fn write(self, f: &mut Formatter<'_>) {
        // <!-- ::topcoat::shard::start("<url>", "<identity>", ["<js>", ...]) -->
        f.write_comment(|f| {
            f.write_str_unescaped("::topcoat::shard::start(");
            f.write_str_unescaped(&serde_json::to_string(self.url).unwrap());
            f.write_str_unescaped(", ");
            f.write_str_unescaped(self.identity);
            f.write_str_unescaped(", [");
            let last = self.exprs.len().saturating_sub(1);
            for (index, expr) in self.exprs.iter().enumerate() {
                f.write_str_unescaped("\"");
                expr.write(f);
                f.write_str_unescaped("\"");
                if index != last {
                    f.write_str_unescaped(", ");
                }
            }
            f.write_str_unescaped("])");
        });
    }
}

/// The comment closing a shard's content.
struct EndMarker {
    /// The identity as a JSON string, quotes included.
    identity: String,
}

impl EndMarker {
    fn write(self, f: &mut Formatter<'_>) {
        // <!-- ::topcoat::shard::end("<identity>") -->
        f.write_comment(|f| {
            f.write_str_unescaped("::topcoat::shard::end(");
            f.write_str_unescaped(&self.identity);
            f.write_str_unescaped(")");
        });
    }
}
