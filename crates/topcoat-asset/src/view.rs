use topcoat_core::context::Cx;
use topcoat_view::{AttributeValueFragment, Formatter};

use crate::{Asset, asset_config};

impl AttributeValueFragment for Asset {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    /// Resolves the asset's URL with the context the view was written with,
    /// so a [`UrlForm`](topcoat_core::url_form::UrlForm) set for the view
    /// applies.
    #[track_caller]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        asset_config(cx)
            .fmt_url(cx, self, f)
            .expect("writing to a formatter cannot fail");
    }
}
