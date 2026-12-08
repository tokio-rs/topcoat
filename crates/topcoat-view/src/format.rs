use core::fmt::NumBuffer;
use std::fmt::Write;

#[cfg(feature = "http")]
use http::{HeaderMap, StatusCode};
use topcoat_core::context::Cx;

use crate::{
    AttributeFragment, AttributeKeyFragment, AttributeValueFragment, ElementNameFragment,
    HtmlContext, NodeFragment, RegionId, Rendered, Unescaped,
};

macro_rules! impl_write_integer {
    ($method:ident, $ty:ty) => {
        #[doc = concat!("Writes a `", stringify!($ty), "` as text.")]
        #[inline]
        pub fn $method(&mut self, value: $ty) {
            self.out
                .html
                .push_str(value.format_into(&mut NumBuffer::new()));
        }
    };
}

macro_rules! impl_write_float {
    ($method:ident, $ty:ty) => {
        #[doc = concat!("Writes a `", stringify!($ty), "` as text.")]
        #[inline]
        pub fn $method(&mut self, value: $ty) {
            write!(self.out.html, "{value}").expect("writing to a string cannot fail");
        }
    };
}

/// Writes HTML.
///
/// The formatter tracks the HTML position it writes into and escapes or
/// validates text for that position. A new formatter starts in text
/// position.
///
/// Methods ending in `_unescaped` bypass escaping and require trusted input.
pub struct Formatter<'a> {
    out: &'a mut Rendered,
    context: HtmlContext,
}

impl<'a> Formatter<'a> {
    /// Creates a formatter that appends to `out`.
    #[inline]
    pub fn new(out: &'a mut Rendered) -> Self {
        Self {
            out,
            context: HtmlContext::Text,
        }
    }

    /// Runs `f` with this formatter in a different HTML position, then
    /// restores the current position.
    ///
    /// Keep this private so callers cannot bypass a position's escaping rules.
    #[inline]
    pub(crate) fn in_context<R>(
        &mut self,
        context: HtmlContext,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let previous = std::mem::replace(&mut self.context, context);
        let result = f(self);
        self.context = previous;
        result
    }

    /// Writes a value in node position.
    #[doc(hidden)]
    #[inline]
    pub fn node(&mut self, cx: &Cx, value: impl NodeFragment) {
        self.in_context(HtmlContext::Text, |f| value.fmt(cx, f));
    }

    /// Writes a value in element name position.
    #[doc(hidden)]
    #[inline]
    pub fn element_name(&mut self, cx: &Cx, value: impl ElementNameFragment) {
        self.in_context(HtmlContext::ElementName, |f| value.fmt(cx, f));
    }

    /// Writes a value in attribute key position.
    #[doc(hidden)]
    #[inline]
    pub fn attribute_key(&mut self, cx: &Cx, value: impl AttributeKeyFragment) {
        self.in_context(HtmlContext::AttributeKey, |f| value.fmt(cx, f));
    }

    /// Writes a value in attribute value position.
    #[doc(hidden)]
    #[inline]
    pub fn attribute_value(&mut self, cx: &Cx, value: impl AttributeValueFragment) {
        self.in_context(HtmlContext::AttributeValue, |f| value.fmt(cx, f));
    }

    /// Writes a whole attribute from its literal opening and a value.
    ///
    /// The opening is the leading space, the name and `="` of the attribute,
    /// written verbatim. The key is the name alone. The attribute is not
    /// written if the value marks it as absent. The extra attributes of the
    /// value are written first in either case.
    #[doc(hidden)]
    #[inline]
    pub fn attribute(
        &mut self,
        cx: &Cx,
        opening: &'static str,
        key: &'static str,
        value: impl AttributeValueFragment,
    ) {
        self.attributes(cx, value.extra_attributes(&Unescaped::new_unchecked(key)));
        if value.attribute_present() {
            self.write_str_unescaped(opening);
            self.attribute_value(cx, value);
            self.write_str_unescaped("\"");
        }
    }

    /// Writes a value that covers whole attributes.
    ///
    /// The value switches between key and value position itself. Text it
    /// writes directly is escaped as an attribute value.
    #[doc(hidden)]
    #[inline]
    pub fn attributes(&mut self, cx: &Cx, value: impl AttributeFragment) {
        self.in_context(HtmlContext::AttributeValue, |f| value.fmt(cx, f));
    }

    /// Writes a string, escaped for the current position.
    ///
    /// # Panics
    ///
    /// Panics in a name position when `value` contains a character that is
    /// not allowed in a name.
    #[inline]
    #[track_caller]
    pub fn write_str(&mut self, value: &str) {
        self.context.escape(value, &mut self.out.html);
    }

    /// Writes a string verbatim.
    ///
    /// Use this only for trusted markup. Passing untrusted input can lead to
    /// XSS vulnerabilities.
    #[inline]
    pub fn write_str_unescaped(&mut self, value: &str) {
        self.out.html.push_str(value);
    }

    /// Writes a character, escaped for the current position.
    ///
    /// # Panics
    ///
    /// Panics in a name position when `value` is not allowed in a name.
    #[inline]
    #[track_caller]
    pub fn write_char(&mut self, value: char) {
        self.write_str(value.encode_utf8(&mut [0; 4]));
    }

    /// Writes a `bool` as text.
    #[inline]
    pub fn write_bool(&mut self, value: bool) {
        self.out.html.push_str(if value { "true" } else { "false" });
    }

    impl_write_integer!(write_i8, i8);
    impl_write_integer!(write_i16, i16);
    impl_write_integer!(write_i32, i32);
    impl_write_integer!(write_i64, i64);
    impl_write_integer!(write_i128, i128);
    impl_write_integer!(write_isize, isize);
    impl_write_integer!(write_u8, u8);
    impl_write_integer!(write_u16, u16);
    impl_write_integer!(write_u32, u32);
    impl_write_integer!(write_u64, u64);
    impl_write_integer!(write_u128, u128);
    impl_write_integer!(write_usize, usize);
    impl_write_float!(write_f32, f32);
    impl_write_float!(write_f64, f64);

    /// Writes an HTML comment whose body is written by `build`.
    ///
    /// Text written by `build` is escaped so it cannot close the comment.
    /// The browser does not decode the escapes, so whoever reads the comment
    /// has to.
    ///
    /// # Panics
    ///
    /// Panics outside of text position.
    #[inline]
    #[track_caller]
    pub fn write_comment(&mut self, build: impl FnOnce(&mut Formatter<'_>)) {
        assert!(
            self.context == HtmlContext::Text,
            "tried to write a comment in html context {:?}",
            self.context,
        );
        self.write_str_unescaped("<!--");
        self.in_context(HtmlContext::Comment, build);
        self.write_str_unescaped("-->");
    }

    /// Writes rendered HTML verbatim and declares its status code and
    /// headers.
    // Only the headers are taken by value.
    #[cfg_attr(not(feature = "http"), allow(clippy::needless_pass_by_value))]
    pub(crate) fn write_rendered(&mut self, rendered: Rendered) {
        self.write_str_unescaped(&rendered.html);
        #[cfg(feature = "http")]
        {
            if let Some(status_code) = rendered.status_code {
                self.write_status_code(status_code);
            }
            self.write_headers(rendered.headers);
        }
    }

    /// The bytes the two markers around a region take together.
    pub(crate) const REGION_MARKERS_LEN: usize = "<!--::topcoat::region::start()-->".len()
        + "<!--::topcoat::region::end()-->".len()
        + 2 * RegionId::WIRE_LEN;

    /// Writes the marker that starts the region `region`.
    ///
    /// # Panics
    ///
    /// Panics outside of text position.
    #[track_caller]
    pub(crate) fn write_region_start(&mut self, region: RegionId) {
        assert!(
            self.context == HtmlContext::Text,
            "tried to write a region start in html context {:?}",
            self.context,
        );
        write!(self.out.html, "<!--::topcoat::region::start({region})-->")
            .expect("writing to a string cannot fail");
    }

    /// Writes the marker that ends the region `region`.
    ///
    /// # Panics
    ///
    /// Panics outside of text position.
    #[track_caller]
    pub(crate) fn write_region_end(&mut self, region: RegionId) {
        assert!(
            self.context == HtmlContext::Text,
            "tried to write a region end in html context {:?}",
            self.context,
        );
        write!(self.out.html, "<!--::topcoat::region::end({region})-->")
            .expect("writing to a string cannot fail");
    }

    /// Declares the response status code. Writes no HTML.
    ///
    /// The first status code declared wins.
    #[cfg(feature = "http")]
    #[inline]
    pub fn write_status_code(&mut self, status_code: StatusCode) {
        self.out.status_code.get_or_insert(status_code);
    }

    /// Declares response headers. Writes no HTML.
    ///
    /// The first declaration that mentions a header name provides all of
    /// that name's values.
    #[cfg(feature = "http")]
    pub fn write_headers(&mut self, headers: HeaderMap) {
        if self.out.headers.is_empty() {
            self.out.headers = headers;
            return;
        }
        for name in headers.keys() {
            if !self.out.headers.contains_key(name) {
                for value in headers.get_all(name) {
                    self.out.headers.append(name.clone(), value.clone());
                }
            }
        }
    }
}

/// Text written with `write!` is escaped for the current position.
impl Write for Formatter<'_> {
    #[inline]
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        Formatter::write_str(self, s);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use topcoat_core::identity::{Identity, SiteKey};

    use super::*;

    /// Returns the HTML `f` writes in the position `context`.
    fn written(context: HtmlContext, f: impl FnOnce(&mut Formatter<'_>)) -> String {
        let mut out = Rendered::default();
        Formatter::new(&mut out).in_context(context, f);
        out.html
    }

    #[test]
    fn write_str_escapes_for_the_position() {
        let text = written(HtmlContext::Text, |f| f.write_str("<b> & \"q\""));
        assert_eq!(text, "&lt;b&gt; &amp; \"q\"");

        let value = written(HtmlContext::AttributeValue, |f| f.write_str("<b> & \"q\""));
        assert_eq!(value, "<b> &amp; &quot;q&quot;");
    }

    #[test]
    fn the_region_markers_take_the_declared_length() {
        let site = SiteKey::new(file!(), line!(), column!(), 0);
        let region = RegionId::new(Identity::ROOT, site);
        let markers = written(HtmlContext::Text, |f| {
            f.write_region_start(region);
            f.write_region_end(region);
        });
        assert_eq!(markers.len(), Formatter::REGION_MARKERS_LEN);
    }

    #[test]
    fn a_new_formatter_writes_text() {
        let mut out = Rendered::default();
        Formatter::new(&mut out).write_str("<b>");
        assert_eq!(out.html, "&lt;b&gt;");
    }

    #[test]
    fn a_value_is_escaped_for_the_position_it_is_written_in() {
        let cx = Cx::new();
        let value = written(HtmlContext::Text, |f| f.attribute_value(&cx, "<\""));
        assert_eq!(value, "<&quot;");

        let node = written(HtmlContext::AttributeValue, |f| f.node(&cx, "<\""));
        assert_eq!(node, "&lt;\"");
    }

    #[test]
    fn an_attribute_is_written_whole_or_not_at_all() {
        let cx = Cx::new();
        let present = written(HtmlContext::Text, |f| f.attribute(&cx, " title=\"", "a\"b"));
        assert_eq!(present, " title=\"a&quot;b\"");

        let absent = written(HtmlContext::Text, |f| f.attribute(&cx, " hidden=\"", false));
        assert_eq!(absent, "");
    }

    #[test]
    #[should_panic(expected = "invalid")]
    fn a_name_position_checks_the_value() {
        let cx = Cx::new();
        written(HtmlContext::Text, |f| f.element_name(&cx, "div onclick"));
    }

    #[test]
    fn write_str_unescaped_is_verbatim() {
        let out = written(HtmlContext::Text, |f| f.write_str_unescaped("<b>raw</b>"));
        assert_eq!(out, "<b>raw</b>");
    }

    #[test]
    fn write_char_escapes_for_the_position() {
        let out = written(HtmlContext::Text, |f| {
            f.write_char('<');
            f.write_char('é');
        });
        assert_eq!(out, "&lt;é");
    }

    #[test]
    fn the_write_macro_escapes_for_the_position() {
        let (one, two) = (1, "<two>");
        let out = written(HtmlContext::Text, |f| {
            write!(f, "{one} < {two}").unwrap();
        });
        assert_eq!(out, "1 &lt; &lt;two&gt;");
    }

    #[test]
    #[should_panic(expected = "invalid attribute key")]
    fn a_name_position_rejects_forbidden_characters() {
        written(HtmlContext::AttributeKey, |f| f.write_str("on click"));
    }

    #[test]
    fn primitives_are_written_as_text() {
        let out = written(HtmlContext::Text, |f| {
            f.write_i32(-42);
            f.write_str(" ");
            f.write_bool(true);
            f.write_str(" ");
            f.write_f64(1.5);
            f.write_str(" ");
            f.write_i128(-1 << 100);
            f.write_str(" ");
            f.write_u128(1 << 100);
        });
        assert_eq!(
            out,
            "-42 true 1.5 -1267650600228229401496703205376 1267650600228229401496703205376"
        );
    }

    #[test]
    fn text_in_a_comment_cannot_close_it() {
        let out = written(HtmlContext::Text, |f| {
            f.write_comment(|f| f.write_str("a --> b"));
        });
        assert!(out.starts_with("<!--"));
        assert!(out.ends_with("-->"));
        assert_eq!(out.matches("-->").count(), 1);
    }

    #[test]
    fn the_position_is_restored_after_a_comment() {
        let out = written(HtmlContext::Text, |f| {
            f.write_comment(|_| {});
            f.write_str("\"<\"");
        });
        assert!(out.ends_with("\"&lt;\""));
    }

    #[test]
    #[should_panic(expected = "comment")]
    fn a_comment_outside_of_text_panics() {
        written(HtmlContext::AttributeValue, |f| f.write_comment(|_| {}));
    }

    #[cfg(feature = "http")]
    #[test]
    fn the_first_status_code_wins() {
        let mut out = Rendered::default();
        let mut f = Formatter::new(&mut out);
        f.write_status_code(StatusCode::NOT_FOUND);
        f.write_status_code(StatusCode::OK);
        assert_eq!(out.status_code, Some(StatusCode::NOT_FOUND));
    }

    #[cfg(feature = "http")]
    #[test]
    fn the_first_declaration_of_a_header_name_wins() {
        use http::header::{CACHE_CONTROL, VARY};

        let mut first = HeaderMap::new();
        first.append(VARY, "accept".parse().unwrap());
        first.append(VARY, "cookie".parse().unwrap());
        let mut second = HeaderMap::new();
        second.append(VARY, "origin".parse().unwrap());
        second.append(CACHE_CONTROL, "no-store".parse().unwrap());

        let mut out = Rendered::default();
        let mut f = Formatter::new(&mut out);
        f.write_headers(first);
        f.write_headers(second);

        let vary: Vec<_> = out.headers.get_all(VARY).iter().collect();
        assert_eq!(vary, ["accept", "cookie"]);
        assert_eq!(out.headers.get(CACHE_CONTROL).unwrap(), "no-store");
    }
}
