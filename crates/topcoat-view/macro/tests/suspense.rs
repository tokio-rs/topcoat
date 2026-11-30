use std::{io, sync::Arc, task::Poll};

use tokio::sync::oneshot;
use topcoat::{
    Result,
    context::{ContextMap, Cx},
    view::{SuspenseMode, View, component, emit, live, suspense, view},
};

// The test files are also built together as one crate, which then loads
// this module once per file.
#[allow(clippy::duplicate_mod)]
#[path = "root/mod.rs"]
mod root;

use root::{Root, first, next_swap, poll_first_once};

/// Renders the label the channel delivers, or fails with its error.
#[component]
async fn slow(cx: &Cx, rx: oneshot::Receiver<Result<&'static str>>) -> Result<impl View> {
    let label = rx.await.unwrap()?;
    Ok(view! { <i>(label)</i> })
}

/// Returns whether a boundary with this context and mode shows its fallback
/// while the child is pending.
async fn streams_fallback(cx: &Cx, mode: Option<SuspenseMode>) -> bool {
    let (_tx, rx) = oneshot::channel();
    let mut view = Root::new(view! {
        suspense(fallback: view! { <p>"loading"</p> }, mode: mode, slow(rx: rx))
    });
    match poll_first_once(&mut view).await {
        Poll::Ready(first) => {
            let html = first.unwrap().html;
            assert!(html.contains("<p>loading</p>"), "{html}");
            true
        }
        Poll::Pending => false,
    }
}

#[tokio::test]
async fn suspense_shows_the_fallback_until_the_child_is_ready() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel();
    let mut view = Root::new(view! {
        suspense(
            fallback: view! { <p>"loading"</p> },
            (view! { <b>"prefix"</b> })
            slow(rx: rx)
        )
    });

    let content = first(&mut view).await.unwrap();
    assert!(content.live);
    let html = content.html;
    assert!(html.contains("<!--::topcoat::region::start("), "{html}");
    assert!(html.contains("<p>loading</p>"), "{html}");

    tx.send(Ok("done")).unwrap();
    let swap = next_swap(&mut view).await.unwrap().unwrap();
    assert_eq!(swap.html, "<b>prefix</b><i>done</i>");
    assert!(next_swap(&mut view).await.unwrap().is_none());
}

#[tokio::test]
async fn suspense_renders_a_ready_child_in_place() {
    let cx = &Cx::new();
    let mut view = Root::new(view! {
        suspense(fallback: view! { <p>"loading"</p> }, <p>"content"</p>)
    });

    // The child is ready on the first poll, so no region is created and the
    // fallback never shows.
    let content = first(&mut view).await.unwrap();
    assert!(!content.live);
    assert_eq!(content.html, "<p>content</p>");
    assert!(next_swap(&mut view).await.unwrap().is_none());
}

#[tokio::test]
async fn suspense_forwards_a_ready_childs_swaps() {
    let cx = &Cx::new();
    let mut view = Root::new(view! {
        suspense(
            fallback: view! { <p>"loading"</p> },
            (live! {
                emit! { <i>"first"</i> }?;
                emit! { <i>"updated"</i> }
            })
        )
    });

    let content = first(&mut view).await.unwrap();
    assert!(content.live);
    let html = content.html;
    let swap = next_swap(&mut view).await.unwrap().unwrap();
    assert_eq!(
        html,
        format!(
            "<!--::topcoat::region::start({})--><i>first</i><!--::topcoat::region::end({})-->",
            swap.region, swap.region,
        ),
    );
    assert_eq!(swap.html, "<i>updated</i>");
    assert!(next_swap(&mut view).await.unwrap().is_none());
}

#[tokio::test]
async fn suspense_forwards_child_swaps_after_replacing_the_fallback() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel::<()>();
    let mut view = Root::new(view! {
        suspense(
            fallback: view! { <p>"loading"</p> },
            (live! {
                rx.await.unwrap();
                emit! { <i>"first"</i> }?;
                emit! { <i>"updated"</i> }
            })
        )
    });

    let content = first(&mut view).await.unwrap();
    assert!(content.live);
    let html = content.html;
    tx.send(()).unwrap();

    let replacement = next_swap(&mut view).await.unwrap().unwrap();
    assert_eq!(
        html,
        format!(
            "<!--::topcoat::region::start({})--><p>loading</p><!--::topcoat::region::end({})-->",
            replacement.region, replacement.region,
        ),
    );
    let child_html = replacement.html;
    let update = next_swap(&mut view).await.unwrap().unwrap();
    assert_ne!(replacement.region, update.region);
    assert_eq!(
        child_html,
        format!(
            "<!--::topcoat::region::start({})--><i>first</i><!--::topcoat::region::end({})-->",
            update.region, update.region,
        ),
    );
    assert_eq!(update.html, "<i>updated</i>");
    assert!(next_swap(&mut view).await.unwrap().is_none());
}

#[tokio::test]
async fn suspense_propagates_a_child_error() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel();
    let mut view = Root::new(view! {
        suspense(fallback: view! { <p>"loading"</p> }, slow(rx: rx))
    });

    assert!(first(&mut view).await.unwrap().live);

    let _ = tx.send(Err(io::Error::other("boom").into()));
    let error = next_swap(&mut view).await.unwrap_err();
    assert_eq!(error.to_string(), "boom");
}

#[tokio::test]
async fn suspense_streams_by_default() {
    assert!(streams_fallback(&Cx::new(), None).await);
}

#[tokio::test]
async fn waiting_suspense_holds_its_first_content_until_the_child_is_ready() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel();
    let mut view = Root::new(view! {
        suspense(
            fallback: view! { <p>"loading"</p> },
            mode: SuspenseMode::Wait,
            (view! { <b>"prefix"</b> })
            slow(rx: rx)
        )
    });

    assert!(poll_first_once(&mut view).await.is_pending());

    tx.send(Ok("done")).unwrap();
    let content = first(&mut view).await.unwrap();
    assert!(!content.live);
    assert_eq!(content.html, "<b>prefix</b><i>done</i>");
    assert!(next_swap(&mut view).await.unwrap().is_none());
}

#[tokio::test]
async fn waiting_suspense_forwards_a_live_childs_swaps() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel::<()>();
    let mut view = Root::new(view! {
        suspense(
            fallback: view! { <p>"loading"</p> },
            mode: SuspenseMode::Wait,
            (live! {
                rx.await.unwrap();
                emit! { <i>"first"</i> }?;
                emit! { <i>"updated"</i> }
            })
        )
    });

    assert!(poll_first_once(&mut view).await.is_pending());

    tx.send(()).unwrap();
    let content = first(&mut view).await.unwrap();
    assert!(content.live);
    let html = content.html;
    let swap = next_swap(&mut view).await.unwrap().unwrap();
    assert_eq!(
        html,
        format!(
            "<!--::topcoat::region::start({})--><i>first</i><!--::topcoat::region::end({})-->",
            swap.region, swap.region,
        ),
    );
    assert_eq!(swap.html, "<i>updated</i>");
    assert!(next_swap(&mut view).await.unwrap().is_none());
}

#[tokio::test]
async fn waiting_suspense_propagates_a_child_error() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel();
    let mut view = Root::new(view! {
        suspense(
            fallback: view! { <p>"loading"</p> },
            mode: SuspenseMode::Wait,
            slow(rx: rx)
        )
    });

    assert!(poll_first_once(&mut view).await.is_pending());

    let _ = tx.send(Err(io::Error::other("boom").into()));
    let error = first(&mut view).await.unwrap_err();
    assert_eq!(error.to_string(), "boom");
}

#[tokio::test]
async fn an_explicit_mode_overrides_the_context() {
    let cx = &Cx::new().with(SuspenseMode::Wait);
    assert!(streams_fallback(cx, Some(SuspenseMode::Stream)).await);

    let cx = &Cx::new().with(SuspenseMode::Stream);
    assert!(!streams_fallback(cx, Some(SuspenseMode::Wait)).await);
}

#[tokio::test]
async fn suspense_takes_its_mode_from_the_context() {
    let cx = &Cx::new().with(SuspenseMode::Wait);
    assert!(!streams_fallback(cx, None).await);
}

#[tokio::test]
async fn a_scoped_mode_overrides_the_router_mode() {
    let mut router = ContextMap::new();
    router.insert(SuspenseMode::Wait);
    let cx = &Cx::new()
        .with_shared(Arc::new(router))
        .with(SuspenseMode::Stream);
    assert!(streams_fallback(cx, None).await);
}
