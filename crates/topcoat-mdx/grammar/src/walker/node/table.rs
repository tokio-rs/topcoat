//! GFM tables.

use markdown::mdast::{AlignKind, Node as MdNode, Table, TableCell, TableRow};
use topcoat_view_grammar::{
    attributes::Attributes,
    view::{Node, Nodes},
};

use super::common::{or_override, plain};
use crate::walker::{Tag, WalkContext, helpers::attributes, walk_nodes};

/// Whether a row is the header row or a body row.
#[derive(Debug, Clone, Copy)]
enum RowKind {
    Header,
    Body,
}

impl RowKind {
    const fn cell_tag(self) -> Tag {
        match self {
            Self::Header => Tag::Th,
            Self::Body => Tag::Td,
        }
    }
}

/// The inline style for a column alignment, if it has one.
const fn align_style(align: AlignKind) -> Option<&'static str> {
    match align {
        AlignKind::Left => Some("text-align: left"),
        AlignKind::Right => Some("text-align: right"),
        AlignKind::Center => Some("text-align: center"),
        AlignKind::None => None,
    }
}

/// Walks a table: `<table><thead>...</thead><tbody>...</tbody></table>`.
///
/// The first row becomes the `<thead>` and the remaining rows the
/// `<tbody>`, which is omitted when there are no body rows.
pub(crate) fn walk_table(ctx: &WalkContext, table: &Table) -> Node {
    let mut rows = table.children.iter().filter_map(|node| match node {
        MdNode::TableRow(row) => Some(row),
        _ => None,
    });

    let mut sections = Vec::new();
    if let Some(head) = rows.next() {
        let tr = walk_row(ctx, head, RowKind::Header, &table.align);
        sections.push(plain(Tag::Thead, vec![tr]));
    }
    let body: Vec<Node> = rows
        .map(|row| walk_row(ctx, row, RowKind::Body, &table.align))
        .collect();
    if !body.is_empty() {
        sections.push(plain(Tag::Tbody, body));
    }

    or_override(
        ctx,
        Tag::Table,
        Attributes::default(),
        Nodes::from(sections),
    )
}

fn walk_row(ctx: &WalkContext, row: &TableRow, kind: RowKind, align: &[AlignKind]) -> Node {
    let cells = row
        .children
        .iter()
        .enumerate()
        .filter_map(|(column, node)| match node {
            MdNode::TableCell(cell) => Some(walk_cell(ctx, cell, kind, align.get(column))),
            _ => None,
        })
        .collect();
    plain(Tag::Tr, cells)
}

/// Walks a table cell: `<th>` or `<td>` with an optional alignment style.
fn walk_cell(
    ctx: &WalkContext,
    cell: &TableCell,
    kind: RowKind,
    align: Option<&AlignKind>,
) -> Node {
    let style = align.copied().and_then(align_style);
    let attributes = attributes(ctx, style.map(|style| ("style", style)));
    // Cell children are inline nodes (text, emphasis, ...), not `TableCell`s.
    let children = walk_nodes(ctx, &cell.children);
    or_override(ctx, kind.cell_tag(), attributes, children)
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;

    #[test]
    fn table_has_head_row_and_body_rows() {
        let nodes = walk("| A | B |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |");
        assert_eq!(nodes.len(), 1);
        let table = find(&nodes, Tag::Table).expect("table");
        let thead = find(table.children(), Tag::Thead).expect("thead");
        let head_row = find(thead.children(), Tag::Tr).expect("head row");
        assert_eq!(find_all(head_row.children(), Tag::Th).len(), 2);
        let tbody = find(table.children(), Tag::Tbody).expect("tbody");
        let body_rows = find_all(tbody.children(), Tag::Tr);
        assert_eq!(body_rows.len(), 2);
        assert_eq!(find_all(body_rows[0].children(), Tag::Td).len(), 2);
    }

    #[test]
    fn table_without_body_rows_has_no_tbody() {
        let nodes = walk("| A |\n|---|");
        let table = find(&nodes, Tag::Table).expect("table");
        assert!(find(table.children(), Tag::Thead).is_some());
        assert!(find(table.children(), Tag::Tbody).is_none());
    }

    #[test]
    fn column_alignment_becomes_text_align_style() {
        let nodes = walk("| L | C | R | N |\n|:--|:-:|--:|---|\n| 1 | 2 | 3 | 4 |");
        let table = find(&nodes, Tag::Table).expect("table");
        let thead = find(table.children(), Tag::Thead).expect("thead");
        let row = find(thead.children(), Tag::Tr).expect("row");
        let styles: Vec<_> = find_all(row.children(), Tag::Th)
            .into_iter()
            .map(|th| attr(th, "style"))
            .collect();
        assert_eq!(
            styles,
            [
                Some("text-align: left".to_owned()),
                Some("text-align: center".to_owned()),
                Some("text-align: right".to_owned()),
                None,
            ]
        );
    }

    #[test]
    fn body_cells_carry_column_alignment() {
        let nodes = walk("| A |\n|--:|\n| 1 |");
        let table = find(&nodes, Tag::Table).expect("table");
        let tbody = find(table.children(), Tag::Tbody).expect("tbody");
        let row = find(tbody.children(), Tag::Tr).expect("row");
        let td = find(row.children(), Tag::Td).expect("td");
        assert_eq!(attr(td, "style").as_deref(), Some("text-align: right"));
    }
}
