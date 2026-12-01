use std::borrow::Cow;

use topcoat_view::{Rendered, Unescaped, svg::ViewBox};

/// An SVG icon's view box and body markup.
///
/// The body is the icon's inner SVG markup, without the `<svg>` element
/// itself. Render it with the [`icon`](../topcoat/icon/struct.icon.html) component.
#[derive(Debug, Clone)]
pub struct IconData {
    view_box: ViewBox,
    body: Cow<'static, str>,
}

impl IconData {
    /// Creates an icon from its view box and the rendered markup of its
    /// body.
    #[must_use]
    pub fn new(view_box: ViewBox, body: Rendered) -> Self {
        Self {
            view_box,
            body: Cow::Owned(body.html),
        }
    }

    /// Creates an icon from trusted SVG markup. The body is rendered without
    /// escaping or validation, so it must not contain untrusted input.
    #[must_use]
    pub const fn unescaped_unchecked(view_box: ViewBox, body: &'static str) -> Self {
        Self {
            view_box,
            body: Cow::Borrowed(body),
        }
    }

    /// The icon's view box.
    #[must_use]
    pub const fn view_box(&self) -> ViewBox {
        self.view_box
    }

    /// Consumes the icon and returns the markup of its body.
    #[must_use]
    pub fn into_body(self) -> Unescaped<Cow<'static, str>> {
        Unescaped::new_unchecked(self.body)
    }
}
