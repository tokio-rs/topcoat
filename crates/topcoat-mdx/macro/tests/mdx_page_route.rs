//! A registered page answers requests through the router that discovers it.
#![cfg(feature = "discover")]

use topcoat::{
    Result,
    context::Cx,
    router::{Body, Router, RouterBuilderDiscoverExt, to_bytes},
    view::{Child, View, component, view},
};
use topcoat_mdx_macro::{mdx_page, mdx_pages};

mdx_page!("/plain", "tests/fixtures/tracer.mdx");
mdx_page!("/framed", "tests/fixtures/tracer.mdx", wrapper = frame);
mdx_pages!("tests/fixtures/md-only-pages", prefix = "/md");

#[component]
async fn frame(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
    Ok(view! { <main class="frame">(child)</main> })
}

/// Dispatches a `GET` request and returns the status and the body.
async fn get(router: &Router, path: &str) -> (u16, String) {
    let request = http::Request::builder()
        .method("GET")
        .uri(path)
        .body(Body::empty())
        .expect("request is well-formed");
    let response = router.handle(request).await;
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body is readable");
    (
        status,
        String::from_utf8(bytes.to_vec()).expect("body is UTF-8"),
    )
}

#[tokio::test]
async fn page_renders_the_document() {
    let router = Router::builder().discover().build();
    let (status, body) = get(&router, "/plain").await;
    assert_eq!(status, 200);
    assert!(body.contains("Tracer Test"), "{body}");
    assert!(!body.contains("class=\"frame\""), "{body}");
}

#[tokio::test]
async fn wrapper_frames_the_document() {
    let router = Router::builder().discover().build();
    let (status, body) = get(&router, "/framed").await;
    assert_eq!(status, 200);
    assert!(body.contains("<main class=\"frame\">"), "{body}");
    assert!(body.contains("Tracer Test"), "{body}");
}

#[tokio::test]
async fn directory_pages_are_routed_by_file_name() {
    let router = Router::builder().discover().build();
    let (status, _) = get(&router, "/md/test-page").await;
    assert_eq!(status, 200);
}
