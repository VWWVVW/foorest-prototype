use std::{
    ops::{Deref, DerefMut},
    path::{Path, PathBuf},
};

use rayon::iter::Either;
use tower_lsp::lsp_types::{
    DocumentChangeOperation, OneOf, OptionalVersionedTextDocumentIdentifier, RenameFile,
    RenameParams, TextDocumentEdit, TextEdit, Url, WorkspaceEdit,
};

use crate::vault::{
    Vault,
    knot::{KnotAble, KnotForm, KnotTarget},
    knot_info::KnotInfo,
    wrappers::MyRange,
};

pub fn rename(vault: &Vault, params: &RenameParams, path: &Path) -> Option<WorkspaceEdit> {
    let to_rename = vault
        .find_related_at(path, params.text_document_position.position)
        .and_then(|(target, knotables, knots)| {
            Some(
                match target {
                    KnotTarget::MYFILE => {
                        Either::Left(knotables.iter().filter_map(|knotable| match knotable {
                            KnotAble::MyFile(file) => Some(RnOp::File {
                                old_path: &file.path,
                                new_path: file.path.with_file_name(params.new_name.clone()),
                            }),
                            KnotAble::Anchor(..) => None,
                        }))
                    }
                    KnotTarget::ANCHOR => {
                        Either::Right(knotables.iter().filter_map(|knotable| match knotable {
                            KnotAble::MyFile(..) => None,
                            KnotAble::Anchor(path, anchor) => {
                                let mut range = anchor.text_data.range.clone();
                                range.start.character += match anchor.form().unwrap() {
                                    KnotForm::FULL => r"[[j|".chars().count() as u32,
                                    KnotForm::SHORT => r"((:".chars().count() as u32,
                                };
                                range.end.character -= 2;
                                Some(RnOp::Text {
                                    path,
                                    range,
                                    new_name: &params.new_name,
                                })
                            }
                        }))
                    }
                }
                .chain(knots.into_iter().map(|(path, knot)| {
                    let mut range = knot.data().range.clone();
                    range.start.character += match knot.form().unwrap() {
                        KnotForm::FULL => 4,
                        KnotForm::SHORT => 2,
                    };
                    range.end.character -= 2;
                    RnOp::Text {
                        path,
                        range,
                        new_name: &params.new_name,
                    }
                }))
                .collect::<Vec<_>>(),
            )
        });

    let mut operations = RenameOperations(to_rename?);
    operations.sort();
    Some(WorkspaceEdit {
        document_changes: Some(tower_lsp::lsp_types::DocumentChanges::Operations(
            operations.to_document_changes()?,
        )),
        ..Default::default()
    })
}

#[derive(Debug)]
enum RnOp<'a> {
    Text {
        path: &'a Path,
        range: MyRange,
        new_name: &'a str,
    },
    File {
        old_path: &'a Path,
        new_path: PathBuf,
    },
}

#[derive(Debug)]
struct RenameOperations<'a>(Vec<RnOp<'a>>);

impl<'a> Deref for RenameOperations<'a> {
    type Target = Vec<RnOp<'a>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> DerefMut for RenameOperations<'a> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<'a> RenameOperations<'a> {
    pub fn sort(&mut self) {
        self.sort_by(|x, y| match (x, y) {
            (
                RnOp::Text {
                    path: path_x,
                    range: range_x,
                    new_name: name_x,
                },
                RnOp::Text {
                    path: path_y,
                    range: range_y,
                    new_name: name_y,
                },
            ) => {
                let result = name_x.cmp(name_y);
                if result != std::cmp::Ordering::Equal {
                    return result;
                }
                let result = path_x.cmp(path_y);
                if result != std::cmp::Ordering::Equal {
                    return result;
                }
                range_y.cmp(range_x)
            }
            (RnOp::Text { .. }, RnOp::File { .. }) => std::cmp::Ordering::Less,
            (RnOp::File { .. }, RnOp::Text { .. }) => std::cmp::Ordering::Greater,
            (
                RnOp::File {
                    old_path: old_x,
                    new_path: new_x,
                },
                RnOp::File {
                    old_path: old_y,
                    new_path: new_y,
                },
            ) => {
                let result = old_x.cmp(old_y);
                if result != std::cmp::Ordering::Equal {
                    return result;
                }
                new_x.cmp(new_y)
            }
        });
    }

    pub fn to_document_changes(&self) -> Option<Vec<DocumentChangeOperation>> {
        let mut operations: Vec<DocumentChangeOperation> = Vec::new();
        for rn_op in &**self {
            operations.push(match rn_op {
                RnOp::Text {
                    path,
                    range,
                    new_name,
                } => DocumentChangeOperation::Edit(TextDocumentEdit {
                    text_document: OptionalVersionedTextDocumentIdentifier {
                        uri: Url::from_file_path(path).ok()?,
                        version: None,
                    },
                    edits: vec![OneOf::Left(TextEdit {
                        range: **range,
                        new_text: new_name.to_string(),
                    })],
                }),
                RnOp::File { old_path, new_path } => DocumentChangeOperation::Op(
                    tower_lsp::lsp_types::ResourceOp::Rename(RenameFile {
                        old_uri: Url::from_file_path(old_path).ok()?,
                        new_uri: Url::from_file_path(new_path).ok()?,
                        options: None,
                        annotation_id: None,
                    }),
                ),
            });
        }
        Some(operations)
    }
}
