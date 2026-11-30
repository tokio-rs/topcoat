use std::{cell::Cell, rc::Rc};

use proc_macro2::{Span, TokenStream};
use syn::{Ident, Pat, Path};
use topcoat_core_grammar::common::lenient;

use super::{
    Component, ExprKind, ExprNode, ForLoop, IfElse, Local, MatchArm, MatchExpr, Node, Scope,
    Statement, StaticSegment,
};
use crate::view::{NamedArg, Nodes};

/// AST nodes that can lower themselves into a [`ViewBuilder`].
pub(crate) trait LowerView {
    fn lower(&self, builder: &mut ViewBuilder);
}

/// Lowers the AST of a `view!` invocation into a [`Scope`], the HIR the
/// expansion is emitted from.
///
/// Adjacent literal markup is concatenated into `static_segment` and flushed
/// as a single [`Node::StaticSegment`] whenever a dynamic node (expression,
/// control flow) is lowered.
pub(crate) struct ViewBuilder {
    nodes: Vec<Node>,
    static_segment: String,
    /// Numbers component and loop sites in lowering order, shared across
    /// the nested builders of one expansion so every site gets a distinct
    /// ordinal.
    sites: Rc<Cell<u32>>,
    /// Numbers the bindings of element name expressions, shared across the
    /// nested builders of one expansion so every binding gets a distinct name.
    element_names: Rc<Cell<u32>>,
}

impl ViewBuilder {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            static_segment: String::new(),
            sites: Rc::new(Cell::new(0)),
            element_names: Rc::new(Cell::new(0)),
        }
    }

    /// Returns a builder for a nested scope, sharing this builder's site and
    /// element name numbering.
    fn nested(&self) -> Self {
        Self {
            nodes: Vec::new(),
            static_segment: String::new(),
            sites: Rc::clone(&self.sites),
            element_names: Rc::clone(&self.element_names),
        }
    }

    /// Returns a new identifier to bind an element name expression to.
    pub fn element_name_ident(&self) -> Ident {
        let index = self.element_names.get();
        self.element_names.set(index + 1);
        Ident::new(&format!("__element_name_{index}"), Span::call_site())
    }

    fn flush(&mut self) {
        if !self.static_segment.is_empty() {
            let mut static_segment = String::new();
            std::mem::swap(&mut self.static_segment, &mut static_segment);
            self.nodes.push(Node::StaticSegment(StaticSegment {
                string: static_segment,
            }));
        }
    }
    fn write_in_context(&mut self, context: topcoat_view::HtmlContext, s: &str) {
        context.escape(s, &mut self.static_segment);
    }

    pub fn str_unescaped(&mut self, s: &str) {
        self.static_segment.push_str(s);
    }

    /// Appends literal text escaped for a text node position.
    pub fn text(&mut self, s: &str) {
        self.write_in_context(topcoat_view::HtmlContext::Text, s);
    }

    /// Appends literal text escaped for a double-quoted attribute value
    /// position.
    pub fn attribute_value(&mut self, s: &str) {
        self.write_in_context(topcoat_view::HtmlContext::AttributeValue, s);
    }

    pub fn expr(&mut self, kind: ExprKind, tokens: TokenStream) {
        self.flush();
        self.nodes.push(Node::ExprNode(ExprNode { kind, tokens }));
    }

    pub fn local_binding(&mut self, tokens: TokenStream) {
        // Locals do not need flush because they don't affect static segments.
        self.nodes.push(Node::Local(Local { tokens }));
    }

    pub fn statement(&mut self, tokens: TokenStream) {
        self.flush();
        self.nodes.push(Node::Statement(Statement { tokens }));
    }

    /// Lowers a component invocation, keeping the path, named arguments, and
    /// lowered children for emission by [`Scope`].
    ///
    /// The invocation is numbered with the next site ordinal. Its children
    /// derive their identities below this invocation.
    pub fn component(
        &mut self,
        path: &Path,
        named_args: Vec<NamedArg>,
        children: &Nodes,
        span: Span,
    ) {
        self.flush();
        let ordinal = self.sites.get();
        self.sites.set(ordinal + 1);
        let children = (!children.is_empty()).then(|| {
            let mut child_builder = self.nested();
            children.lower(&mut child_builder);
            child_builder.finish()
        });
        self.nodes.push(Node::Component(Component {
            path: path.clone(),
            named_args,
            ordinal,
            children,
            span,
        }));
    }

    pub fn for_loop(
        &mut self,
        pat: &Pat,
        expr: &lenient::Expr,
        key: Option<lenient::Expr>,
        f: impl FnOnce(&mut ViewBuilder),
    ) {
        self.flush();
        let ordinal = self.sites.get();
        self.sites.set(ordinal + 1);
        let mut body = self.nested();
        f(&mut body);
        self.nodes.push(Node::ForLoop(Box::new(ForLoop {
            pat: pat.clone(),
            expr: expr.clone(),
            key,
            ordinal,
            body: body.finish(),
        })));
    }

    pub fn if_else(
        &mut self,
        expr: &lenient::Expr,
        f: impl FnOnce(&mut ViewBuilder, &mut ViewBuilder),
    ) {
        self.flush();
        let mut then_branch = self.nested();
        let mut else_branch = self.nested();
        f(&mut then_branch, &mut else_branch);
        self.nodes.push(Node::IfElse(IfElse {
            expr: expr.clone(),
            then_branch: then_branch.finish(),
            else_branch: else_branch.finish(),
        }));
    }

    pub fn match_expr(&mut self, expr: &lenient::Expr, f: impl FnOnce(&mut MatchArmsBuilder)) {
        self.flush();
        let mut builder = MatchArmsBuilder {
            arms: Vec::new(),
            template: self.nested(),
        };
        f(&mut builder);
        self.nodes.push(Node::MatchExpr(MatchExpr {
            expr: expr.clone(),
            arms: builder.arms,
        }));
    }

    /// Flushes any pending literal markup and returns the lowered [`Scope`].
    pub fn finish(mut self) -> Scope {
        self.flush();
        Scope::new(self.nodes)
    }
}

/// Collects the arms of a [`Node::MatchExpr`], each lowered into its own
/// [`Scope`].
pub(crate) struct MatchArmsBuilder {
    arms: Vec<MatchArm>,
    /// An empty builder in the enclosing builder's context, cloned as the
    /// starting point of every arm body.
    template: ViewBuilder,
}

impl MatchArmsBuilder {
    pub fn arm(
        &mut self,
        pat: &Pat,
        guard: Option<&lenient::Expr>,
        f: impl FnOnce(&mut ViewBuilder),
    ) {
        let mut body = self.template.nested();
        f(&mut body);
        self.arms.push(MatchArm {
            pat: pat.clone(),
            guard: guard.cloned(),
            body: body.finish(),
        });
    }
}

#[cfg(test)]
mod tests {
    use quote::quote;

    use super::*;

    fn rendered(builder: ViewBuilder) -> String {
        builder.finish().emit_view().to_string()
    }

    #[test]
    fn adjacent_literal_text_is_written_as_one_string() {
        let mut builder = ViewBuilder::new();
        builder.str_unescaped("<div>");
        builder.text("hello");
        builder.str_unescaped("</div>");
        let out = rendered(builder);
        assert!(
            out.contains("__f . write_str_unescaped (\"<div>hello</div>\")"),
            "{out}"
        );
    }

    #[test]
    fn literal_text_is_escaped_for_its_position() {
        let mut builder = ViewBuilder::new();
        builder.str_unescaped("<p>");
        builder.text("a < b & \"c\"");
        builder.str_unescaped("</p>");
        let out = rendered(builder);
        assert!(out.contains("a &lt; b &amp; \\\"c\\\""), "{out}");

        let mut builder = ViewBuilder::new();
        builder.str_unescaped("<p x=\"");
        builder.attribute_value("a < b & \"c\"");
        builder.str_unescaped("\">");
        let out = rendered(builder);
        assert!(out.contains("a < b &amp; &quot;c&quot;"), "{out}");
    }

    #[test]
    fn sites_are_numbered_in_lowering_order_across_nested_scopes() {
        fn add_component(builder: &mut ViewBuilder, name: &str) {
            let path = syn::parse_str(name).unwrap();
            builder.component(&path, Vec::new(), &syn::parse_quote!(), Span::call_site());
        }

        let mut builder = ViewBuilder::new();
        add_component(&mut builder, "first");
        builder.if_else(&syn::parse_quote!(cond), |then_branch, _| {
            add_component(then_branch, "second");
        });
        add_component(&mut builder, "third");
        let out = rendered(builder);
        for (name, ordinal) in [("first", "0u32"), ("second", "1u32"), ("third", "2u32")] {
            let component = out.find(&format!("{name} :: props_builder")).expect(&out);
            let site = component + out[component..].find("u32").expect(&out);
            assert!(
                out[..site + 3].ends_with(ordinal),
                "expected site {ordinal} for `{name}` in {out}"
            );
        }
    }

    #[test]
    fn a_local_binding_is_evaluated_before_the_body_waits() {
        let mut builder = ViewBuilder::new();
        builder.local_binding(quote! { let x = value; });
        builder.str_unescaped("ok");
        let out = rendered(builder);
        let binding = out.find("let x = value ;").expect(&out);
        let ready = out.find("__children . ready ()").expect(&out);
        assert!(binding < ready, "{out}");
    }
}
