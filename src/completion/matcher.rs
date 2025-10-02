use std::ops::Deref;

use nucleo_matcher::{Matcher, pattern};

pub trait Matchable {
    fn str_for_match(&self) -> &str;
}

struct NucleoMatchable<T: Matchable>(T);

impl<T: Matchable> Deref for NucleoMatchable<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: Matchable> AsRef<str> for NucleoMatchable<T> {
    fn as_ref(&self) -> &str {
        self.str_for_match()
    }
}

pub fn fuzzy_match<T: Matchable>(
    filter_text: &str,
    items: impl IntoIterator<Item = T>,
) -> Vec<(T, u32)> {
    let items = items.into_iter().map(NucleoMatchable);
    let mut matcher = Matcher::new(nucleo_matcher::Config::DEFAULT);
    let matches = pattern::Pattern::parse(
        filter_text,
        pattern::CaseMatching::Ignore,
        pattern::Normalization::Smart,
    )
    .match_list(items, &mut matcher);

    matches
        .into_iter()
        .map(|(item, score)| (item.0, score))
        .collect::<Vec<(_, _)>>()
}
