use std::path::{Path, PathBuf};

use tower_lsp::lsp_types::{CompletionList, CompletionParams, CompletionResponse};

use crate::{
    completion::{
        round_link_completer::RoundLinkCompleter,
        square_link_completer::SquareLinkCompleter,
        utils::{MyCompletionContext, run_completer},
    },
    config::Settings,
    vault::Vault,
};

mod matcher;
mod round_link_completer;
mod square_link_completer;
mod utils;

pub fn get_completions(
    vault: &Vault,
    inital_completion_files: &[PathBuf],
    params: &CompletionParams,
    path: &Path,
    settings: &Settings,
) -> Option<CompletionResponse> {
    let context = MyCompletionContext {
        vault,
        opened_files: inital_completion_files,
        path,
        settings,
    };
    let pos = params.text_document_position.position;

    let completion_items = run_completer::<SquareLinkCompleter>(&context, pos.line, pos.character)
        .into_iter()
        .chain(run_completer::<RoundLinkCompleter>(
            &context,
            pos.line,
            pos.character,
        ))
        .take(19)
        .collect::<Vec<_>>();

    if completion_items.len() == 0 {
        return None;
    }

    Some(CompletionResponse::List(CompletionList {
        is_incomplete: true,
        items: completion_items,
    }))
}
