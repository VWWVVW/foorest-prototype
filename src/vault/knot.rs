use std::path::{Path, PathBuf};

use once_cell::sync::Lazy;
use rayon::iter::Either;
use regex::{Captures, Match, Regex};
use ropey::Rope;

use crate::{
    config::Settings,
    vault::{MyFile, wrappers::MyRange},
};

static REGEX_FULL_ANCHOR: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&concat!(
        r"\[\[",
        r"j",
        r"\|",
        r"(?<refid>[^\[\]\|]+)",
        r"\]\]",
    ))
    .unwrap()
});

static REGEX_FULL_KNOT_TOMYFILE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&concat!(
        r"\[\[",
        r"f",
        r"\|",
        r"(?<refid>[^\[\]\|]+)",
        r"\]\]",
    ))
    .unwrap()
});

static REGEX_FULL_KNOT_TOANCHOR: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&concat!(
        r"\[\[",
        r"d",
        r"\|",
        r"(?<refid>[^\[\]\|]+)",
        r"\]\]",
    ))
    .unwrap()
});

static REGEX_SHORT_ANCHOR: Lazy<Regex> =
    Lazy::new(|| Regex::new(&concat!(r"\(\(", r":", r"(?<refid>[^\(\)\|:]+)", r"\)\)",)).unwrap());

static REGEX_SHORT_KNOT_TOMYFILE: Lazy<Regex> =
    Lazy::new(|| Regex::new(&concat!(r"\[\[", r"(?<refid>[^\[\]\|:]+)", r"\]\]",)).unwrap());

static REGEX_SHORT_KNOT_TOANCHOR: Lazy<Regex> =
    Lazy::new(|| Regex::new(&concat!(r"\(\(", r"(?<refid>[^\(\)\|:]+)", r"\)\)",)).unwrap());

pub struct RegexTupleIdOnly<'a> {
    pub range: Match<'a>,
    pub ref_id: Option<Match<'a>>,
}

impl RegexTupleIdOnly<'_> {
    fn new(capture: Captures) -> Option<RegexTupleIdOnly> {
        match (capture.get(0), capture.name("refid")) {
            (Some(range), ref_id) => Some(RegexTupleIdOnly { range, ref_id }),
            _ => None,
        }
    }
}

pub fn regex_matcher<B, F: FnMut(RegexTupleIdOnly) -> Option<B>>(
    text: &str,
    regex: &Lazy<Regex>,
    filter: F,
) -> impl Iterator<Item = B> {
    regex
        .captures_iter(text)
        .flat_map(RegexTupleIdOnly::new)
        .filter_map(filter)
}

fn anchor_mapper(text: &str, regex_tuple: RegexTupleIdOnly, form: KnotForm) -> Option<Anchor> {
    let RegexTupleIdOnly { range, ref_id } = regex_tuple;
    Some(Anchor {
        form,
        text_data: KnotTextData {
            text: ref_id?.as_str().to_string(),
            range: MyRange::from(&Rope::from_str(text), range.range()),
        },
    })
}

fn knot_mapper(
    text: &str,
    regex_tuple: RegexTupleIdOnly,
    form: KnotForm,
    target: KnotTarget,
) -> Option<Knot> {
    let RegexTupleIdOnly { range, ref_id } = regex_tuple;
    let text_data = KnotTextData {
        text: ref_id?.as_str().to_string(),
        range: MyRange::from(&Rope::from_str(text), range.range()),
    };
    Some(match target {
        KnotTarget::ANCHOR => Knot::ToAnchor(form, text_data),
        KnotTarget::MYFILE => Knot::ToMyFile(form, text_data),
    })
}

#[derive(Debug, Hash, Clone)]
pub enum KnotForm {
    FULL,
    SHORT,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum KnotTarget {
    ANCHOR,
    MYFILE,
}

#[derive(Debug, Hash)]
pub struct Anchor {
    pub form: KnotForm,
    pub text_data: KnotTextData,
}

impl Anchor {
    pub fn new(settings: &Settings, text: &str) -> impl Iterator<Item = Self> {
        let full_anchors = regex_matcher(text, &REGEX_FULL_ANCHOR, |rx_tpl| {
            anchor_mapper(text, rx_tpl, KnotForm::FULL)
        });

        let short_anchors = if settings.short_form_enabled {
            Either::Left(regex_matcher(text, &REGEX_SHORT_ANCHOR, |rx_tpl| {
                anchor_mapper(text, rx_tpl, KnotForm::SHORT)
            }))
        } else {
            Either::Right(core::iter::empty())
        };

        full_anchors.chain(short_anchors)
    }
}

#[derive(Debug, Hash)]
pub enum Knot {
    ToAnchor(KnotForm, KnotTextData),
    ToMyFile(KnotForm, KnotTextData),
}

impl Knot {
    pub fn new(settings: &Settings, text: &str) -> impl Iterator<Item = Self> {
        let full_knots_to_anchor = regex_matcher(text, &REGEX_FULL_KNOT_TOANCHOR, |rx_tpl| {
            knot_mapper(text, rx_tpl, KnotForm::FULL, KnotTarget::ANCHOR)
        });
        let full_knots_to_myfile = regex_matcher(text, &REGEX_FULL_KNOT_TOMYFILE, |rx_tpl| {
            knot_mapper(text, rx_tpl, KnotForm::FULL, KnotTarget::MYFILE)
        });
        let full_knots = full_knots_to_anchor.chain(full_knots_to_myfile);

        let short_knots_to_anchor = if settings.short_form_enabled {
            Either::Left(regex_matcher(text, &REGEX_SHORT_KNOT_TOANCHOR, |rx_tpl| {
                knot_mapper(text, rx_tpl, KnotForm::SHORT, KnotTarget::ANCHOR)
            }))
        } else {
            Either::Right(core::iter::empty())
        };
        let short_knots_to_myfile = if settings.short_form_enabled {
            Either::Left(regex_matcher(text, &REGEX_SHORT_KNOT_TOMYFILE, |rx_tpl| {
                knot_mapper(text, rx_tpl, KnotForm::SHORT, KnotTarget::MYFILE)
            }))
        } else {
            Either::Right(core::iter::empty())
        };
        let short_knots = short_knots_to_anchor.chain(short_knots_to_myfile);

        full_knots.chain(short_knots)
    }

    pub fn data(&self) -> &KnotTextData {
        match self {
            Knot::ToAnchor(_, data) => data,
            Knot::ToMyFile(_, data) => data,
        }
    }
}

#[derive(Debug, Hash)]
pub struct KnotTextData {
    pub text: String,
    pub range: MyRange,
}

#[derive(Debug, Clone, Copy)]
pub enum KnotAble<'a> {
    MyFile(&'a MyFile),
    Anchor(&'a PathBuf, &'a Anchor),
}

impl KnotAble<'_> {
    pub fn range(&self) -> Option<&MyRange> {
        match self {
            KnotAble::MyFile(_) => None,
            KnotAble::Anchor(_, anchor) => Some(&anchor.text_data.range),
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            KnotAble::MyFile(file) => &file.path,
            KnotAble::Anchor(path, _) => path,
        }
    }
}
