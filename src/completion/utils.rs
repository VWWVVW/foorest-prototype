use std::path::{Path, PathBuf};

use tower_lsp::lsp_types::{
    CompletionItem, CompletionItemKind, CompletionTextEdit, Documentation, Position, TextEdit,
};

use crate::{
    completion::matcher::Matchable,
    config::Settings,
    vault::{
        Vault,
        knot::{KnotForm, KnotTarget},
    },
};

pub fn run_completer<'a, C: MyCompleter<'a>>(
    context: &MyCompletionContext<'a>,
    line: u32,
    character: u32,
) -> Vec<CompletionItem> {
    C::construct(context, line as usize, character as usize).map_or(vec![], |completer| {
        completer
            .completions()
            .iter()
            .filter_map(|item| Some(completer.converter(item)?))
            .collect::<Vec<_>>()
    })
}

pub struct MyCompletionContext<'a> {
    pub vault: &'a Vault,
    pub opened_files: &'a [PathBuf],
    pub path: &'a Path,
    pub settings: &'a Settings,
}

pub trait MyCompleter<'a>: Sized {
    fn root_dir(&self) -> &PathBuf;
    fn line(&self) -> usize;
    fn char_origin(&self) -> u32;
    fn char_current(&self) -> usize;
    fn line_length(&self) -> usize;
    fn construct(context: &MyCompletionContext<'a>, line: usize, character: usize) -> Option<Self>;
    fn completions_all(&self) -> Vec<MyCompletionItem>;
    fn completions(&self) -> Vec<MyCompletionItem>;

    fn converter(&self, completion: &MyCompletionItem) -> Option<CompletionItem> {
        let text_full = completion.to_string_for_cmp()?;
        let label = if 2 <= text_full.len() - 2 {
            utf8_slice::slice(&text_full, 2, text_full.len() - 2).to_string()
        } else {
            return None;
        };
        let new_text = if 2 <= text_full.len() {
            utf8_slice::slice(&text_full, 2, text_full.len()).to_string()
        } else {
            return None;
        };
        Some(CompletionItem {
            label: label.clone(),
            label_details: None,
            kind: Some(match completion.target {
                KnotTarget::ANCHOR => CompletionItemKind::REFERENCE,
                KnotTarget::MYFILE => CompletionItemKind::FILE,
            }),
            documentation: completion.doc.clone(),
            // filter_text: Some(self.completion_filter_text(label)),
            filter_text: Some(label),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                range: tower_lsp::lsp_types::Range {
                    start: Position {
                        line: self.line().try_into().unwrap_or(0),
                        character: self.char_origin() + 2,
                    },
                    end: Position {
                        line: self.line().try_into().unwrap_or(0),
                        character: (self.char_current() + 2)
                            .min(self.line_length())
                            .try_into()
                            .unwrap_or(0),
                    },
                },
                new_text,
            })),
            sort_text: completion.rank.clone(),
            ..Default::default()
        })
    }

    // type FilterParams;
    // fn completion_filter_text(&self, params: Self::FilterParams) -> String;
}

type KnotIdForCmp = String;

// Struct form of `enum KnotInfo`
#[derive(Debug, Clone)]
pub struct MyCompletionItem {
    pub target: KnotTarget,
    pub is_knot: bool,
    pub form: Option<KnotForm>,
    // pub data: Option<KnotTextData>,
    pub id: KnotIdForCmp,
    // Note: Only members below should and could use `..Default::default()` to fill.
    pub label: String,
    pub rank: Option<String>,
    pub doc: Option<Documentation>,
}

impl Default for MyCompletionItem {
    fn default() -> Self {
        Self {
            target: KnotTarget::ANCHOR,
            is_knot: Default::default(),
            form: Default::default(),
            id: Default::default(),
            label: Default::default(),
            rank: None,
            doc: None,
        }
    }
}

impl<'a> Matchable for MyCompletionItem {
    fn str_for_match(&self) -> &str {
        &self.label
    }
}

impl MyCompletionItem {
    pub fn update_label(&mut self) {
        self.label = self.to_string_for_cmp().unwrap_or("".to_string());
        if 2 <= self.label.len() - 2 {
            self.label = utf8_slice::slice(&self.label, 2, self.label.len() - 2).to_string()
        } else {
            self.label = "".to_string();
        }
    }

    pub fn to_string_for_cmp(&self) -> Option<String> {
        match &self {
            MyCompletionItem { form: None, .. } => None,
            MyCompletionItem {
                target: KnotTarget::MYFILE,
                is_knot: false,
                ..
            } => None,
            MyCompletionItem {
                form: Some(KnotForm::SHORT),
                target: KnotTarget::MYFILE,
                is_knot: true,
                id,
                ..
            } => Some(r"[[".to_string() + &id + r"]]"),
            MyCompletionItem {
                form: Some(KnotForm::SHORT),
                target: KnotTarget::ANCHOR,
                is_knot,
                id,
                ..
            } => Some(
                r"((".to_string()
                    + match is_knot {
                        true => "",
                        false => ":",
                    }
                    + &id
                    + r"))",
            ),
            MyCompletionItem {
                form: Some(KnotForm::FULL),
                target,
                is_knot,
                id,
                ..
            } => Some(
                r"[[".to_string()
                    + match (target, is_knot) {
                        (KnotTarget::ANCHOR, false) => r"j|",
                        (KnotTarget::ANCHOR, true) => r"d|",
                        (KnotTarget::MYFILE, true) => r"f|",
                        (KnotTarget::MYFILE, false) => r"", // This case's not gonna match
                    }
                    + id
                    + r"]]",
            ),
        }
    }

    pub fn anchor_with_time(form: KnotForm) -> Self {
        let mut result = MyCompletionItem {
            target: KnotTarget::ANCHOR,
            is_knot: false,
            form: Some(KnotForm::FULL),
            id: chrono::Local::now().format("%Y%m%d%H%M").to_string(),
            ..Default::default()
        };
        match form {
            KnotForm::FULL => {
                result.update_label();
                result
            }
            KnotForm::SHORT => {
                result.form = Some(KnotForm::SHORT);
                result.update_label();
                result
            }
        }
    }
}
