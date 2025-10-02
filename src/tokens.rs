use std::path::Path;

use itertools::Itertools;
use tower_lsp::lsp_types::{SemanticToken, SemanticTokensParams, SemanticTokensResult};

use crate::{
    config::Settings,
    vault::{Vault, knot::KnotAble},
};

pub fn semantic_tokens_full(
    vault: &Vault,
    path: &Path,
    _params: SemanticTokensParams,
    settings: &Settings,
) -> Option<SemanticTokensResult> {
    if !settings.semantic_tokens {
        return None;
    }

    let knotables =
        vault
            .get_knotables(Some(path))
            .into_iter()
            .filter_map(|knotable| match knotable {
                KnotAble::Anchor(_, anchor) => {
                    let range = anchor.text_data.range;
                    Some((
                        range,
                        SemanticToken {
                            delta_line: 0,
                            delta_start: 0,
                            length: range.end.character - range.start.character,
                            token_type: 0,
                            token_modifiers_bitset: 0,
                        },
                    ))
                }
                KnotAble::MyFile(..) => None,
            });

    let knots = vault
        .get_knots(Some(path))
        .unwrap_or(vec![])
        .into_iter()
        .map(|(_, knot)| {
            let range = knot.data().range;
            (
                range,
                SemanticToken {
                    delta_line: 0,
                    delta_start: 0,
                    length: range.end.character - range.start.character,
                    token_type: 1,
                    token_modifiers_bitset: 0,
                },
            )
        });

    // In (range: MyRange, token: SemanticToken), range is absolute, now caculate the delta one in token.
    let mut tokens = knots
        .chain(knotables)
        .sorted_by_key(|(range, _)| (range.start.line, range.start.character))
        .collect::<Vec<_>>();
    let mut tokens_iter = tokens.iter_mut();
    if let Some((range, token)) = tokens_iter.next() {
        let mut prev_start = range.start;
        token.delta_line = prev_start.line;
        token.delta_start = prev_start.character;
        while let Some((range, token)) = tokens_iter.next() {
            token.delta_line = range.start.line - prev_start.line;
            token.delta_start = if range.start.line == prev_start.line {
                range.start.character - prev_start.character
            } else {
                range.start.character
            };
            prev_start = range.start;
        }
    }

    Some(SemanticTokensResult::Tokens(
        tower_lsp::lsp_types::SemanticTokens {
            result_id: None,
            data: tokens.into_iter().map(|(_, token)| token).collect(),
        },
    ))
}
