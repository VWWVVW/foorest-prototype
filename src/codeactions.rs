use std::path::Path;

use pathdiff::diff_paths;
use tower_lsp::lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, CreateFile,
    DocumentChangeOperation, DocumentChanges, OneOf, OptionalVersionedTextDocumentIdentifier,
    Range, ResourceOp, TextDocumentEdit, TextEdit, Url, WorkspaceEdit,
};

use crate::{
    config::Settings,
    vault::{
        Vault,
        knot::{KnotForm, KnotTarget},
        knot_info::KnotInfo,
    },
};

pub fn code_actions(
    vault: &Vault,
    params: &CodeActionParams,
    path: &Path,
    settings: &Settings,
) -> Option<Vec<CodeActionOrCommand>> {
    let mut codeactions = vec![];

    codeactions.append(
        &mut code_actions_for_knot_resolve(vault, path, &params.range, settings).unwrap_or(vec![]),
    );
    codeactions.append(
        &mut code_actions_for_knot_reform(vault, path, &params.range, settings).unwrap_or(vec![]),
    );
    codeactions.append(
        &mut code_actions_for_knotable_reform(vault, path, &params.range, settings)
            .unwrap_or(vec![]),
    );

    Some(codeactions)
}

fn code_actions_for_knot_resolve(
    vault: &Vault,
    path: &Path,
    cursor_range: &Range,
    settings: &Settings,
) -> Option<Vec<CodeActionOrCommand>> {
    let mut codeactions = vec![];

    let knots = vault.get_knots_classified_by_resolved(Some(path))?;
    let Some(knot) = knots
        .into_iter()
        .find(|knot| range_less(cursor_range, &(knot.data().range)))
    else {
        return None;
    };

    if knot.is_right() {
        match knot.target() {
            KnotTarget::MYFILE => {
                let mut path_new = vault.root_dir().clone();
                path_new.push(knot.id().to_string());
                match path_new.extension() {
                    Some(_) => {}
                    None => {
                        path_new.set_extension(settings.file_extension_default.clone());
                    }
                }
                let uri = Url::from_file_path(&path_new).ok()?;
                codeactions.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: format!(
                        "Create File: {:?}",
                        diff_paths(&path_new, vault.root_dir())?
                    ),
                    kind: Some(CodeActionKind::QUICKFIX),
                    edit: Some(WorkspaceEdit {
                        document_changes: Some(DocumentChanges::Operations(vec![
                            DocumentChangeOperation::Op(ResourceOp::Create(CreateFile {
                                uri,
                                options: None,
                                annotation_id: None,
                            })),
                        ])),
                        ..Default::default()
                    }),
                    ..Default::default()
                }))
            }
            KnotTarget::ANCHOR => {}
        }
    }

    Some(codeactions)
}

fn code_actions_for_knot_reform(
    vault: &Vault,
    path: &Path,
    cursor_range: &Range,
    settings: &Settings,
) -> Option<Vec<CodeActionOrCommand>> {
    let mut codeactions = vec![];

    let knots = vault.get_knots(Some(path))?;
    let Some((_, knot)) = knots
        .into_iter()
        .find(|(_, knot)| range_less(cursor_range, &(knot.data().range)))
    else {
        return None;
    };

    match knot.form() {
        Some(KnotForm::FULL) => codeactions.push(CodeActionOrCommand::CodeAction(CodeAction {
            title: format!("Switch to SHORT form"),
            kind: Some(CodeActionKind::REFACTOR_REWRITE),
            edit: get_workspace_edit(
                path,
                *knot.data().range,
                match knot.target() {
                    KnotTarget::ANCHOR => format!("(({}))", knot.id()),
                    KnotTarget::MYFILE => format!("[[{}]]", knot.id()),
                },
            ),
            ..Default::default()
        })),
        Some(KnotForm::SHORT) => codeactions.push(CodeActionOrCommand::CodeAction(CodeAction {
            title: format!("Switch to FULL form"),
            kind: Some(CodeActionKind::REFACTOR_REWRITE),
            edit: get_workspace_edit(
                path,
                *knot.data().range,
                match knot.target() {
                    KnotTarget::ANCHOR => format!("[[d|{}]]", knot.id()),
                    KnotTarget::MYFILE => format!("[[f|{}]]", knot.id()),
                },
            ),
            ..Default::default()
        })),
        None => return None,
    }

    Some(codeactions)
}

fn code_actions_for_knotable_reform(
    vault: &Vault,
    path: &Path,
    cursor_range: &Range,
    settings: &Settings,
) -> Option<Vec<CodeActionOrCommand>> {
    let mut codeactions = vec![];

    let knotables = vault.get_knotables(Some(path));
    let Some(knotable) = knotables.into_iter().find(|knotable| {
        knotable
            .range()
            .map(|range| range_less(cursor_range, range))
            .unwrap_or(false)
    }) else {
        return None;
    };

    match knotable.form() {
        Some(KnotForm::FULL) => codeactions.push(CodeActionOrCommand::CodeAction(CodeAction {
            title: format!("Switch to SHORT form"),
            kind: Some(CodeActionKind::REFACTOR_REWRITE),
            edit: get_workspace_edit(
                path,
                match knotable.data() {
                    Some(data) => *(data.range),
                    None => return None,
                },
                match knotable.target() {
                    KnotTarget::ANCHOR => format!("((:{}))", knotable.id()),
                    KnotTarget::MYFILE => return None,
                },
            ),
            ..Default::default()
        })),
        Some(KnotForm::SHORT) => codeactions.push(CodeActionOrCommand::CodeAction(CodeAction {
            title: format!("Switch to FULL form"),
            kind: Some(CodeActionKind::REFACTOR_REWRITE),
            edit: get_workspace_edit(
                path,
                match knotable.data() {
                    Some(data) => *(data.range),
                    None => return None,
                },
                match knotable.target() {
                    KnotTarget::ANCHOR => format!("[[j|{}]]", knotable.id()),
                    KnotTarget::MYFILE => return None,
                },
            ),
            ..Default::default()
        })),
        None => return None,
    }

    Some(codeactions)
}

fn range_less(range1: &Range, range2: &Range) -> bool {
    range2.start.line <= range1.start.line
        && range1.end.line <= range2.end.line
        && range2.start.character <= range1.start.character
        && range1.end.character <= range2.end.character
}

fn get_text_edit(path: &Path, range: Range, new_text: String) -> Option<DocumentChangeOperation> {
    Some(DocumentChangeOperation::Edit(TextDocumentEdit {
        text_document: OptionalVersionedTextDocumentIdentifier {
            uri: Url::from_file_path(path).ok()?,
            version: None,
        },
        edits: vec![OneOf::Left(TextEdit { range, new_text })],
    }))
}

fn get_workspace_edit(path: &Path, range: Range, new_text: String) -> Option<WorkspaceEdit> {
    Some(WorkspaceEdit {
        document_changes: Some(DocumentChanges::Operations(vec![get_text_edit(
            path, range, new_text,
        )?])),
        ..Default::default()
    })
}
