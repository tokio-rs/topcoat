//! The HTML elements the walker emits.

use std::{error::Error, fmt, str::FromStr};

/// An HTML element the walker emits.
///
/// Some of them can be replaced by a registered component, see
/// [`Tag::is_overridable`]; the others are always emitted as plain elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tag {
    A,
    Blockquote,
    Br,
    Code,
    Del,
    Em,
    H1,
    H2,
    H3,
    H4,
    H5,
    H6,
    Hr,
    Img,
    Input,
    Li,
    Ol,
    P,
    Pre,
    Span,
    Strong,
    Sup,
    Table,
    Tbody,
    Td,
    Th,
    Thead,
    Tr,
    Ul,
}

impl Tag {
    /// Every tag, in alphabetical order of its name.
    const ALL: [Self; 29] = [
        Self::A,
        Self::Blockquote,
        Self::Br,
        Self::Code,
        Self::Del,
        Self::Em,
        Self::H1,
        Self::H2,
        Self::H3,
        Self::H4,
        Self::H5,
        Self::H6,
        Self::Hr,
        Self::Img,
        Self::Input,
        Self::Li,
        Self::Ol,
        Self::P,
        Self::Pre,
        Self::Span,
        Self::Strong,
        Self::Sup,
        Self::Table,
        Self::Tbody,
        Self::Td,
        Self::Th,
        Self::Thead,
        Self::Tr,
        Self::Ul,
    ];

    /// The tags a component can replace.
    pub const OVERRIDABLE: [Self; 20] = [
        Self::A,
        Self::Blockquote,
        Self::Code,
        Self::H1,
        Self::H2,
        Self::H3,
        Self::H4,
        Self::H5,
        Self::H6,
        Self::Hr,
        Self::Img,
        Self::Li,
        Self::Ol,
        Self::P,
        Self::Pre,
        Self::Strong,
        Self::Table,
        Self::Td,
        Self::Th,
        Self::Ul,
    ];

    /// The tag of a heading of the given depth.
    ///
    /// `markdown-rs` never produces a depth outside `1..=6`; anything larger is
    /// treated as the deepest heading.
    #[must_use]
    pub const fn heading(depth: u8) -> Self {
        match depth {
            1 => Self::H1,
            2 => Self::H2,
            3 => Self::H3,
            4 => Self::H4,
            5 => Self::H5,
            _ => Self::H6,
        }
    }

    /// The tag name as written in HTML, which is also the override key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::Blockquote => "blockquote",
            Self::Br => "br",
            Self::Code => "code",
            Self::Del => "del",
            Self::Em => "em",
            Self::H1 => "h1",
            Self::H2 => "h2",
            Self::H3 => "h3",
            Self::H4 => "h4",
            Self::H5 => "h5",
            Self::H6 => "h6",
            Self::Hr => "hr",
            Self::Img => "img",
            Self::Input => "input",
            Self::Li => "li",
            Self::Ol => "ol",
            Self::P => "p",
            Self::Pre => "pre",
            Self::Span => "span",
            Self::Strong => "strong",
            Self::Sup => "sup",
            Self::Table => "table",
            Self::Tbody => "tbody",
            Self::Td => "td",
            Self::Th => "th",
            Self::Thead => "thead",
            Self::Tr => "tr",
            Self::Ul => "ul",
        }
    }

    /// Reports whether a registered component can replace this tag.
    #[must_use]
    pub fn is_overridable(self) -> bool {
        Self::OVERRIDABLE.contains(&self)
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The error of parsing a [`Tag`] from a name the walker never emits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownTag;

impl fmt::Display for UnknownTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not an HTML element the walker emits")
    }
}

impl Error for UnknownTag {}

impl FromStr for Tag {
    type Err = UnknownTag;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|tag| tag.as_str() == name)
            .ok_or(UnknownTag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tag_round_trips_through_its_name() {
        for tag in Tag::ALL {
            assert_eq!(tag.as_str().parse(), Ok(tag));
        }
    }

    #[test]
    fn unknown_names_are_rejected() {
        for name in ["div", "", "A", "h7"] {
            assert_eq!(name.parse::<Tag>(), Err(UnknownTag), "name: {name:?}");
        }
    }

    #[test]
    fn overridable_tags_are_a_subset_of_all() {
        for tag in Tag::OVERRIDABLE {
            assert!(Tag::ALL.contains(&tag), "{tag}");
        }
        for tag in [Tag::Em, Tag::Br, Tag::Del, Tag::Input, Tag::Span, Tag::Tr] {
            assert!(!tag.is_overridable(), "{tag}");
        }
    }

    #[test]
    fn headings_map_depth_to_tag() {
        let names: Vec<_> = (1..=6).map(|depth| Tag::heading(depth).as_str()).collect();
        assert_eq!(names, ["h1", "h2", "h3", "h4", "h5", "h6"]);
    }
}
