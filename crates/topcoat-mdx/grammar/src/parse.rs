//! Parser configuration for `markdown-rs`.
//!
//! Provides `get_parse_options()` which returns the `ParseOptions` used for
//! every document. HTML passthrough (`html_flow`, `html_text`) is
//! intentionally disabled so that raw markup never reaches the output.

use markdown::{Constructs, ParseOptions};

/// Returns the default parse options for MDX compilation.
///
/// Enables GFM extensions (tables, strikethrough, task lists, autolinks,
/// footnotes).
///
/// HTML passthrough is disabled: raw `<script>` or `<iframe>` tags in a
/// document must not slip through to the generated view.
#[must_use]
pub fn get_parse_options() -> ParseOptions {
    let mut constructs = Constructs::gfm();
    constructs.html_flow = false;
    constructs.html_text = false;
    ParseOptions {
        constructs,
        ..ParseOptions::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enables_gfm() {
        let constructs = get_parse_options().constructs;
        assert!(constructs.gfm_table);
        assert!(constructs.gfm_strikethrough);
        assert!(constructs.gfm_task_list_item);
        assert!(constructs.gfm_footnote_definition);
    }

    #[test]
    fn disables_html_passthrough() {
        let constructs = get_parse_options().constructs;
        assert!(!constructs.html_flow);
        assert!(!constructs.html_text);
    }
}
