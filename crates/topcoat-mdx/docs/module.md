Runtime support for the Topcoat MDX macros.

Topcoat MDX compiles `.mdx` and `.md` files into `view!` nodes while your crate builds, so there is no parsing at runtime. The `compile_mdx!` macro lives in `topcoat-mdx-macro` and is re-exported here.

Most users reach all of this through the `mdx` module of the `topcoat` crate, where the guide covers setup, components and overrides.

```rust,no_run
# use topcoat::{Result, context::Cx, view::View};
use topcoat::{
    mdx::{compile_mdx, mdx_components},
    router::page,
};
# mod components {
#     use topcoat::{Result, context::Cx, view::{Child, View, component, view}};
#
#     #[component]
#     pub async fn callout(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
#         Ok(view! { <aside>(child)</aside> })
#     }
# }

#[page("/hello")]
async fn hello_page(cx: &Cx) -> Result<impl View> {
    Ok(compile_mdx!(
        mdx_components! {
            Callout => components::callout,
        },
        "content/post.mdx"
    ))
}
```
