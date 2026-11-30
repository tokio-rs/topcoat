use std::borrow::Cow;

use topcoat_core::context::Cx;

use crate::{AttributeValueFragment, Formatter, HtmlContext, Unescaped};

/// A value that can be written as a class list entry.
///
/// Implement this trait to use a type in
/// [`class!`](https://docs.rs/topcoat/latest/topcoat/view/macro.class.html)
/// or a [`Class`] value.
///
/// [`is_present`](Self::is_present) controls whether an entry contributes
/// text and a separator. For example, `None` and empty strings are absent.
pub trait ClassFragment {
    /// Returns whether this value contributes to the class list.
    ///
    /// An absent value is skipped entirely and does not produce a separating
    /// space.
    fn is_present(&self) -> bool;

    /// Returns roughly how many bytes this entry takes when written.
    ///
    /// The room for the content is reserved from this number before the
    /// entry is written, so it is better too high than too low. The default
    /// suits a short entry.
    #[inline]
    fn size_hint(&self) -> usize {
        32
    }

    /// Writes this class list entry.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);
}

impl ClassFragment for &str {
    #[inline]
    fn is_present(&self) -> bool {
        !self.is_empty()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::AttributeValue.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self);
    }
}

impl ClassFragment for String {
    #[inline]
    fn is_present(&self) -> bool {
        !self.is_empty()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::AttributeValue.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl ClassFragment for &String {
    #[inline]
    fn is_present(&self) -> bool {
        !self.is_empty()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::AttributeValue.size_hint(self)
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        ClassFragment::fmt(self.as_str(), cx, f);
    }
}

impl ClassFragment for Unescaped<&'static str> {
    #[inline]
    fn is_present(&self) -> bool {
        !self.0.is_empty()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(self.0);
    }
}

impl ClassFragment for Cow<'static, str> {
    #[inline]
    fn is_present(&self) -> bool {
        !self.is_empty()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::AttributeValue.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl<T> ClassFragment for Option<T>
where
    T: ClassFragment,
{
    #[inline]
    fn is_present(&self) -> bool {
        self.as_ref().is_some_and(T::is_present)
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.as_ref().map_or(0, T::size_hint)
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        if let Some(value) = self {
            value.fmt(cx, f);
        }
    }
}

/// A conditional class list entry holding whichever branch was taken.
///
/// The `class!` macro lowers an `if`/`else` entry to this enum when the two
/// branches have different types.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub enum ClassBranch<A, B> {
    Then(A),
    Else(B),
}

impl<A, B> ClassFragment for ClassBranch<A, B>
where
    A: ClassFragment,
    B: ClassFragment,
{
    #[inline]
    fn is_present(&self) -> bool {
        match self {
            Self::Then(inner) => inner.is_present(),
            Self::Else(inner) => inner.is_present(),
        }
    }

    #[inline]
    fn size_hint(&self) -> usize {
        match self {
            Self::Then(inner) => inner.size_hint(),
            Self::Else(inner) => inner.size_hint(),
        }
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        match self {
            Self::Then(inner) => inner.fmt(cx, f),
            Self::Else(inner) => inner.fmt(cx, f),
        }
    }
}

/// A writer that separates class list entries with single spaces.
///
/// Absent entries are skipped without producing a separator.
pub struct ClassWriter<'a, 'b> {
    f: &'b mut Formatter<'a>,
    first: bool,
}

impl<'a, 'b> ClassWriter<'a, 'b> {
    /// Creates a writer over `f` with no entries written yet.
    #[inline]
    pub(crate) fn new(f: &'b mut Formatter<'a>) -> Self {
        Self { f, first: true }
    }

    /// Appends an entry, separated from the previous entry by a single
    /// space.
    ///
    /// An absent entry (for example [`None`] or an empty string) is skipped
    /// entirely.
    #[inline]
    pub fn entry(&mut self, cx: &Cx, value: impl ClassFragment) -> &mut Self {
        if value.is_present() {
            if !self.first {
                self.f.write_str_unescaped(" ");
            }
            value.fmt(cx, self.f);
            self.first = false;
        }
        self
    }
}

/// One or more class list entries written through a [`ClassWriter`].
///
/// Entries can combine different types through tuples or collections.
pub trait ClassEntries {
    /// Returns whether any entry contributes to the class list.
    fn any_present(&self) -> bool;

    /// Returns roughly how many bytes the entries take when written,
    /// separators included.
    fn size_hint(&self) -> usize;

    /// Writes every entry through `writer`.
    fn write_entries(self, cx: &Cx, writer: &mut ClassWriter<'_, '_>);
}

impl<T> ClassEntries for T
where
    T: ClassFragment,
{
    #[inline]
    fn any_present(&self) -> bool {
        self.is_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        // The separator before the entry.
        ClassFragment::size_hint(self) + 1
    }

    #[inline]
    fn write_entries(self, cx: &Cx, writer: &mut ClassWriter<'_, '_>) {
        writer.entry(cx, self);
    }
}

impl ClassEntries for () {
    #[inline]
    fn any_present(&self) -> bool {
        false
    }

    #[inline]
    fn size_hint(&self) -> usize {
        0
    }

    #[inline]
    fn write_entries(self, _cx: &Cx, _writer: &mut ClassWriter<'_, '_>) {}
}

impl<T> ClassEntries for Vec<T>
where
    T: ClassEntries,
{
    #[inline]
    fn any_present(&self) -> bool {
        self.iter().any(ClassEntries::any_present)
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.iter().map(ClassEntries::size_hint).sum()
    }

    #[inline]
    fn write_entries(self, cx: &Cx, writer: &mut ClassWriter<'_, '_>) {
        for entry in self {
            entry.write_entries(cx, writer);
        }
    }
}

impl<T, const N: usize> ClassEntries for [T; N]
where
    T: ClassEntries,
{
    #[inline]
    fn any_present(&self) -> bool {
        self.iter().any(ClassEntries::any_present)
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.iter().map(ClassEntries::size_hint).sum()
    }

    #[inline]
    fn write_entries(self, cx: &Cx, writer: &mut ClassWriter<'_, '_>) {
        for entry in self {
            entry.write_entries(cx, writer);
        }
    }
}

macro_rules! impl_tuple {
    ($($ty:ident),+) => {
        impl<$($ty),+> ClassEntries for ($($ty,)+)
        where
            $($ty: ClassEntries,)+
        {
            #[inline]
            #[allow(non_snake_case)]
            fn any_present(&self) -> bool {
                let ($($ty,)+) = self;
                $($ty.any_present())||+
            }

            #[inline]
            #[allow(non_snake_case)]
            fn size_hint(&self) -> usize {
                let ($($ty,)+) = self;
                0 $(+ ClassEntries::size_hint($ty))+
            }

            #[inline]
            #[allow(non_snake_case)]
            fn write_entries(self, cx: &Cx, writer: &mut ClassWriter<'_, '_>) {
                let ($($ty,)+) = self;
                $($ty.write_entries(cx, writer);)+
            }
        }
    };
}

impl_tuple!(T1);
impl_tuple!(T1, T2);
impl_tuple!(T1, T2, T3);
impl_tuple!(T1, T2, T3, T4);
impl_tuple!(T1, T2, T3, T4, T5);
impl_tuple!(T1, T2, T3, T4, T5, T6);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12);

/// A space-separated list of HTML classes.
///
/// Prefer constructing `Class` with [`class!`](../view/macro.class.html).
/// Entries are written directly into the view when rendered.
///
/// A `Class` is used in the attribute value position of an element, where a
/// class list without present entries omits the whole attribute:
///
/// ```rust
/// # use topcoat::{context::Cx, view::{View, class, component, view}};
/// # #[component]
/// # async fn example(cx: &Cx) -> topcoat::Result<impl View> {
/// # let is_active = true;
/// Ok(view! {
///     <button class=(class!("btn", "active" if is_active))>"Save"</button>
/// })
/// # }
/// ```
#[derive(Debug, Default, Clone, Copy)]
pub struct Class<T>(pub T);

impl<T> AttributeValueFragment for Class<T>
where
    T: ClassEntries,
{
    #[inline]
    fn attribute_present(&self) -> bool {
        self.0.any_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        ClassEntries::size_hint(&self.0)
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.0.write_entries(cx, &mut ClassWriter::new(f));
    }
}

impl<T> ClassFragment for Class<T>
where
    T: ClassEntries,
{
    #[inline]
    fn is_present(&self) -> bool {
        self.0.any_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        ClassEntries::size_hint(&self.0)
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        // The surrounding class list has already written any separator for
        // this entry, so the nested list starts fresh and only separates its
        // own entries.
        self.0.write_entries(cx, &mut ClassWriter::new(f));
    }
}

/// The type of a class list built from string literals alone.
///
/// Use this type to store a literal [`class!`](../view/macro.class.html)
/// value in a constant:
///
/// ```rust
/// use topcoat::view::{StaticClass, class};
///
/// const BUTTON: StaticClass = class!("btn btn-lg rounded");
/// ```
pub type StaticClass = Class<Unescaped<&'static str>>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AttributeValue, Attributes, Rendered};

    fn render(class: Class<impl ClassEntries>) -> String {
        let mut out = Rendered::default();
        Formatter::new(&mut out).attribute_value(&Cx::new(), class);
        out.html
    }

    #[test]
    fn no_entries_is_absent() {
        let class = Class(());
        assert!(!class.attribute_present());
        assert_eq!(render(class), "");
    }

    #[test]
    fn the_size_hint_covers_the_entries_and_their_separators() {
        let class = Class(("btn", Unescaped::new_unchecked("btn-lg"), Some("active")));
        assert!(AttributeValueFragment::size_hint(&class) >= render(class).len());
    }

    #[test]
    fn a_class_list_without_entries_takes_no_room() {
        assert_eq!(AttributeValueFragment::size_hint(&Class(())), 0);
    }

    #[test]
    fn single_entry_renders_without_separator() {
        let class = Class("btn");
        assert!(class.attribute_present());
        assert_eq!(render(class), "btn");
    }

    #[test]
    fn entries_are_separated_by_single_spaces() {
        let class = Class(("btn", "btn-lg".to_owned(), Cow::Borrowed("active")));
        assert_eq!(render(class), "btn btn-lg active");
    }

    #[test]
    fn none_option_is_skipped_without_a_separator() {
        let class = Class(("a", Option::<&str>::None, "b"));
        assert_eq!(render(class), "a b");
    }

    #[test]
    fn some_option_is_rendered() {
        assert_eq!(render(Class(Some("active"))), "active");
    }

    #[test]
    fn empty_strings_are_skipped_without_a_separator() {
        let class = Class(("a", "", String::new(), Some(""), "b"));
        assert_eq!(render(class), "a b");
    }

    #[test]
    fn all_entries_absent_omits_the_attribute() {
        let class = Class(("", Option::<&str>::None));
        assert!(!class.attribute_present());
        assert_eq!(render(class), "");
    }

    #[test]
    fn skipped_leading_entry_produces_no_leading_space() {
        let class = Class((Option::<&str>::None, "a"));
        assert_eq!(render(class), "a");
    }

    #[test]
    fn entries_are_escaped_for_the_attribute_value_position() {
        assert_eq!(render(Class("a\"b")), "a&quot;b");
    }

    #[test]
    fn branch_entries_render_the_taken_branch() {
        let class = Class((
            ClassBranch::<&str, String>::Then("on"),
            ClassBranch::<&str, String>::Else("off".to_owned()),
        ));
        assert_eq!(render(class), "on off");
    }

    #[test]
    fn nested_class_is_spliced_with_separators() {
        let class = Class(("card", Class(("btn", "btn-lg"))));
        assert_eq!(render(class), "card btn btn-lg");
    }

    #[test]
    fn empty_nested_class_is_skipped_without_a_separator() {
        let class = Class(("a", Class(()), "b"));
        assert_eq!(render(class), "a b");
    }

    #[test]
    fn nested_tuples_flatten_with_separators() {
        let class = Class((("a", "b"), ("c", "d")));
        assert_eq!(render(class), "a b c d");
    }

    #[test]
    fn vec_entries_render_with_separators() {
        let class = Class(vec!["a".to_owned(), String::new(), "b".to_owned()]);
        assert_eq!(render(class), "a b");
    }

    #[test]
    fn array_entries_render_with_separators() {
        let class = Class([Some("a"), None, Some("b")]);
        assert_eq!(render(class), "a b");
    }

    #[test]
    fn attribute_value_entries_are_spliced_as_captured() {
        let cx = Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(&cx, "class", "[&>*]:mt-2");
        let value = attrs.remove("class").unwrap();
        assert_eq!(render(Class(("btn", &value))), "btn [&amp;>*]:mt-2");
    }

    #[test]
    fn absent_attribute_value_entry_is_skipped_without_a_separator() {
        let value = AttributeValue::absent();
        assert_eq!(render(Class(("a", &value, "b"))), "a b");
    }

    #[test]
    fn unescaped_entries_render_verbatim() {
        let class = Class((
            Unescaped::new_unchecked("a&quot;b"),
            Unescaped::new_unchecked("c&amp;d"),
        ));
        assert_eq!(render(class), "a&quot;b c&amp;d");
    }

    #[test]
    fn empty_unescaped_entries_are_skipped_without_a_separator() {
        let class = Class(("a", Unescaped::new_unchecked(""), "b"));
        assert_eq!(render(class), "a b");
    }

    #[test]
    fn cow_entries_render_with_separators() {
        let class = Class((
            Cow::Borrowed("static"),
            Cow::<'static, str>::Owned("owned".to_owned()),
        ));
        assert_eq!(render(class), "static owned");
    }
}
