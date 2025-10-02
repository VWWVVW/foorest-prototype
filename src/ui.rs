use std::path::Path;

use itertools::Itertools;
use tower_lsp::lsp_types::MarkedString;

use crate::{
    config::Settings,
    vault::{
        Vault,
        knot::{Knot, KnotAble},
        wrappers::MyRange,
    },
};

impl Vault {
    fn preview(&self, path: &Path, range: (usize, usize)) -> String {
        (range.0..=range.1)
            .filter_map(|line| self.select_line(path, line))
            .map(String::from_iter)
            .join("")
    }

    pub fn preview_knotable(&self, knotable: &KnotAble, settings: &Settings) -> String {
        match knotable {
            KnotAble::MyFile(_) => self.preview(
                knotable.path(),
                (
                    settings.preview_file_from as usize,
                    settings.preview_file_to as usize,
                ),
            ),

            KnotAble::Anchor(_, _) => {
                let range = *(knotable.range().unwrap_or(&MyRange::default()));
                let range = (
                    TryInto::<isize>::try_into(range.start.line).unwrap_or(0)
                        + TryInto::<isize>::try_into(settings.preview_knotable_from).unwrap_or(0),
                    TryInto::<isize>::try_into(range.end.line).unwrap_or(0)
                        + TryInto::<isize>::try_into(settings.preview_knotable_to).unwrap_or(0),
                );
                let range = (
                    range.0.try_into().unwrap_or(0),
                    range.1.try_into().unwrap_or(0),
                );
                self.preview(knotable.path(), range)
            }
        }
    }
}

pub fn preview_knot(vault: &Vault, knot: &Knot, settings: &Settings) -> Vec<MarkedString> {
    vault
        .find_knotables_with(knot)
        .into_iter()
        .map(|knotable| MarkedString::String(vault.preview_knotable(&knotable, settings)))
        .collect::<Vec<_>>()
}
