use std::path::Path;

use tower_lsp::lsp_types::{Hover, HoverContents, HoverParams};

use crate::{config::Settings, ui::preview_knot, vault::Vault};

pub fn hover(
    vault: &Vault,
    params: &HoverParams,
    path: &Path,
    settings: &Settings,
) -> Option<Hover> {
    vault
        .pick_knot_at(path, params.text_document_position_params.position)
        .map(|knot| Hover {
            contents: HoverContents::Array(preview_knot(vault, knot, settings)),
            range: None,
        })
}
