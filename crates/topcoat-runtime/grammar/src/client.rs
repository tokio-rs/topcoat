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

/// A client item, kept exactly as it was written.
///
/// The expansion contains these tokens unchanged, so the compiler and editors
/// work on the user's own code. Use [`item`](Self::item) to inspect it.
pub struct ClientItem {
    pub tokens: TokenStream,
}

impl ClientItem {
    /// Parses the tokens as an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the tokens are not a valid item.
    pub fn item(&self) -> syn::Result<syn::Item> {
        syn::parse2(self.tokens.clone())
    }
}

impl Parse for ClientItem {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            tokens: input.parse()?,
        })
    }
}

impl ToTokens for ClientItem {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.tokens.to_tokens(tokens);
    }
}

/// A `#[client]` attribute together with the item it is attached to.
pub struct Client(ClientAttr, ClientItem);

impl Client {
    #[must_use]
    pub fn new(attr: ClientAttr, item: ClientItem) -> Self {
        Self(attr, item)
    }

    /// Parses the attribute's arguments and the item it is attached to.
    ///
    /// # Errors
    ///
    /// Returns an error if either token stream cannot be read.
    pub fn parse(attr: TokenStream, item: TokenStream) -> syn::Result<Self> {
        Ok(Self::new(syn::parse2(attr)?, syn::parse2(item)?))
    }
}

impl ToTokens for Client {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Self(attr, item) = self;
        item.to_tokens(tokens);
        if let Some(error) = attr.error() {
            error.to_compile_error().to_tokens(tokens);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expansion_is_the_item_as_written() {
        // The last one is not valid Rust. An item that is still being typed
        // must reach the compiler and the editor unchanged as well.
        for source in [
            "struct Todo { title: String, done: bool }",
            "fn double(value: u32) -> u32 { value * 2 }",
            "struct Todo { title: }",
        ] {
            let item: ClientItem = syn::parse_str(source).unwrap();
            let written: TokenStream = source.parse().unwrap();
            assert_eq!(
                item.to_token_stream().to_string(),
                written.to_string(),
                "{source}",
            );
        }
    }

    #[test]
    fn item_is_parsed_from_the_tokens() {
        let item: ClientItem = syn::parse_str("enum Filter { All, Done }").unwrap();
        assert!(matches!(item.item(), Ok(syn::Item::Enum(_))));

        let item: ClientItem = syn::parse_str("struct Todo { title: }").unwrap();
        assert!(item.item().is_err());
    }

    #[test]
    fn arguments_are_reported_without_dropping_the_item() {
        let source = "struct Todo { title: String }";
        let written: TokenStream = source.parse().unwrap();

        let plain = Client::parse(TokenStream::new(), written.clone()).unwrap();
        assert_eq!(plain.to_token_stream().to_string(), written.to_string());

        let extra = Client::parse(quote::quote!(island), written.clone()).unwrap();
        let expanded = extra.to_token_stream().to_string();
        assert!(expanded.contains("compile_error"));
        assert!(expanded.starts_with(&written.to_string()));
    }
}
