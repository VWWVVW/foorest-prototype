use std::path::PathBuf;

use itertools::Itertools;
use once_cell::sync::Lazy;
use pathdiff::diff_paths;
use regex::Regex;
use ropey::Rope;
use tower_lsp::lsp_types::{Documentation, MarkupContent, MarkupKind};

use crate::{
    completion::{
        MyCompletionContext,
        matcher::fuzzy_match,
        utils::{MyCompleter, MyCompletionItem},
    },
    config::Settings,
    vault::{
        Vault,
        knot::{KnotForm, KnotTarget, RegexTupleIdOnly, regex_matcher},
        knot_info::{KnotId, KnotInfo},
        wrappers::MyRange,
    },
};

static REGEX_COMPLETER_SQUARE_LINK: Lazy<Regex> =
    Lazy::new(|| Regex::new(&concat!(r"\[\[", r"(?<refid>[^\[\]]*)", r"\]\]")).unwrap());

#[derive(Debug)]
pub struct SquareLinkCompleter<'a> {
    vault: &'a Vault,
    text_exist: Vec<char>,
    files: &'a [PathBuf],
    line: usize,
    char_origin: u32,
    char_current: usize,
    line_length: usize,
    settings: &'a Settings,
}

impl<'a> MyCompleter<'a> for SquareLinkCompleter<'a> {
    fn root_dir(&self) -> &PathBuf {
        self.vault.root_dir()
    }

    fn line(&self) -> usize {
        self.line
    }

    fn char_origin(&self) -> u32 {
        self.char_origin
    }

    fn char_current(&self) -> usize {
        self.char_current
    }

    fn line_length(&self) -> usize {
        self.line_length
    }

    fn construct(
        context: &super::MyCompletionContext<'a>,
        line: usize,
        character: usize,
    ) -> Option<Self> {
        let MyCompletionContext {
            vault,
            opened_files,
            path,
            ..
        } = context;
        let line_chars = vault.select_line(path, line)?;
        let line_str = &line_chars.iter().collect::<String>();
        let Some((range, text_exist)) = regex_matcher(
            line_str,
            &REGEX_COMPLETER_SQUARE_LINK,
            |RegexTupleIdOnly { range, ref_id }| {
                Some((
                    MyRange::from(&Rope::from_str(line_str), range.range()),
                    ref_id?.as_str().chars().collect::<Vec<_>>(),
                ))
            },
        )
        .sorted()
        .find(|(range, _)| {
            (range.start.character as usize) < character
                && character < (range.end.character as usize)
        }) else {
            return None;
        };

        Some(Self {
            vault,
            text_exist,
            files: opened_files,
            line,
            char_origin: range.start.character,
            char_current: character,
            settings: context.settings,
            line_length: line_chars.len(),
        })
    }

    fn completions_all(&self) -> Vec<MyCompletionItem> {
        self.vault
            .get_knotables(None)
            .into_iter()
            .filter_map(|knotable| {
                Some(MyCompletionItem {
                    target: knotable.target(),
                    is_knot: true,
                    form: Some(KnotForm::FULL),
                    id: match knotable.id() {
                        KnotId::Str(str) => str.to_string(),
                        KnotId::Path(path) => {
                            let mut path = diff_paths(path, self.root_dir())?;
                            if path.extension().map(|ext| ext.to_str().unwrap_or(&""))
                                == Some(&self.settings.file_extension_default)
                            {
                                path.set_extension("");
                            }
                            path.to_str()?.to_string()
                        }
                    },

                    doc: Some(Documentation::MarkupContent(MarkupContent {
                        kind: MarkupKind::PlainText,
                        value: self.vault.preview_knotable(&knotable, self.settings),
                    })),
                    ..Default::default()
                })
            })
            .flat_map(
                move |mut item| match (item.target, self.settings.short_form_enabled) {
                    (KnotTarget::MYFILE, true) => vec![
                        {
                            let mut short_one = MyCompletionItem {
                                form: Some(KnotForm::SHORT),
                                ..item.clone()
                            };
                            short_one.update_label();
                            short_one
                        },
                        {
                            item.update_label();
                            item
                        },
                    ],
                    _ => vec![{
                        item.update_label();
                        item
                    }],
                },
            )
            .chain(vec![MyCompletionItem::anchor_with_time(KnotForm::FULL)])
            .collect::<Vec<_>>()
    }

    fn completions(&self) -> Vec<MyCompletionItem> {
        match *self.text_exist {
            [] => self.completions_all(),
            ref text @ [..] if !(text.contains(&']') || text.contains(&')')) => {
                let items = self.completions_all();
                fuzzy_match(&self.text_exist.iter().collect::<String>(), items)
                    .into_iter()
                    .map(|(item, rank)| MyCompletionItem {
                        rank: Some(rank.to_string()),
                        ..item
                    })
                    .collect::<Vec<_>>()
            }
            _ => vec![],
        }
    }

    // type FilterParams = String;
    // fn completion_filter_text(&self, params: Self::FilterParams) -> String {
    //     params
    // }
}
