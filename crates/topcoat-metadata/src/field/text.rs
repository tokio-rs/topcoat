use std::borrow::Cow;

use topcoat_core::context::Cx;
#[cfg(feature = "l10n")]
use topcoat_l10n::Translation;
#[cfg(feature = "view")]
use topcoat_view::{AttributeValueFragment, Formatter, HtmlContext, NodeFragment};

/// A text value used in page metadata, such as a title or description.
///
/// Convert a string into this type, or use a [`Translation`] when the `l10n`
/// feature is enabled. [`resolve`](Self::resolve) returns the text to use
/// for the current request.
#[derive(Clone)]
#[non_exhaustive]
pub enum Text {
    /// A string used unchanged across requests.
    Str(Cow<'static, str>),
    /// Text translated into the request's locale.
    #[cfg(feature = "l10n")]
    Translation(Translation<'static>),
}

impl Text {
    /// Returns the text using the locale in `cx` if translation is needed.
    #[must_use]
    #[cfg_attr(not(feature = "l10n"), allow(unused_variables))]
    pub fn resolve(&self, cx: &Cx) -> Cow<'_, str> {
        match self {
            Self::Str(text) => Cow::Borrowed(text),
            #[cfg(feature = "l10n")]
            Self::Translation(translation) => translation.resolve(cx),
        }
    }

    /// Writes the text to `f`, translating it with `cx` if needed.
    #[cfg(feature = "view")]
    #[cfg_attr(not(feature = "l10n"), allow(unused_variables))]
    fn write(&self, cx: &Cx, f: &mut Formatter<'_>) {
        match self {
            Self::Str(text) => f.write_str(text),
            #[cfg(feature = "l10n")]
            Self::Translation(translation) => f.write_str(&translation.resolve(cx)),
        }
    }
}

impl From<&'static str> for Text {
    fn from(text: &'static str) -> Self {
        Self::Str(Cow::Borrowed(text))
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Self::Str(Cow::Owned(text))
    }
}

impl From<Cow<'static, str>> for Text {
    fn from(text: Cow<'static, str>) -> Self {
        Self::Str(text)
    }
}

#[cfg(feature = "l10n")]
impl From<Translation<'static>> for Text {
    fn from(translation: Translation<'static>) -> Self {
        Self::Translation(translation)
    }
}

/// Renders escaped text using the view's context to resolve translations.
#[cfg(feature = "view")]
impl NodeFragment for &Text {
    fn size_hint(&self) -> usize {
        match self {
            Text::Str(text) => HtmlContext::Text.size_hint(text),
            #[cfg(feature = "l10n")]
            Text::Translation(translation) => NodeFragment::size_hint(translation),
        }
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.write(cx, f);
    }
}

/// Renders text in an HTML attribute, resolving translations with the view's
/// context. For example, `<meta name="description" content=(description)>`.
#[cfg(feature = "view")]
impl AttributeValueFragment for &Text {
    fn attribute_present(&self) -> bool {
        true
    }

    fn size_hint(&self) -> usize {
        match self {
            Text::Str(text) => HtmlContext::AttributeValue.size_hint(text),
            #[cfg(feature = "l10n")]
            Text::Translation(translation) => AttributeValueFragment::size_hint(translation),
        }
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.write(cx, f);
    }
}
