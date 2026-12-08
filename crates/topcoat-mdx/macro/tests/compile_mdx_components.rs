#![allow(clippy::approx_constant)]

use topcoat::{
    context::Cx,
    mdx::compile_mdx,
    view::{Child, View, ViewExt, component, view},
};

/// Renders a view to HTML.
async fn render(view: impl View) -> String {
    view.single().await.expect("view should render").html
}

use topcoat::Result;

// ---------------------------------------------------------------------------
// Mock components for integration tests
// ---------------------------------------------------------------------------

mod mock {
    use super::*;

    // --- Callout: var prop ---
    #[component]
    pub async fn callout(
        cx: &Cx,
        var: &'static str,
        #[default] child: Child<'_>,
    ) -> Result<impl View> {
        Ok(view! { <div class="mdx-callout" data-var=(var)>(child)</div> })
    }

    // --- Divider: no props ---
    #[component]
    pub async fn divider(cx: &Cx) -> Result<impl View> {
        Ok(view! { <hr class="mdx-divider" /> })
    }

    // --- Badge: label prop ---
    #[component]
    pub async fn badge(cx: &Cx, label: &'static str) -> Result<impl View> {
        Ok(view! { <span class="mdx-badge">(label)</span> })
    }

    // --- Wrapper: child content ---
    #[component]
    pub async fn wrapper(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
        Ok(view! { <section class="mdx-wrapper">(child)</section> })
    }

    // --- NestedOuter: name prop + child ---
    #[component]
    pub async fn nested_outer(
        cx: &Cx,
        name: &'static str,
        #[default] child: Child<'_>,
    ) -> Result<impl View> {
        Ok(view! { <div class="mdx-nested-outer" data-name=(name)>(child)</div> })
    }

    // --- NestedInner: count prop + child ---
    #[component]
    pub async fn nested_inner(
        cx: &Cx,
        count: i64,
        #[default] child: Child<'_>,
    ) -> Result<impl View> {
        Ok(view! {
            <div class="mdx-nested-inner" data-count=(count.to_string())>(child)</div>
        })
    }

    // --- Config: multiple prop types ---
    #[component]
    pub async fn config(
        cx: &Cx,
        enabled: bool,
        count: i64,
        ratio: f64,
        label: &'static str,
    ) -> Result<impl View> {
        Ok(view! {
            <div
                class="mdx-config"
                data-enabled=(enabled.to_string())
                data-count=(count.to_string())
                data-ratio=(ratio.to_string())
                data-label=(label)
            ></div>
        })
    }

    // --- BareAttr: boolean prop ---
    #[component]
    pub async fn bare_attr(cx: &Cx, #[default] dismissible: bool) -> Result<impl View> {
        Ok(view! {
            <div class="mdx-bare-attr" data-dismissible=(dismissible.to_string())></div>
        })
    }
}

// ---------------------------------------------------------------------------
// Task 1: compile_mdx! two-arg parsing, WalkContext wiring, error emission
// ---------------------------------------------------------------------------

// --- components_basic: paragraph + component with string prop ---

mod components_basic {
    use super::*;

    #[tokio::test]
    async fn compiles() {
        // Verify the two-arg compile_mdx! macro expands and compiles.
        let cx = &Cx::new();
        let _view = compile_mdx!(
            mdx_components! { Callout => mock::callout },
            "tests/fixtures/components_basic.mdx"
        );
    }

    #[tokio::test]
    async fn renders_component_and_markdown() {
        let cx = &Cx::new();
        let html = render(compile_mdx!(
            mdx_components! { Callout => mock::callout },
            "tests/fixtures/components_basic.mdx"
        ))
        .await;

        // Should have the heading from markdown (with id attribute).
        assert!(html.contains("<h1 "), "should have <h1>. Got:\n{html}");

        // Should have the paragraph.
        assert!(html.contains("<p>"), "should have <p>. Got:\n{html}");

        // Should have the Callout component output.
        assert!(
            html.contains("mdx-callout"),
            "should have callout component. Got:\n{html}"
        );
        assert!(
            html.contains(r#"data-var="info""#),
            "should have var='info' prop. Got:\n{html}"
        );
    }
}

// --- Backward compatibility: plain .md files (user request) ---

mod md_backward_compat {
    use super::*;

    /// Verify `compile_mdx`! compiles plain .md files (not just .mdx) via
    /// the one-arg form, ensuring the walker handles .md input correctly
    /// after `WalkContext` threading changes.
    #[tokio::test]
    async fn plain_markdown_compiles() {
        let cx = &Cx::new();
        let _view = compile_mdx!("tests/fixtures/plain_markdown.md");
    }

    /// Verify plain .md renders headings, paragraphs, and lists.
    #[tokio::test]
    async fn plain_markdown_renders() {
        let cx = &Cx::new();
        let html = render(compile_mdx!("tests/fixtures/plain_markdown.md")).await;

        assert!(html.contains("<h1 "), "should have <h1>. Got:\n{html}");
        assert!(html.contains("<p>"), "should have <p>. Got:\n{html}");
        assert!(html.contains("<ul>"), "should have <ul>. Got:\n{html}");
        assert!(html.contains("<li>"), "should have <li>. Got:\n{html}");
    }

    /// Verify .md files with code blocks and blockquotes compile and render.
    #[tokio::test]
    async fn markdown_with_code_block_compiles() {
        let cx = &Cx::new();
        let _view = compile_mdx!("tests/fixtures/mdx_and_markdown.md");
    }

    #[tokio::test]
    async fn markdown_with_code_block_renders() {
        let cx = &Cx::new();
        let html = render(compile_mdx!("tests/fixtures/mdx_and_markdown.md")).await;

        assert!(html.contains("<h2 "), "should have <h2>. Got:\n{html}");
        assert!(html.contains("<pre"), "should have <pre>. Got:\n{html}");
        assert!(
            html.contains("<blockquote>"),
            "should have <blockquote>. Got:\n{html}"
        );
    }
}

// --- Walker-level test: unknown component error propagation ---

mod unknown_component_error {
    use topcoat_mdx_grammar::walker::WalkContext;

    /// Walks `content` with an empty registry and returns the diagnostics.
    ///
    /// This is walker-level, not macro-level: the proc-macros are not
    /// exercised here.
    fn walker_errors(content: &str) -> Vec<String> {
        let options = topcoat_mdx_grammar::parse::get_parse_options();
        let root = markdown::to_mdast(content, &options).expect("fixture parses");
        let markdown::mdast::Node::Root(root) = root else {
            panic!("a document parses to a root");
        };
        WalkContext::empty().walk(&root.children).errors
    }

    #[test]
    fn walker_reports_unknown_component() {
        let errors = walker_errors("Before\n\n<UnknownWidget></UnknownWidget>\n\nAfter");
        assert_eq!(errors, ["unknown component 'UnknownWidget'"]);
    }

    #[test]
    fn walker_reports_unknown_component_from_fixture() {
        let content = include_str!("fixtures/components_unknown_test.mdx");
        let errors = walker_errors(content);
        assert_eq!(errors, ["unknown component 'NotRegistered'"]);
    }
}

// ---------------------------------------------------------------------------
// Task 2: Integration test fixtures, comprehensive component coverage
// ---------------------------------------------------------------------------

// --- components_nested: component containing component ---

mod components_nested {
    use super::*;

    #[tokio::test]
    async fn compiles() {
        let cx = &Cx::new();
        let _view = compile_mdx!(
            mdx_components! {
                NestedOuter => mock::nested_outer,
                NestedInner => mock::nested_inner,
            },
            "tests/fixtures/components_nested.mdx"
        );
    }

    #[tokio::test]
    async fn renders_nested_components() {
        let cx = &Cx::new();
        let html = render(compile_mdx!(
            mdx_components! {
                NestedOuter => mock::nested_outer,
                NestedInner => mock::nested_inner,
            },
            "tests/fixtures/components_nested.mdx"
        ))
        .await;

        assert!(
            html.contains("mdx-nested-outer"),
            "should have outer component. Got:\n{html}"
        );
        assert!(
            html.contains("mdx-nested-inner"),
            "should have inner component. Got:\n{html}"
        );
    }
}

// --- components_self_closing: empty tags and markdown hr ---

mod components_self_closing {
    use super::*;

    #[tokio::test]
    async fn compiles() {
        let cx = &Cx::new();
        let _view = compile_mdx!(
            mdx_components! { Divider => mock::divider },
            "tests/fixtures/components_self_closing.mdx"
        );
    }

    #[tokio::test]
    async fn renders_empty_component_and_html() {
        let cx = &Cx::new();
        let html = render(compile_mdx!(
            mdx_components! { Divider => mock::divider },
            "tests/fixtures/components_self_closing.mdx"
        ))
        .await;

        // Empty tag pair <Divider></Divider> should produce component output.
        assert!(
            html.contains("mdx-divider"),
            "should have divider component. Got:\n{html}"
        );
        // Markdown horizontal rule (---) should produce <hr>.
        assert!(
            html.contains("<hr>"),
            "should have <hr> from markdown horizontal rule. Got:\n{html}"
        );
    }
}

// --- components_bare_attrs: bare attributes ---

mod components_bare_attrs {
    use super::*;

    #[tokio::test]
    async fn compiles() {
        let cx = &Cx::new();
        let _view = compile_mdx!(
            mdx_components! { BareAttr => mock::bare_attr },
            "tests/fixtures/components_bare_attrs.mdx"
        );
    }

    #[tokio::test]
    async fn renders_bare_attributes() {
        let cx = &Cx::new();
        let html = render(compile_mdx!(
            mdx_components! { BareAttr => mock::bare_attr },
            "tests/fixtures/components_bare_attrs.mdx"
        ))
        .await;

        // Bare attribute `dismissible` should coerce to true.
        assert!(
            html.contains(r#"data-dismissible="true""#),
            "bare attribute should coerce to true. Got:\n{html}"
        );
        // Explicit "false" should coerce to false.
        assert!(
            html.contains(r#"data-dismissible="false""#),
            "explicit false should stay false. Got:\n{html}"
        );
    }
}

// --- components_prop_types: all coercion types ---

mod components_prop_types {
    use super::*;

    #[tokio::test]
    async fn compiles() {
        let cx = &Cx::new();
        let _view = compile_mdx!(
            mdx_components! { Config => mock::config },
            "tests/fixtures/components_prop_types.mdx"
        );
    }

    #[tokio::test]
    async fn renders_all_prop_types() {
        let cx = &Cx::new();
        let html = render(compile_mdx!(
            mdx_components! { Config => mock::config },
            "tests/fixtures/components_prop_types.mdx"
        ))
        .await;

        assert!(
            html.contains("mdx-config"),
            "should have config component. Got:\n{html}"
        );
        assert!(
            html.contains(r#"data-enabled="true""#),
            "bool coercion. Got:\n{html}"
        );
        assert!(
            html.contains(r#"data-count="42""#),
            "int coercion. Got:\n{html}"
        );
        assert!(
            html.contains(r#"data-ratio="3.14""#),
            "float coercion. Got:\n{html}"
        );
        assert!(
            html.contains(r#"data-label="hello""#),
            "string coercion. Got:\n{html}"
        );
    }
}

// --- components_mixed_content: markdown + components at same level ---

mod components_mixed_content {
    use super::*;

    #[tokio::test]
    async fn compiles() {
        let cx = &Cx::new();
        let _view = compile_mdx!(
            mdx_components! { Badge => mock::badge },
            "tests/fixtures/components_mixed_content.mdx"
        );
    }

    #[tokio::test]
    async fn renders_mixed_content() {
        let cx = &Cx::new();
        let html = render(compile_mdx!(
            mdx_components! { Badge => mock::badge },
            "tests/fixtures/components_mixed_content.mdx"
        ))
        .await;

        // Should have markdown heading and paragraphs (heading has id attribute).
        assert!(html.contains("<h1 "), "should have heading. Got:\n{html}");
        assert!(html.contains("<p>"), "should have paragraphs. Got:\n{html}");
        // Should have the Badge component.
        assert!(
            html.contains("mdx-badge"),
            "should have badge component. Got:\n{html}"
        );
    }
}

// --- components_child_content: component wrapping child component ---

mod components_child_content {
    use super::*;

    #[tokio::test]
    async fn compiles() {
        let cx = &Cx::new();
        let _view = compile_mdx!(
            mdx_components! {
                Wrapper => mock::wrapper,
                Badge => mock::badge,
            },
            "tests/fixtures/components_child_content.mdx"
        );
    }

    #[tokio::test]
    async fn renders_child_content() {
        let cx = &Cx::new();
        let html = render(compile_mdx!(
            mdx_components! {
                Wrapper => mock::wrapper,
                Badge => mock::badge,
            },
            "tests/fixtures/components_child_content.mdx"
        ))
        .await;

        // Wrapper should render its outer section.
        assert!(
            html.contains("mdx-wrapper"),
            "should have wrapper component. Got:\n{html}"
        );
        // Badge should appear as child content inside the wrapper.
        assert!(
            html.contains("mdx-badge"),
            "should have badge child component. Got:\n{html}"
        );
    }
}
