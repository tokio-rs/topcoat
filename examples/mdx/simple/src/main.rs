use topcoat::{
    Result,
    context::Cx,
    mdx::compile_mdx,
    router::{Router, page},
    view::View,
};

// --- Server -----------------------------------------------------------------

#[tokio::main]
async fn main() {
    topcoat::start(router()).await.unwrap();
}

// --- Router -----------------------------------------------------------------

fn router() -> Router {
    Router::builder().page(home).page(about).build()
}

// --- Pages ------------------------------------------------------------------

#[page("/")]
async fn home(cx: &Cx) -> Result<impl View> {
    Ok(compile_mdx!("pages/home.mdx"))
}

#[page("/about")]
async fn about(cx: &Cx) -> Result<impl View> {
    Ok(compile_mdx!("pages/about.mdx"))
}
