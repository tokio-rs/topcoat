The `mdx_page!` macro compiles a single `.mdx` or `.md` file and registers it as a page route. The macro reads the file at compile time, parses it with `markdown-rs`, walks the syntax tree into `view!` AST nodes, and submits the route to the inventory so that `Router::builder().discover()` picks it up.

```rust,no_run
use topcoat::{
    mdx::mdx_page,
    router::{Router, RouterBuilderDiscoverExt},
};

mdx_page!("/blog/hello", "content/blog/hello-world.mdx");

# fn main() {
let router = Router::builder().discover().build();
# }
```

The file is read while the macro expands, and the macro tells cargo to track it, so editing the file rebuilds the crate.

# Syntax

```text
mdx_page!(route_path, file_path [, key = value]...)
```

The `route_path` and `file_path` arguments are required string literals. The `key = value` arguments are optional and may appear in any order, each at most once: `components`, `overrides`, `wrapper` and `frontmatter`. A repeated key is a compile error.

## Route path

A string literal with the URL path for this page:

```rust,no_run
# use topcoat::mdx::mdx_page;
mdx_page!("/blog/hello", "content/blog/hello-world.mdx");
# fn main() {}
```

## File path

A string literal pointing to the `.mdx` or `.md` file, relative to `CARGO_MANIFEST_DIR`:

```rust,no_run
# use topcoat::mdx::mdx_page;
mdx_page!("/about", "content/blog/second-post.mdx");
# fn main() {}
```

## Components

Pass `components = {...}` to supply an inline component registry. Pass an `mdx_components!{...}` invocation in place of the braced block if you prefer. See [`compile_mdx!`][] for the registry forms.

## Overrides

Pass `overrides = { ... }` to render HTML elements through components:

```rust,no_run
# use topcoat::mdx::mdx_page;
# mod components {
#     use topcoat::{Result, context::Cx, view::{Child, View, component, view}};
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
mdx_page!(
    "/blog/hello",
    "content/blog/hello-world.mdx",
    overrides = {
        "a" => components::custom_link,
        "h1" => components::heading,
    }
);
# fn main() {}
```

The overridable elements are listed in the [`compile_mdx!`][] reference. Naming any other element, or the same element twice, is a compile error at the tag. When a link or image element is overridden, URL safety checks run before the override component is called. A heading override receives the heading's `id` as a prop.

## Wrapper

Pass `wrapper = Path` to render the page inside a layout component:

```rust,no_run
# use topcoat::mdx::mdx_page;
# mod components {
#     use topcoat::{Result, context::Cx, view::{Child, View, component, view}};
#
#     #[component]
#     pub async fn blog_layout(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
#         Ok(view! { <main>(child)</main> })
#     }
# }
mdx_page!(
    "/blog/hello",
    "content/blog/hello-world.mdx",
    wrapper = components::blog_layout
);
# fn main() {}
```

The wrapper receives the compiled content as its `child` prop, and must not require any other prop apart from `meta` when `frontmatter = Type` is also given.

## Typed frontmatter

Pass `frontmatter = Type` to deserialize the page's frontmatter into a type of your own, once on first read, and hand it to the wrapper as a `meta` prop:

```rust,no_run
# use topcoat::mdx::mdx_page;
# mod components {
#     use topcoat::{Result, context::Cx, view::{Child, View, component, view}};
#
#     use super::PostMeta;
#
#     #[component]
#     pub async fn blog_layout(cx: &Cx, #[default] child: Child<'_>, meta: Option<&'static PostMeta>) -> Result<impl View> {
#         Ok(view! { <main>(meta.map(|meta| meta.subtitle.as_str()))(child)</main> })
#     }
# }
#[derive(serde::Deserialize)]
struct PostMeta {
    subtitle: String,
}

mdx_page!(
    "/blog/hello",
    "content/blog/hello-world.mdx",
    wrapper = components::blog_layout,
    frontmatter = PostMeta
);
# fn main() {}
```

The prop is `Option<&'static PostMeta>`, holding `None` when the page carries no frontmatter.

This needs the `mdx-frontmatter` feature of `topcoat`, or the `frontmatter` feature of `topcoat-mdx` directly, since deserializing into your type happens at runtime rather than while the macro expands. Without it the macro reports an error that names the feature. A page whose frontmatter does not match the type panics on first read, naming the file: the macro sees only the type's name and cannot check the two against each other. See the [`mdx_pages!`][] reference for the same argument applied to a whole directory.

# Features

The following features are available when compiling the page.

## Heading IDs

Each heading element receives an `id` attribute generated from its text content. Duplicate headings get `-1`, `-2` suffixes. A heading override receives the `id` as a prop.

## Reference links

Reference-style links and images are resolved from definitions in the document. An unknown reference is a compile error.

## Footnotes

Footnote definitions are collected and rendered as a numbered section at the end of the document. References become superscript links with backlinks.

## Code block meta

Fenced code block meta strings are parsed and attached as `data-*` attributes on the `<pre>` element: `data-lang`, `data-lines`, `data-title`, and `data-emphasis`.

# File Extensions

Both extensions are parsed with the same MDX grammar; the extension is a naming convention, not a parser switch. Component tags work in `.md` files too, and MDX syntax rules (such as `{/* text */}` comments) apply to both.

[`compile_mdx!`]: macro.compile_mdx.html
[`mdx_pages!`]: macro.mdx_pages.html
