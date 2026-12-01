use topcoat_core::context::{Cx, context};
use topcoat_view::{AttributeValueFragment, Formatter};

use crate::{Font, FontResolver};

impl AttributeValueFragment for Font {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        let mut url = String::new();
        let _ = context::<FontResolver>(cx).resolve(self, &mut url);
        f.write_str(&url);
    }
}
