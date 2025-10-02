use std::path::Path;

use tower_lsp::lsp_types::{InlayHint, InlayHintKind, InlayHintLabel, Position};

use crate::vault::{Vault, knot::KnotTarget, knot_info::KnotInfo};

pub fn inlay_hints(vault: &Vault, path: &Path) -> Option<Vec<InlayHint>> {
    let hints = vault
        .get_knots(Some(path))
        .unwrap_or(vec![])
        .into_iter()
        .flat_map(|(_, knot)| {
            let range = knot.data().range;
            std::iter::once(InlayHint {
                position: Position {
                    line: range.start.line,
                    character: range.start.character + 2,
                },
                label: InlayHintLabel::String(
                    match knot.target() {
                        KnotTarget::ANCHOR => "Anchor",
                        KnotTarget::MYFILE => "File",
                    }
                    .to_string(),
                ),
                kind: Some(InlayHintKind::TYPE),
                data: None,
                tooltip: None,
                text_edits: None,
                padding_left: None,
                padding_right: None,
            })
            .chain(std::iter::once(InlayHint {
                position: Position {
                    line: range.end.line,
                    character: if range.end.character >= 2 {
                        range.end.character - 2
                    } else {
                        0
                    },
                },
                label: InlayHintLabel::String(
                    (vault.find_knotables_with(knot).len()
                        + vault
                            .find_knots_with(knot)
                            .map(|knots| knots.len())
                            .unwrap_or(0))
                    .to_string(),
                ),
                kind: Some(InlayHintKind::TYPE),
                data: None,
                tooltip: None,
                text_edits: None,
                padding_left: None,
                padding_right: None,
            }))
        });

    Some(hints.collect::<Vec<_>>())
}
