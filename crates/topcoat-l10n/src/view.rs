use topcoat_core::context::Cx;
use topcoat_view::{AttributeValueFragment, Formatter, NodeFragment};

use crate::{Direction, LanguageIdentifier, Locale};

impl AttributeValueFragment for Direction {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.as_str().len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self.as_str());
    }
}

impl AttributeValueFragment for &LanguageIdentifier {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self.to_string());
    }
}

impl AttributeValueFragment for LanguageIdentifier {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        AttributeValueFragment::fmt(&self, cx, f);
    }
}

/// Lets a type and references to it render as view text through
/// [`Display`](std::fmt::Display).
macro_rules! impl_node_fragment {
    ($ty:ty) => {
        impl NodeFragment for &$ty {
            #[inline]
            fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
                f.write_str(&self.to_string());
            }
        }

        impl NodeFragment for $ty {
            #[inline]
            fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
                NodeFragment::fmt(&self, cx, f);
            }
        }
    };
}

impl_node_fragment!(LanguageIdentifier);
impl_node_fragment!(Locale);
