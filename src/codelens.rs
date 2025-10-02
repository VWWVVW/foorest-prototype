use std::{ops::Deref, path::Path};

use serde::Serialize;
use tower_lsp::lsp_types::{CodeLens, CodeLensParams, Command, Location, Position, Url};

use crate::vault::{Vault, knot::KnotAble};

pub fn code_lens(vault: &Vault, path: &Path, _params: &CodeLensParams) -> Option<Vec<CodeLens>> {
    let lens = vault
        .get_knotables(Some(path))
        .into_iter()
        .filter_map(|knotable| {
            let knots = vault.find_knots_with(&knotable).unwrap_or(vec![]);

            let title = match (&knotable, knots.len()) {
                (KnotAble::MyFile(..), n @ (0 | 1)) => format!("{} ref to file", n),
                (KnotAble::MyFile(..), n) => format!("{} refs to file", n),
                (_, n @ (0 | 1)) => format!("{} ref", n),
                (_, n) => format!("{} refs", n),
            };

            let locations = knots
                .into_iter()
                .filter_map(|(path, knot)| {
                    Some(Location {
                        uri: Url::from_file_path(path).ok()?,
                        range: *knot.data().range,
                    })
                })
                .collect::<Vec<_>>();

            let range =
                knotable
                    .range()
                    .map(|x| *x.deref())
                    .unwrap_or(tower_lsp::lsp_types::Range {
                        start: Position {
                            line: 0,
                            character: 0,
                        },
                        end: Position {
                            line: 0,
                            character: 0,
                        },
                    });

            Some(CodeLens {
                range,
                command: Some(Command {
                    title,
                    command: "foorest.findReferences".into(), // Note: Not a stable cmd name.
                    arguments: Some(vec![
                        serde_json::to_value(FoundKnotsData {
                            uri: Url::from_file_path(path).ok()?,
                            position: range.start,
                            locations,
                        })
                        .ok()?,
                    ]),
                }),
                data: None,
            })
        })
        .collect::<Vec<_>>();

    Some(lens)
}

#[derive(Serialize)]
struct FoundKnotsData {
    uri: Url,
    position: Position,
    locations: Vec<Location>,
}
