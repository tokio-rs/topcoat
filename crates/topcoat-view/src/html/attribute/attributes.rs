use std::collections::HashMap;

use topcoat_core::context::Cx;

use crate::{
    Attribute, AttributeFragment, AttributeKey, AttributeKeyFragment, AttributeValue,
    AttributeValueFragment, Formatter,
};

/// A runtime collection of HTML attributes with unique keys.
///
/// Each key appears at most once. Inserting the same key again replaces its
/// value. Attribute order is unspecified.
/// Prefer constructing `Attributes` with the [`attributes!`](macro.attributes.html)
/// macro.
///
/// Keys and values are captured when inserted. The collection can be built
/// separately from the element that renders it.
#[derive(Debug, Default, Clone)]
pub struct Attributes {
    map: HashMap<AttributeKey, AttributeValue>,
}

impl Attributes {
    /// Creates an empty attribute collection.
    ///
    /// Prefer the
    /// [`attributes!`](https://docs.rs/topcoat/latest/topcoat/view/macro.attributes.html)
    /// macro when writing attributes directly. Use this constructor when the
    /// collection must be populated incrementally.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Attributes::default()
    }

    /// Creates an empty attribute collection with space for at least `capacity`
    /// attributes.
    #[inline]
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            map: HashMap::with_capacity(capacity),
        }
    }

    /// Returns `true` if this collection contains an attribute with key `k`.
    #[inline]
    pub fn contains_key(&self, k: impl AsRef<str>) -> bool {
        self.map.contains_key(k.as_ref())
    }

    /// Returns the captured value stored for attribute key `k`, if present.
    #[inline]
    pub fn get(&self, k: impl AsRef<str>) -> Option<&AttributeValue> {
        self.map.get(k.as_ref())
    }

    /// Inserts or replaces an attribute.
    ///
    /// Returns the previous value if the key was present. If `v` reports
    /// that its attribute should be omitted, stores an absent value. This
    /// still replaces the previous value and retains the key, but renders no
    /// attribute.
    ///
    /// # Panics
    ///
    /// Panics when `k` writes a character that is not allowed in a name.
    #[inline]
    #[track_caller]
    pub fn insert(
        &mut self,
        cx: &Cx,
        k: impl AttributeKeyFragment,
        v: impl AttributeValueFragment,
    ) -> Option<AttributeValue> {
        let key = AttributeKey::capture(cx, k);
        let value = AttributeValue::capture(cx, &key, v);
        self.map.insert(key, value)
    }

    /// Removes an attribute, returning its captured value if the key was
    /// present.
    #[inline]
    pub fn remove(&mut self, k: impl AsRef<str>) -> Option<AttributeValue> {
        self.map.remove(k.as_ref())
    }

    /// Removes all attributes from the collection.
    #[inline]
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Inserts every `(key, value)` entry from `iter`, replacing any keys
    /// already present.
    #[inline]
    pub fn extend(&mut self, iter: impl IntoIterator<Item = (AttributeKey, AttributeValue)>) {
        self.map.extend(iter);
    }

    /// Returns an iterator over attribute keys and captured values.
    #[inline]
    pub fn iter(&self) -> <&Self as IntoIterator>::IntoIter {
        self.into_iter()
    }
}

impl AttributeFragment for Attributes {
    fn size_hint(&self) -> usize {
        self.iter()
            .map(|(key, value)| Attribute::new(key, value).size_hint())
            .sum()
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        for (key, value) in self {
            Attribute::new(key, value).fmt(cx, f);
        }
    }
}

impl IntoIterator for Attributes {
    type Item = (AttributeKey, AttributeValue);
    type IntoIter = std::collections::hash_map::IntoIter<AttributeKey, AttributeValue>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.map.into_iter()
    }
}

impl<'a> IntoIterator for &'a Attributes {
    type Item = (&'a AttributeKey, &'a AttributeValue);
    type IntoIter = std::collections::hash_map::Iter<'a, AttributeKey, AttributeValue>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.map.iter()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use topcoat_core::context::Cx;

    use super::*;
    use crate::Rendered;

    fn render(cx: &Cx, attrs: Attributes) -> String {
        let mut out = Rendered::default();
        attrs.fmt(cx, &mut Formatter::new(&mut out));
        out.html
    }

    #[test]
    fn new_is_empty() {
        let attrs = Attributes::new();
        assert!(!attrs.contains_key("class"));
        assert_eq!(attrs.iter().count(), 0);
    }

    #[test]
    fn with_capacity_is_empty() {
        let attrs = Attributes::with_capacity(4);
        assert_eq!(attrs.iter().count(), 0);
    }

    #[test]
    fn insert_then_contains_key() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        assert!(attrs.contains_key("class"));
        assert!(!attrs.contains_key("id"));
    }

    #[test]
    fn insert_returns_none_for_new_key() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        assert!(attrs.insert(cx, "class", "button").is_none());
    }

    #[test]
    fn insert_replaces_existing_value() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        let previous = attrs.insert(cx, "class", "link");
        assert!(previous.is_some());
        assert_eq!(render(cx, attrs), " class=\"link\"");
    }

    /// A value that asks for an attribute next to its own.
    struct Live;

    impl AttributeValueFragment for Live {
        fn attribute_present(&self) -> bool {
            true
        }

        fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
            f.write_str("on");
        }

        fn extra_attributes<K>(&self, key: &K) -> impl AttributeFragment
        where
            K: AttributeKeyFragment + Clone,
        {
            Attribute::new(("data-live:", key.clone()), "yes")
        }
    }

    #[test]
    fn extra_attributes_stay_with_their_value() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "hidden", Live);
        assert_eq!(
            render(cx, attrs.clone()),
            " data-live:hidden=\"yes\" hidden=\"on\"",
        );

        // Replacing the value must not leave the extra attributes of the
        // earlier one behind.
        attrs.insert(cx, "hidden", "until-found");
        assert_eq!(render(cx, attrs), " hidden=\"until-found\"");
    }

    #[test]
    fn get_returns_inserted_value() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        assert!(attrs.get("class").is_some());
        assert!(attrs.get("missing").is_none());
    }

    #[test]
    fn remove_returns_value_and_deletes_entry() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        assert!(attrs.remove("class").is_some());
        assert!(!attrs.contains_key("class"));
        assert!(attrs.remove("class").is_none());
    }

    #[test]
    fn clear_removes_all_entries() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        attrs.insert(cx, "id", "submit");
        attrs.clear();
        assert_eq!(attrs.iter().count(), 0);
        assert!(!attrs.contains_key("class"));
    }

    #[test]
    fn renders_single_attribute() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        assert_eq!(render(cx, attrs), " class=\"button\"");
    }

    #[test]
    fn renders_multiple_attributes() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        attrs.insert(cx, "id", "submit");
        let rendered = render(cx, attrs);
        let parts: HashSet<&str> = rendered
            .split_terminator(' ')
            .filter(|s| !s.is_empty())
            .collect();
        let expected: HashSet<&str> = ["class=\"button\"", "id=\"submit\""].into_iter().collect();
        assert_eq!(parts, expected);
    }

    #[test]
    fn escapes_attribute_value() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "data-x", "a\"b<c");
        assert_eq!(render(cx, attrs), " data-x=\"a&quot;b<c\"");
    }

    #[test]
    fn omits_false_boolean_attribute() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "disabled", false);
        assert_eq!(render(cx, attrs), "");
    }

    #[test]
    fn renders_true_boolean_attribute() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "disabled", true);
        assert_eq!(render(cx, attrs), " disabled=\"\"");
    }

    #[test]
    fn omits_none_option_attribute() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "title", Option::<&str>::None);
        assert!(!attrs.get("title").unwrap().is_present());
        assert_eq!(render(cx, attrs), "");
    }

    #[test]
    fn renders_some_option_attribute() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "title", Some("hello"));
        assert_eq!(render(cx, attrs), " title=\"hello\"");
    }

    #[test]
    fn iter_yields_inserted_entries() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        attrs.insert(cx, "id", "submit");
        let keys: HashSet<&str> = attrs.iter().map(|(k, _)| k.as_str()).collect();
        let expected: HashSet<&str> = ["class", "id"].into_iter().collect();
        assert_eq!(keys, expected);
    }

    #[test]
    fn into_iter_yields_inserted_entries() {
        let cx = &Cx::new();
        let mut attrs = Attributes::new();
        attrs.insert(cx, "class", "button");
        attrs.insert(cx, "id", "submit");
        let keys: HashSet<String> = attrs
            .into_iter()
            .map(|(k, _)| k.as_str().to_owned())
            .collect();
        let expected: HashSet<String> = ["class", "id"].into_iter().map(String::from).collect();
        assert_eq!(keys, expected);
    }
}
