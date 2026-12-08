use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::parse::{Parse, ParseStream};

/// Arguments to `#[client]`, which accepts none.
///
/// The tokens are kept so that an unexpected argument is reported without
/// dropping the item.
pub struct ClientAttr {
    pub tokens: TokenStream,
}

impl ClientAttr {
    /// The error for arguments that were passed, if any.
    #[must_use]
    pub fn error(&self) -> Option<syn::Error> {
        (!self.tokens.is_empty())
            .then(|| syn::Error::new_spanned(&self.tokens, "`#[client]` takes no arguments"))
    }
}

impl Parse for ClientAttr {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            tokens: input.parse()?,
        })
    }
}

/// Client code, kept exactly as it was written.
///
/// The expansion contains these tokens unchanged, so the compiler and editors
/// work on the user's own code. Use [`syntax`](Self::syntax) to inspect it.
pub struct ClientInput {
    pub tokens: TokenStream,
}

impl ClientInput {
    /// Parses the code as an item or an expression.
    ///
    /// A macro call is read as an expression.
    ///
    /// # Errors
    ///
    /// Returns an error if the code is neither a valid item nor a valid
    /// expression.
    pub fn syntax(&self) -> syn::Result<ClientSyntax> {
        match syn::parse2::<syn::Item>(self.tokens.clone()) {
            Ok(syn::Item::Macro(_)) | Err(_) => {
                syn::parse2::<syn::Expr>(self.tokens.clone()).map(ClientSyntax::from)
            }
            Ok(item) => Ok(ClientSyntax::from(item)),
        }
    }
}

impl Parse for ClientInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            tokens: input.parse()?,
        })
    }
}

impl ToTokens for ClientInput {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.tokens.to_tokens(tokens);
    }
}

/// Client code parsed into its syntax tree.
pub enum ClientSyntax {
    Item(Box<syn::Item>),
    Expr(Box<syn::Expr>),
}

impl From<syn::Item> for ClientSyntax {
    fn from(item: syn::Item) -> Self {
        Self::Item(Box::new(item))
    }
}

impl From<syn::Expr> for ClientSyntax {
    fn from(expr: syn::Expr) -> Self {
        Self::Expr(Box::new(expr))
    }
}

/// A `#[client]` attribute together with the code it is attached to.
pub struct Client(ClientAttr, ClientInput);

impl Client {
    #[must_use]
    pub fn new(attr: ClientAttr, input: ClientInput) -> Self {
        Self(attr, input)
    }

    /// Parses the attribute's arguments and the code it is attached to.
    ///
    /// # Errors
    ///
    /// Returns an error if either token stream cannot be read.
    pub fn parse(attr: TokenStream, input: TokenStream) -> syn::Result<Self> {
        Ok(Self::new(syn::parse2(attr)?, syn::parse2(input)?))
    }
}

impl ToTokens for Client {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Self(attr, input) = self;
        input.to_tokens(tokens);
        if let Some(error) = attr.error() {
            error.to_compile_error().to_tokens(tokens);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expansion_is_the_code_as_written() {
        // The last two are not valid Rust. Code that is still being typed
        // must reach the compiler and the editor unchanged as well.
        for source in [
            "struct Todo { title: String, done: bool }",
            "fn double(value: u32) -> u32 { value * 2 }",
            "|e| count.set(count.get() + 1)",
            "|e| count.",
            "struct Todo { title: }",
        ] {
            let input: ClientInput = syn::parse_str(source).unwrap();
            let written: TokenStream = source.parse().unwrap();
            assert_eq!(
                input.to_token_stream().to_string(),
                written.to_string(),
                "{source}",
            );
        }
    }

    #[test]
    fn syntax_tells_items_from_expressions() {
        for source in [
            "struct Todo { title: String }",
            "enum Filter { All, Done }",
            "fn double(value: u32) -> u32 { value * 2 }",
            "impl Todo { fn toggle(&mut self) { self.done = !self.done; } }",
        ] {
            let input: ClientInput = syn::parse_str(source).unwrap();
            assert!(
                matches!(input.syntax(), Ok(ClientSyntax::Item(_))),
                "{source}",
            );
        }
        for source in [
            "count.get() + 1",
            "|e| open.toggle()",
            "async |e| save(title.get()).await",
            "raw! { \"window.scrollY\" }",
        ] {
            let input: ClientInput = syn::parse_str(source).unwrap();
            assert!(
                matches!(input.syntax(), Ok(ClientSyntax::Expr(_))),
                "{source}",
            );
        }
        let input: ClientInput = syn::parse_str("|e| count.").unwrap();
        assert!(input.syntax().is_err());
    }

    #[test]
    fn arguments_are_reported_without_dropping_the_code() {
        let source = "struct Todo { title: String }";
        let written: TokenStream = source.parse().unwrap();

        let plain = Client::parse(TokenStream::new(), written.clone()).unwrap();
        assert_eq!(plain.to_token_stream().to_string(), written.to_string());

        let extra = Client::parse(quote::quote!(island), written.clone()).unwrap();
        let expanded = extra.to_token_stream().to_string();
        assert!(expanded.contains("compile_error"));
        assert!(expanded.ends_with(&written.to_string()));
    }
}
