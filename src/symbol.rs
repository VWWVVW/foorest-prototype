use std::path::Path;

use tower_lsp::lsp_types::{
    DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse, SymbolKind,
};

use crate::vault::{Vault, knot_info::KnotInfo, wrappers::MyRange};

pub fn document_symbol(
    vault: &Vault,
    _params: &DocumentSymbolParams,
    path: &Path,
) -> Option<DocumentSymbolResponse> {
    let binding = vec![];
    let anchors = vault.get_anchors(path).unwrap_or(&binding);
    let knots = vault.get_knots(Some(path)).unwrap_or(vec![]);
    let tree = anchors
        .iter()
        .map(|anchor| MyNode::from(anchor))
        .chain(knots.into_iter().map(|(_, knot)| MyNode::from(knot)));
    Some(DocumentSymbolResponse::Nested(map_to_lsp_tree(tree)))
}

struct MyNode {
    name: String,
    kind: SymbolKind,
    range: MyRange,
    children: Option<Vec<Self>>,
}

impl MyNode {
    pub fn from(knot: &impl KnotInfo) -> Self {
        Self {
            name: knot.id().to_string(),
            kind: match knot.is_knot() {
                true => SymbolKind::VARIABLE,
                false => SymbolKind::ENUM,
            },
            range: knot.data().map(|data| data.range).unwrap_or_default(),
            children: None,
        }
    }
}

fn map_to_lsp_tree(tree: impl Iterator<Item = MyNode>) -> Vec<DocumentSymbol> {
    tree.map(|node| DocumentSymbol {
        name: node.name,
        detail: None,
        kind: node.kind,
        tags: None,
        range: *node.range,
        selection_range: *node.range,
        children: node
            .children
            .map(|nodes| map_to_lsp_tree(nodes.into_iter())),
        deprecated: None,
    })
    .collect::<Vec<_>>()
}
