use std::path::Path;

use tower_lsp::lsp_types::{Location, Position, Url};

use crate::vault::Vault;

pub fn references(vault: &Vault, cursor_position: Position, path: &Path) -> Option<Vec<Location>> {
    let related_ones = vault.find_related_at(path, cursor_position)?;

    let knotables = related_ones.1.into_iter().filter_map(|knotable| {
        let range = **(knotable.range()?);
        Url::from_file_path(knotable.path())
            .map(|uri| Location { uri, range })
            .ok()
    });

    let knots = related_ones.2.into_iter().filter_map(|(path, knot)| {
        Url::from_file_path(path)
            .map(|uri| Location {
                uri,
                range: *(knot.data().range),
            })
            .ok()
    });

    Some(knotables.chain(knots).collect::<Vec<_>>())
}
