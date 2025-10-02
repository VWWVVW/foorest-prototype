use std::{
    collections::HashMap,
    hash::Hash,
    ops::{Deref, DerefMut},
    path::PathBuf,
};

use ropey::Rope;
use tower_lsp::lsp_types::{Position, Range};

#[derive(Debug)]
pub struct MyHashMap<B: Hash>(HashMap<PathBuf, B>);

impl<B: Hash> From<HashMap<PathBuf, B>> for MyHashMap<B> {
    fn from(value: HashMap<PathBuf, B>) -> Self {
        MyHashMap(value)
    }
}

impl<B: Hash> Deref for MyHashMap<B> {
    type Target = HashMap<PathBuf, B>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<B: Hash> DerefMut for MyHashMap<B> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct MyRange(Range);

impl MyRange {
    pub fn from(rope: &Rope, range: std::ops::Range<usize>) -> Self {
        let char_start = rope.byte_to_char(range.start);
        let char_end = rope.byte_to_char(range.end);

        let start_line = rope.char_to_line(char_start);
        let start_offset = char_start - rope.line_to_char(start_line);

        let end_line = rope.char_to_line(char_end);
        let end_offset = char_end - rope.line_to_char(end_line);

        Self(tower_lsp::lsp_types::Range {
            start: Position {
                line: start_line as u32,
                character: start_offset as u32,
            },
            end: Position {
                line: end_line as u32,
                character: end_offset as u32,
            },
        })
    }
}

impl Hash for MyRange {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.start.line.hash(state);
        self.0.start.character.hash(state);
        self.0.end.line.hash(state);
        self.0.end.character.hash(state);
    }
}

impl Default for MyRange {
    fn default() -> Self {
        Self(Range::default())
    }
}

impl Deref for MyRange {
    type Target = tower_lsp::lsp_types::Range;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for MyRange {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl PartialOrd for MyRange {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for MyRange {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (
            self.0.start.cmp(&other.0.start),
            self.0.end.cmp(&other.0.end),
        ) {
            (std::cmp::Ordering::Less, _) => std::cmp::Ordering::Less,
            (std::cmp::Ordering::Equal, std::cmp::Ordering::Less) => std::cmp::Ordering::Less,
            (std::cmp::Ordering::Equal, std::cmp::Ordering::Equal) => std::cmp::Ordering::Equal,
            _ => std::cmp::Ordering::Greater,
        }
    }
}
