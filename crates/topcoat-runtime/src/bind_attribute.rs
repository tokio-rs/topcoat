use topcoat_core::context::Cx;
use topcoat_view::{
    Attribute, AttributeFragment, AttributeKeyFragment, AttributeValueFragment, Formatter,
    Unescaped,
};

use crate::Expr;

#[derive(Debug, Clone)]
pub struct BindAttribute<K, V> {
    key: K,
    value: Expr<V>,
}

impl<K, V> BindAttribute<K, V> {
    #[inline]
    pub fn new(key: K, value: Expr<V>) -> Self {
        Self { key, value }
    }
}

impl<K, V> AttributeFragment for BindAttribute<K, V>
where
    K: AttributeKeyFragment + Clone,
    V: AttributeValueFragment,
{
    fn size_hint(&self) -> usize {
        /// The space before a key, `="` and the closing quote.
        const AROUND: usize = 4;

        let key = self.key.size_hint();
        let evaluated = if self.value.evaluated.attribute_present() {
            key + self.value.evaluated.size_hint() + AROUND
        } else {
            0
        };
        if self.value.is_static {
            return evaluated;
        }
        evaluated + "data-topcoat-bind:".len() + key + self.value.js.size_hint() + AROUND
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        let Expr {
            evaluated,
            js,
            is_static,
        } = self.value;

        if is_static {
            Attribute::new(self.key, evaluated).fmt(cx, f);
            return;
        }

        Attribute::new(self.key.clone(), evaluated).fmt(cx, f);
        Attribute::new(
            (Unescaped::new_unchecked("data-topcoat-bind:"), self.key),
            js,
        )
        .fmt(cx, f);
    }
}
