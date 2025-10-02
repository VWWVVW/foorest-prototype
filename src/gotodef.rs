use std::path::Path;

use tower_lsp::lsp_types::{Location, Position, Range, Url};

use crate::vault::{Vault, knot::KnotAble};

pub fn goto_definition(
    vault: &Vault,
    cursor_position: Position,
    path: &Path,
) -> Option<Vec<Location>> {
    let knot = vault.pick_knot_at(path, cursor_position)?;
    let knotables = vault.find_knotables_with(knot);
    Some(
        knotables
            .into_iter()
            .filter_map(|knotable| {
                Some(Location {
                    uri: Url::from_file_path(knotable.path()).unwrap(),
                    range: match knotable {
                        KnotAble::MyFile(..) => Range {
                            start: Position {
                                line: 0,
                                character: 0,
                            },
                            end: Position {
                                line: 0,
                                character: 0,
                            },
                        },
                        KnotAble::Anchor(..) => **(knotable.range()?),
                    },
                })
            })
            .collect(),
    )
}
