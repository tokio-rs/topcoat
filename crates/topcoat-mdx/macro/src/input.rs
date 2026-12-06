//! Parsing of the arguments to `compile_mdx!`, `mdx_page!` and `mdx_pages!`.

use syn::{
    Ident, LitStr, Path as SynPath, Token,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
    token::Token,
};
use topcoat_core_grammar::common::ParseOption;
use topcoat_mdx_grammar::walker::Tag;

mod kw {
    syn::custom_keyword!(components);
    syn::custom_keyword!(frontmatter);
    syn::custom_keyword!(mdx_components);
    syn::custom_keyword!(overrides);
    syn::custom_keyword!(prefix);
    syn::custom_keyword!(wrapper);
}

/// The components and element overrides an MDX file may use.
///
/// The walker takes these as plain slices, so the registry stores them in that
/// shape.
#[derive(Default)]
pub(crate) struct Registry {
    /// JSX tag name to the component it renders.
    pub(crate) components: Vec<(String, SynPath)>,
    /// HTML element name to the component rendered in its place.
    pub(crate) overrides: Vec<(Tag, SynPath)>,
}

/// A single `Ident => Path` pair in the component registry.
struct ComponentPair {
    name: Ident,
    path: SynPath,
}

impl Parse for ComponentPair {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name = input.parse()?;
        input.parse::<Token![=>]>()?;
        Ok(Self {
            name,
            path: input.parse()?,
        })
    }
}

/// A braced `{ Ident => Path, ... }` component registry.
pub(crate) struct ComponentList(Vec<(String, SynPath)>);

impl Parse for ComponentList {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let content;
        syn::braced!(content in input);
        let pairs = Punctuated::<ComponentPair, Token![,]>::parse_terminated(&content)?;
        Ok(Self(
            pairs
                .into_iter()
                .map(|pair| (pair.name.to_string(), pair.path))
                .collect(),
        ))
    }
}

/// A single `"tag" => Path` pair in the overrides block.
struct OverridePair {
    tag: LitStr,
    path: SynPath,
}

impl OverridePair {
    /// The element this pair replaces.
    ///
    /// # Errors
    ///
    /// Returns an error at the tag when it is not an element a component can
    /// replace.
    fn element(&self) -> syn::Result<Tag> {
        let name = self.tag.value();
        name.parse::<Tag>()
            .ok()
            .filter(|tag| tag.is_overridable())
            .ok_or_else(|| {
                let overridable: Vec<_> = Tag::OVERRIDABLE.map(Tag::as_str).into();
                syn::Error::new(
                    self.tag.span(),
                    format!(
                        "cannot override `{name}`; overridable elements: {}",
                        overridable.join(", ")
                    ),
                )
            })
    }
}

impl Parse for OverridePair {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let tag = input.parse()?;
        input.parse::<Token![=>]>()?;
        Ok(Self {
            tag,
            path: input.parse()?,
        })
    }
}

/// A braced `{ "tag" => Path, ... }` override registry.
pub(crate) struct OverrideList(Vec<(Tag, SynPath)>);

impl Parse for OverrideList {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let content;
        syn::braced!(content in input);
        let pairs = Punctuated::<OverridePair, Token![,]>::parse_terminated(&content)?;
        let mut overrides: Vec<(Tag, SynPath)> = Vec::with_capacity(pairs.len());
        for pair in pairs {
            let tag = pair.element()?;
            // Only one component can replace an element, so a second one would
            // be silently ignored.
            if overrides.iter().any(|(registered, _)| *registered == tag) {
                return Err(syn::Error::new(
                    pair.tag.span(),
                    format!("duplicate override for `{}`", tag.as_str()),
                ));
            }
            overrides.push((tag, pair.path));
        }
        Ok(Self(overrides))
    }
}

/// A `keyword = value` argument; the `=` is not kept.
pub(crate) struct Arg<K, V> {
    pub(crate) keyword: K,
    pub(crate) value: V,
}

impl<K: Parse, V: Parse> Parse for Arg<K, V> {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let keyword = input.parse()?;
        input.parse::<Token![=]>()?;
        Ok(Self {
            keyword,
            value: input.parse()?,
        })
    }
}

impl<K: Parse + Token, V: Parse> ParseOption for Arg<K, V> {
    fn peek(input: ParseStream) -> bool {
        K::peek(input.cursor()) && input.peek2(Token![=])
    }
}

type ComponentsArg = Arg<kw::components, ComponentList>;
type OverridesArg = Arg<kw::overrides, OverrideList>;
type WrapperArg = Arg<kw::wrapper, SynPath>;
type FrontmatterArg = Arg<kw::frontmatter, SynPath>;
type PrefixArg = Arg<kw::prefix, LitStr>;

/// Parses a `, keyword = value` argument if one follows, leaving the stream
/// untouched otherwise.
fn parse_comma_option<T: ParseOption>(input: ParseStream) -> syn::Result<Option<T>> {
    if !input.peek(Token![,]) {
        return Ok(None);
    }
    let ahead = input.fork();
    ahead.parse::<Token![,]>()?;
    if !T::peek(&ahead) {
        return Ok(None);
    }
    input.parse::<Token![,]>()?;
    input.parse().map(Some)
}

/// Input for `compile_mdx!`: an optional component registry, then the path.
pub(crate) struct CompileMdxInput {
    pub(crate) registry: Registry,
    pub(crate) wrapper: Option<SynPath>,
    pub(crate) path: LitStr,
}

impl Parse for CompileMdxInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // `{ Ident => Path, ... }` or `mdx_components!{ Ident => Path, ... }`.
        let components = if input.peek(syn::token::Brace) {
            Some(input.parse::<ComponentList>()?)
        } else if input.peek(kw::mdx_components)
            && input.peek2(Token![!])
            && input.peek3(syn::token::Brace)
        {
            input.parse::<kw::mdx_components>()?;
            input.parse::<Token![!]>()?;
            Some(input.parse::<ComponentList>()?)
        } else {
            None
        };

        let Some(components) = components else {
            return Ok(Self {
                registry: Registry::default(),
                wrapper: None,
                path: input.parse()?,
            });
        };

        let overrides = parse_comma_option::<OverridesArg>(input)?;
        let wrapper = parse_comma_option::<WrapperArg>(input)?;
        input.parse::<Token![,]>()?;
        Ok(Self {
            registry: Registry {
                components: components.0,
                overrides: overrides.map_or_default(|arg| arg.value.0),
            },
            wrapper: wrapper.map(|arg| arg.value),
            path: input.parse()?,
        })
    }
}

/// The trailing `key = value` arguments `mdx_page!` and `mdx_pages!` share.
///
/// Each key may appear once, in any order.
#[derive(Default)]
struct SharedArgs {
    components: Option<ComponentsArg>,
    overrides: Option<OverridesArg>,
    wrapper: Option<WrapperArg>,
    frontmatter: Option<FrontmatterArg>,
}

impl SharedArgs {
    /// Parses one shared argument if the next tokens start one.
    ///
    /// Returns `false`, consuming nothing, when they do not.
    fn parse_one(&mut self, input: ParseStream) -> syn::Result<bool> {
        if ComponentsArg::peek(input) {
            Self::set(&mut self.components, input)?;
        } else if OverridesArg::peek(input) {
            Self::set(&mut self.overrides, input)?;
        } else if WrapperArg::peek(input) {
            Self::set(&mut self.wrapper, input)?;
        } else if FrontmatterArg::peek(input) {
            Self::set(&mut self.frontmatter, input)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// Fills `slot`, rejecting a key that was already given.
    fn set<T: Parse + Keyworded>(slot: &mut Option<T>, input: ParseStream) -> syn::Result<()> {
        let arg: T = input.parse()?;
        if slot.is_some() {
            return Err(syn::Error::new(
                arg.keyword_span(),
                format!("duplicate `{}` argument", T::NAME),
            ));
        }
        *slot = Some(arg);
        Ok(())
    }

    fn registry(&mut self) -> Registry {
        Registry {
            components: self.components.take().map_or_default(|arg| arg.value.0),
            overrides: self.overrides.take().map_or_default(|arg| arg.value.0),
        }
    }
}

/// An argument that knows how its key reads in diagnostics.
trait Keyworded {
    const NAME: &'static str;

    fn keyword_span(&self) -> proc_macro2::Span;
}

macro_rules! keyworded {
    ($keyword:ident, $value:ty) => {
        impl Keyworded for Arg<kw::$keyword, $value> {
            const NAME: &'static str = stringify!($keyword);

            fn keyword_span(&self) -> proc_macro2::Span {
                self.keyword.span
            }
        }
    };
}

keyworded!(components, ComponentList);
keyworded!(overrides, OverrideList);
keyworded!(wrapper, SynPath);
keyworded!(frontmatter, SynPath);
keyworded!(prefix, LitStr);

/// Input for `mdx_page!`: a route, a file, then optional `key = value`
/// arguments.
pub(crate) struct MdxPageInput {
    pub(crate) route: LitStr,
    pub(crate) file: LitStr,
    pub(crate) registry: Registry,
    pub(crate) wrapper: Option<SynPath>,
    pub(crate) frontmatter: Option<SynPath>,
}

impl Parse for MdxPageInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let route = input.parse()?;
        input.parse::<Token![,]>()?;
        let file = input.parse()?;

        let mut shared = SharedArgs::default();
        while input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
            // A trailing comma after the last argument ends the list.
            if input.is_empty() {
                break;
            }
            if !shared.parse_one(input)? {
                return Err(input.error(
                    "expected `overrides = { ... }`, `components = { ... }`, \
                     `wrapper = Path`, or `frontmatter = Type`",
                ));
            }
        }

        Ok(Self {
            route,
            file,
            registry: shared.registry(),
            wrapper: shared.wrapper.map(|arg| arg.value),
            frontmatter: shared.frontmatter.map(|arg| arg.value),
        })
    }
}

/// Input for `mdx_pages!`: a directory, then optional `key = value`
/// arguments.
pub(crate) struct MdxPagesInput {
    pub(crate) directory: LitStr,
    pub(crate) prefix: Option<LitStr>,
    pub(crate) registry: Registry,
    pub(crate) wrapper: Option<SynPath>,
    pub(crate) frontmatter: Option<SynPath>,
}

impl Parse for MdxPagesInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let directory = input.parse()?;

        let mut prefix: Option<PrefixArg> = None;
        let mut shared = SharedArgs::default();
        while input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
            // A trailing comma after the last argument ends the list.
            if input.is_empty() {
                break;
            }
            if PrefixArg::peek(input) {
                SharedArgs::set(&mut prefix, input)?;
            } else if !shared.parse_one(input)? {
                return Err(input.error(
                    "expected `prefix = \"/path\"`, `components = { ... }`, \
                     `overrides = { ... }`, `wrapper = Path`, or `frontmatter = Type`",
                ));
            }
        }

        Ok(Self {
            directory,
            prefix: prefix.map(|arg| arg.value),
            registry: shared.registry(),
            wrapper: shared.wrapper.map(|arg| arg.value),
            frontmatter: shared.frontmatter.map(|arg| arg.value),
        })
    }
}

#[cfg(test)]
mod tests {
    use quote::quote;
    use topcoat_mdx_grammar::walker::Tag;

    use super::{CompileMdxInput, MdxPageInput, MdxPagesInput};

    fn error_of<T: syn::parse::Parse>(tokens: proc_macro2::TokenStream) -> String {
        syn::parse2::<T>(tokens)
            .err()
            .expect("input is invalid")
            .to_string()
    }

    #[test]
    fn compile_mdx_accepts_a_bare_path() {
        let input: CompileMdxInput = syn::parse2(quote! { "a.mdx" }).unwrap();
        assert_eq!(input.path.value(), "a.mdx");
        assert_eq!(input.registry.components.len(), 0);
        assert!(input.wrapper.is_none());
    }

    #[test]
    fn compile_mdx_accepts_registry_overrides_and_wrapper() {
        let input: CompileMdxInput = syn::parse2(quote! {
            { Callout => callout, Badge => ui::badge },
            overrides = { "a" => link },
            wrapper = layout,
            "a.mdx"
        })
        .unwrap();
        let names: Vec<_> = input
            .registry
            .components
            .iter()
            .map(|(n, _)| n.as_str())
            .collect();
        assert_eq!(names, ["Callout", "Badge"]);
        assert_eq!(input.registry.overrides[0].0, Tag::A);
        assert!(input.wrapper.is_some());
        assert_eq!(input.path.value(), "a.mdx");
    }

    #[test]
    fn compile_mdx_accepts_the_mdx_components_form() {
        let input: CompileMdxInput =
            syn::parse2(quote! { mdx_components!{ Callout => callout }, "a.mdx" }).unwrap();
        assert_eq!(input.registry.components.len(), 1);
    }

    #[test]
    fn compile_mdx_registry_without_a_path_is_an_error() {
        assert!(syn::parse2::<CompileMdxInput>(quote! { { Callout => callout } }).is_err());
    }

    #[test]
    fn mdx_page_accepts_arguments_in_any_order_with_a_trailing_comma() {
        let input: MdxPageInput = syn::parse2(quote! {
            "/x", "x.mdx", frontmatter = Meta, wrapper = layout, components = { A => a },
        })
        .unwrap();
        assert!(input.frontmatter.is_some());
        assert!(input.wrapper.is_some());
        assert_eq!(input.registry.components.len(), 1);
    }

    #[test]
    fn mdx_page_rejects_an_unknown_argument() {
        let message = error_of::<MdxPageInput>(quote! { "/x", "x.mdx", prefix = "/p" });
        assert!(message.starts_with("expected `overrides"), "{message}");
    }

    #[test]
    fn duplicate_arguments_are_rejected() {
        let message = error_of::<MdxPageInput>(quote! { "/x", "x.mdx", wrapper = a, wrapper = b });
        assert_eq!(message, "duplicate `wrapper` argument");
    }

    #[test]
    fn duplicate_override_tags_are_rejected() {
        let message = error_of::<MdxPageInput>(quote! {
            "/x", "x.mdx", overrides = { "a" => first, "p" => other, "a" => second }
        });
        assert_eq!(message, "duplicate override for `a`");
        let message = error_of::<MdxPagesInput>(quote! {
            "content", overrides = { "a" => first, "a" => second }
        });
        assert_eq!(message, "duplicate override for `a`");
    }

    #[test]
    fn mdx_pages_accepts_a_prefix() {
        let input: MdxPagesInput =
            syn::parse2(quote! { "content", prefix = "/blog", wrapper = layout }).unwrap();
        assert_eq!(input.prefix.unwrap().value(), "/blog");
        assert!(input.wrapper.is_some());
    }

    #[test]
    fn mdx_pages_rejects_an_unknown_argument() {
        let message = error_of::<MdxPagesInput>(quote! { "content", sort = true });
        assert!(message.starts_with("expected `prefix"), "{message}");
    }

    #[test]
    fn overrides_reject_elements_that_cannot_be_replaced() {
        for tag in ["div", "em", "H1", ""] {
            let message = error_of::<CompileMdxInput>(quote! {
                {}, overrides = { #tag => link }, "a.mdx"
            });
            assert!(
                message.starts_with(&format!(
                    "cannot override `{tag}`; overridable elements: a,"
                )),
                "{message}"
            );
        }
    }

    #[test]
    fn overrides_are_checked_in_mdx_page_too() {
        let message = error_of::<MdxPageInput>(quote! { "/x", "x.mdx", overrides = { "x" => y } });
        assert!(message.starts_with("cannot override `x`"), "{message}");
    }
}
