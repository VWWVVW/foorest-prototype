use std::path::{Path, PathBuf};

use itertools::Either;
use tower_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, Url};

use crate::{
    config::Settings,
    vault::{Vault, knot::Knot, knot_info::knot_matches},
};

impl Vault {
    pub fn get_knots_classified_by_resolved<'a>(
        &'a self,
        path: Option<&'a Path>,
    ) -> Option<Vec<Either<&'a Knot, &'a Knot>>> {
        let knotables = self.get_knotables(None);
        Some(
            self.get_knots(path)?
                .into_iter()
                .map(|(_, knot)| {
                    match knotables
                        .iter()
                        .find(|knotable| knot_matches(*knotable, knot, &self.root_dir()))
                    {
                        Some(_) => Either::Left(knot),
                        None => Either::Right(knot),
                    }
                })
                .collect::<Vec<_>>(),
        )
    }
}

pub fn diagnostics(
    vault: &Vault,
    _settings: &Settings,
    (path, _): (&PathBuf, &Url),
) -> Option<Vec<Diagnostic>> {
    let diags = vault
        .get_knots_classified_by_resolved(Some(path))?
        .iter()
        .filter_map(|knot| match knot {
            Either::Left(_) => None,
            Either::Right(knot) => Some(Diagnostic {
                range: *(knot.data().range),
                message: "Unresolved".to_string(),
                source: Some("Foorest LS".to_string()),
                severity: Some(DiagnosticSeverity::INFORMATION),
                ..Default::default()
            }),
        })
        .collect::<Vec<_>>();
    Some(diags)
}
