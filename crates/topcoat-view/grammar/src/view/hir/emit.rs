use proc_macro2::{Span, TokenStream};
use quote::{TokenStreamExt, format_ident, quote, quote_spanned};
use syn::Ident;
use topcoat_core_grammar::common::paths::topcoat_view;

/// HIR nodes that add themselves to the [`Body`] of their scope.
pub(crate) trait Emit {
    fn emit(&self, body: &mut Body);
}

/// Collects what the nodes of one scope add to the body of its view.
///
/// A body has four parts. It evaluates the scope's expressions in source
/// order, waits for its child views, writes its content in source order,
/// and passes on the replacements of its child views.
pub(crate) struct Body {
    /// The statements that evaluate the scope's expressions.
    evaluate: TokenStream,
    /// What the scope writes, in source order.
    write: Vec<Write>,
    /// Roughly how many bytes the scope writes around its child views, as
    /// far as that is known when the macro runs.
    size_hint: usize,
    /// Expressions that add to `size_hint` when the body runs.
    size_hint_exprs: Vec<TokenStream>,
    /// The bindings of the child views, in position order.
    children: Vec<Ident>,
    counter: u32,
}

impl Body {
    pub(super) fn new() -> Self {
        Self {
            evaluate: TokenStream::new(),
            write: Vec::new(),
            size_hint: 0,
            size_hint_exprs: Vec::new(),
            children: Vec::new(),
            counter: 0,
        }
    }

    /// Returns a fresh identifier for a binding of the evaluate part.
    pub(super) fn fresh_ident(&mut self) -> Ident {
        let ident = format_ident!("__expr{}", self.counter);
        self.counter += 1;
        ident
    }

    /// Appends statements to the evaluate part.
    pub(super) fn evaluate(&mut self, tokens: TokenStream) {
        self.evaluate.append_all(tokens);
    }

    /// Appends statements on the formatter `__f` to the write part.
    ///
    /// `size_hint` is roughly how many bytes the statements write. The view
    /// asks for that much room before it is written, so the number is
    /// better too high than too low.
    pub(super) fn write(&mut self, size_hint: SizeHint, tokens: TokenStream) {
        match size_hint {
            SizeHint::Bytes(bytes) => self.size_hint += bytes,
            SizeHint::Expr(expr) => self.size_hint_exprs.push(expr),
        }
        if let Some(Write::Formatter(block)) = self.write.last_mut() {
            block.append_all(tokens);
        } else {
            self.write.push(Write::Formatter(tokens));
        }
    }

    /// Makes the view `value` evaluates to a child of the body, bound to
    /// `ident` in the evaluate part and written at the current place of the
    /// write part.
    ///
    /// The view is built in its pinned place. Binding it first and pinning
    /// the binding would copy all of it.
    pub(super) fn child(&mut self, span: Span, ident: &Ident, value: &TokenStream) {
        self.evaluate(quote_spanned! {span=>
            let #ident = ::core::pin::pin!(#value);
        });
        self.write.push(Write::Child {
            index: self.children.len(),
            span,
        });
        self.children.push(ident.clone());
    }

    /// Returns the statements of the body, ending in the expression the
    /// body resolves to.
    pub(super) fn finish(self) -> TokenStream {
        let Self {
            evaluate,
            write,
            size_hint,
            size_hint_exprs,
            children,
            ..
        } = self;
        let write = write.into_iter().map(|write| match write {
            Write::Formatter(block) => quote! {
                #topcoat_view::Rendered::write(|__f| {
                    #block
                });
            },
            Write::Child { index, span } => quote_spanned! {span=>
                __children.fmt(#index);
            },
        });
        quote! {
            #evaluate
            let mut __children = #topcoat_view::internal::Children::new([#(#children),*]);
            __children.ready(#size_hint #(+ #size_hint_exprs)*).await?;
            #(#write)*
            __children.updates().await
        }
    }
}

/// Roughly how many bytes a step of the write part of a [`Body`] writes.
pub(crate) enum SizeHint {
    /// A number known when the macro runs.
    Bytes(usize),
    /// A `usize` expression over the bindings of the evaluate part, for a
    /// size that depends on a value.
    Expr(TokenStream),
}

/// One step of the write part of a [`Body`].
enum Write {
    /// Statements on the formatter `__f`, run in one write block.
    Formatter(TokenStream),
    /// The first content of the child view with this index.
    Child { index: usize, span: Span },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the literal `text`.
    fn write_literal(body: &mut Body, text: &str) {
        body.write(
            SizeHint::Bytes(text.len()),
            quote! { __f.write_str_unescaped(#text); },
        );
    }

    /// Adds a child view bound to a fresh identifier.
    fn add_child(body: &mut Body) {
        let ident = body.fresh_ident();
        body.child(Span::call_site(), &ident, &quote! { view() });
    }

    #[test]
    fn adjacent_writes_share_one_write_block() {
        let mut body = Body::new();
        write_literal(&mut body, "a");
        write_literal(&mut body, "b");
        let out = body.finish().to_string();
        assert_eq!(out.matches("Rendered :: write").count(), 1, "{out}");
    }

    #[test]
    fn the_body_asks_for_the_room_of_all_its_writes() {
        let mut body = Body::new();
        write_literal(&mut body, "abc");
        add_child(&mut body);
        body.write(
            SizeHint::Expr(quote! { size_of(&value) }),
            quote! { __f.node(cx, value); },
        );
        write_literal(&mut body, "defg");
        let out = body.finish().to_string();
        assert!(
            out.contains("__children . ready (7usize + size_of (& value))"),
            "{out}"
        );
    }

    #[test]
    fn a_child_is_written_between_the_writes_around_it() {
        let mut body = Body::new();
        write_literal(&mut body, "a");
        add_child(&mut body);
        write_literal(&mut body, "b");
        let out = body.finish().to_string();

        let before = out.find("\"a\"").expect(&out);
        let child = out.find("__children . fmt (").expect(&out);
        let after = out.find("\"b\"").expect(&out);
        assert!(before < child && child < after, "{out}");
        // The child writes for itself, so no write block is open around it.
        assert_eq!(out.matches("Rendered :: write").count(), 2, "{out}");
    }

    #[test]
    fn children_are_pinned_and_collected_in_position_order() {
        let mut body = Body::new();
        add_child(&mut body);
        add_child(&mut body);
        let out = body.finish().to_string();
        assert!(
            out.contains("Children :: new ([__expr0 , __expr1])"),
            "{out}"
        );
        assert_eq!(out.matches("pin ! (").count(), 2, "{out}");
    }

    #[test]
    fn the_body_waits_before_it_writes_and_ends_with_its_updates() {
        let mut body = Body::new();
        write_literal(&mut body, "a");
        let out = body.finish().to_string();
        let ready = out.find("__children . ready (").expect(&out);
        let write = out.find("Rendered :: write").expect(&out);
        assert!(ready < write, "{out}");
        assert!(out.ends_with("__children . updates () . await"), "{out}");
    }
}
