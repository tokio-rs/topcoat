The `compile_mdx!` macro reads a `.mdx` or `.md` file at compile time, parses it with `markdown-rs`, walks the syntax tree into `view!` AST nodes, and emits the tokens. There is no parsing at runtime.

The macro expands to the same expression a `view!` block produces, so it takes the place of a `view!` block in a handler body rather than nesting inside one.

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

#[page("/blog/post")]
async fn post_page(cx: &Cx) -> Result<impl View> {
    Ok(compile_mdx!(
        mdx_components! {
            Callout => components::callout,
        },
        "content/post.mdx"
    ))
}
```

The file is read while the macro expands, and the macro tells cargo to track it, so editing the file rebuilds the crate.

# Syntax

```text
compile_mdx!([registry,] [overrides = { ... },] [wrapper = Path,] file_path)
```

The file path is a string literal, relative to `CARGO_MANIFEST_DIR`. The registry, `overrides` and `wrapper` arguments are optional, and must come in that order.

## File only

The simplest form takes only a file path:

```rust,no_run
# use topcoat::mdx::compile_mdx;
# fn page(cx: &topcoat::context::Cx) -> impl topcoat::view::View {
compile_mdx!("content/blog/second-post.mdx")
# }
```

This compiles the file with no component registry and no overrides. Component tags like `<Callout>` are not recognized, and using one is a compile error. Use this form for files that need no custom components.

## Component registry

Pass a registry before the file path. It maps each tag name used in the file to a Rust component path. The registry is either a braced block or an [`mdx_components!`][] invocation, and the two forms are equivalent:

```rust,no_run
# use topcoat::mdx::compile_mdx;
# mod components {
#     use topcoat::{Result, context::Cx, view::{Child, View, component, view}};
#
#     #[component]
#     pub async fn callout(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
#         Ok(view! { <aside>(child)</aside> })
#     }
# }
# fn page(cx: &topcoat::context::Cx) -> impl topcoat::view::View {
compile_mdx!(
    {
        Callout => components::callout,
    },
    "content/post.mdx"
)
# }
```

The registry is read as tokens at compile time, so it must appear in the invocation itself. See [`mdx_components!`][] for details.

## Overrides

Add `overrides = { ... }` after the registry to render HTML elements through your components. Content authors write normal markdown, and each element listed here becomes a call to the component:

```rust,no_run
# use topcoat::mdx::compile_mdx;
# mod components {
#     use topcoat::{Result, context::Cx, view::{Child, View, component, view}};
#
#     #[component]
#     pub async fn callout(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
#         Ok(view! { <aside>(child)</aside> })
#     }
#
#     #[component]
#     pub async fn custom_link(cx: &Cx, href: &'static str, #[default] child: Child<'_>) -> Result<impl View> {
#         Ok(view! { <a href=(href)>(child)</a> })
#     }
#
#     #[component]
#     pub async fn heading(cx: &Cx, id: &'static str, #[default] child: Child<'_>) -> Result<impl View> {
#         Ok(view! { <h1 id=(id)>(child)</h1> })
#     }
# }
# fn page(cx: &topcoat::context::Cx) -> impl topcoat::view::View {
compile_mdx!(
    mdx_components! {
        Callout => components::callout,
    },
    overrides = {
        "a" => components::custom_link,
        "h1" => components::heading,
    },
    "content/post.mdx"
)
# }
```

These elements can be overridden: `a`, `blockquote`, `code` (inline code only; fenced code blocks are overridden through `pre`), `h1` through `h6`, `hr`, `img`, `li`, `ol`, `p`, `pre`, `strong`, `table`, `td`, `th` and `ul`. Naming any other element, or the same element twice, is a compile error at the tag.

The component receives the element's attributes as props, such as `href` for a link or `id` for a heading, and the content as its `child` prop. Link and image URLs are checked for safety before the component is called.

## Wrapper

Add `wrapper = Path` after the overrides, or after the registry when there are no overrides, to render the whole document inside a layout component:

```rust,no_run
# use topcoat::mdx::compile_mdx;
# mod components {
#     use topcoat::{Result, context::Cx, view::{Child, View, component, view}};
#
#     #[component]
#     pub async fn callout(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
#         Ok(view! { <aside>(child)</aside> })
#     }
#
#     #[component]
#     pub async fn blog_layout(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
#         Ok(view! { <main>(child)</main> })
#     }
# }
# fn page(cx: &topcoat::context::Cx) -> impl topcoat::view::View {
compile_mdx!(
    mdx_components! {
        Callout => components::callout,
    },
    wrapper = components::blog_layout,
    "content/post.mdx"
)
# }
```

The wrapper receives the compiled content as its `child` prop. It renders with the `cx` in scope where the macro is called, like a `view!` block, so use it inside a `#[page]` function or another place that has a `cx`.

# Features

The following MDX features are available through `compile_mdx!`.

## Reference links

Reference-style links and images are resolved from definitions in the document. Content authors write `[link text][ref-id]` and `[ref-id]: url "Title"` anywhere in the file. A definition nested inside another block, such as a blockquote, is not found. An unknown reference is a compile error.

## Footnotes

Footnote definitions are collected during parsing and rendered as a numbered section at the end of the document. References like `[^id]` become superscript links, and each footnote links back to its reference.

## Heading IDs

Each heading element receives an `id` attribute generated from its text content. Duplicate headings get `-1`, `-2` suffixes to keep the IDs unique.

## Code block meta

Fenced code block meta strings are parsed and attached as `data-*` attributes on the `<pre>` element: `data-lang` for the language identifier, `data-lines` for line highlight ranges, `data-title` for the block title, and `data-emphasis` for search terms.

## Frontmatter

Frontmatter is parsed to keep it out of the rendered output, but an expression macro has nowhere to return it. Read it through [`mdx_pages!`][] and its content index instead.

# File Extensions

Both extensions are parsed with the same MDX grammar; the extension is a naming convention, not a parser switch. Component tags work in `.md` files too, and MDX syntax rules (such as `{/* text */}` comments) apply to both.

[`mdx_components!`]: macro.mdx_components.html
[`mdx_pages!`]: macro.mdx_pages.html
