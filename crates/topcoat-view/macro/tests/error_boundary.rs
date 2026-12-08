use std::io;

use tokio::sync::oneshot;
use topcoat::{
    Result,
    context::Cx,
    view::{View, ViewExt, component, emit, error_boundary, live, view},
};

// The test files are also built together as one crate, which then loads
// this module once per file.
#[allow(clippy::duplicate_mod)]
#[path = "root/mod.rs"]
mod root;

use root::{Root, first, next_swap};

#[component]
async fn load(cx: &Cx, fail: bool) -> Result<impl View> {
    if fail {
        return Err(io::Error::other("boom").into());
    }
    Ok(view! { <p>"loaded"</p> })
}

#[tokio::test]
async fn error_boundary_renders_child_content_as_plain_content() {
    let cx = &Cx::new();
    let html = view! {
        error_boundary(fallback: |_| Ok(view! { <p>"failed"</p> }), <p>"content"</p>)
    }
    .single()
    .await
    .unwrap()
    .html;

    assert_eq!(html, "<p>content</p>");
}

#[tokio::test]
async fn error_boundary_shows_the_fallback_for_a_failed_child() {
    let cx = &Cx::new();
    let html = view! {
        error_boundary(
            fallback: |error| Ok(view! { <p class="error">(error.to_string())</p> }),
            load(fail: true)
        )
    }
    .single()
    .await
    .unwrap()
    .html;

    assert_eq!(html, r#"<p class="error">boom</p>"#);
}

#[tokio::test]
async fn error_boundary_rethrows_an_error_the_fallback_returns() {
    let cx = &Cx::new();
    let error = view! {
        error_boundary(
            fallback: |error| {
                if error.to_string() == "boom" {
                    return Err(error);
                }
                Ok(view! { <p>"handled"</p> })
            },
            load(fail: true)
        )
    }
    .single()
    .await
    .unwrap_err();

    assert_eq!(error.to_string(), "boom");
}

#[tokio::test]
async fn error_boundary_replaces_streamed_content_on_a_late_error() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel::<()>();
    let mut view = Root::new(view! {
        error_boundary(
            fallback: |error| Ok(view! { <p class="error">(error.to_string())</p> }),
            (live! {
                emit! { <p>"partial"</p> }?;
                rx.await.ok();
                Err(io::Error::other("late").into())
            })
        )
    });

    let content = first(&mut view).await.unwrap();
    assert!(content.live);
    let html = content.html;
    assert!(html.contains("<!--::topcoat::region::start("), "{html}");
    assert!(html.contains("<p>partial</p>"), "{html}");

    let _ = tx.send(());
    let swap = next_swap(&mut view).await.unwrap().unwrap();
    assert_eq!(swap.html, r#"<p class="error">late</p>"#);
    assert!(next_swap(&mut view).await.unwrap().is_none());
}

#[tokio::test]
async fn error_boundary_finishes_after_a_single_emission_fallback() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel::<()>();
    let mut view = Root::new(view! {
        error_boundary(
            fallback: |error| Ok(
                    live! { emit! { <p class="error">(error.to_string())</p> } },
                ),
            (live! {
                emit! { <p>"partial"</p> }?;
                rx.await.ok();
                Err(io::Error::other("late").into())
            })
        )
    });

    let content = first(&mut view).await.unwrap();
    assert!(content.live);
    assert!(content.html.contains("<p>partial</p>"));

    let _ = tx.send(());
    let swap = next_swap(&mut view).await.unwrap().unwrap();
    assert_eq!(swap.html, r#"<p class="error">late</p>"#);
    assert!(next_swap(&mut view).await.unwrap().is_none());
}

#[tokio::test]
async fn error_boundary_streams_a_multi_emission_fallback_after_a_late_error() {
    let cx = &Cx::new();
    let (tx, rx) = oneshot::channel::<()>();
    let mut view = Root::new(view! {
        error_boundary(
            fallback: |error| Ok(
                    live! {
                        emit! { <p class="error">(error.to_string())</p> }?;
                        emit! { <p>"recovered"</p> }
                    },
                ),
            (live! {
                emit! { <p>"partial"</p> }?;
                rx.await.ok();
                Err(io::Error::other("late").into())
            })
        )
    });

    let content = first(&mut view).await.unwrap();
    assert!(content.live);
    let html = content.html;
    assert!(html.contains("<p>partial</p>"), "{html}");

    tx.send(()).unwrap();
    let replacement = next_swap(&mut view).await.unwrap().unwrap();
    assert!(html.starts_with(&format!(
        "<!--::topcoat::region::start({})-->",
        replacement.region,
    )));
    let fallback_html = replacement.html;
    let update = next_swap(&mut view).await.unwrap().unwrap();
    assert_ne!(replacement.region, update.region);
    assert_eq!(
        fallback_html,
        format!(
            "<!--::topcoat::region::start({})--><p class=\"error\">late</p><!--::topcoat::region::end({})-->",
            update.region, update.region,
        ),
    );
    assert_eq!(update.html, "<p>recovered</p>");
    assert!(next_swap(&mut view).await.unwrap().is_none());
}
