use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use rayon::iter::{
    IntoParallelIterator, IntoParallelRefIterator, ParallelBridge, ParallelIterator,
};
use ropey::Rope;
use tower_lsp::lsp_types::Position;
use walkdir::WalkDir;

use crate::{
    config::Settings,
    vault::{
        knot::{Anchor, Knot, KnotAble, KnotTarget},
        knot_info::{KnotInfo, knot_matches},
        wrappers::MyHashMap,
    },
};

pub(crate) mod knot;
pub(crate) mod knot_info;
pub(crate) mod wrappers;

#[derive(Debug)]
pub struct Vault {
    root_dir: PathBuf,
    pub files: MyHashMap<MyFile>,
    pub ropes: MyHashMap<Rope>,
}

impl Vault {
    pub fn construct(context: &Settings, root_dir: &Path) -> Result<Vault, std::io::Error> {
        let file_paths = WalkDir::new(root_dir)
            .into_iter()
            .filter_entry(|entry| {
                !entry
                    .file_name()
                    .to_str()
                    .map(|s| s.starts_with('.'))
                    .unwrap_or(false)
            })
            .filter_map(|x| x.ok())
            .filter(|f| {
                f.path().extension().and_then(|e| e.to_str())
                    == Some(&context.file_extension_default)
            }) // DNF: This filter is just for test.
            .collect::<Vec<_>>();

        let files = file_paths
            .par_iter()
            .flat_map(|p| {
                let path = p.path();
                let text = std::fs::read_to_string(path)?;
                let file = MyFile::new(context, &text, PathBuf::from(path));
                Ok::<(PathBuf, MyFile), std::io::Error>((path.into(), file))
            })
            .collect::<HashMap<_, _>>();

        let ropes = file_paths
            .iter()
            .flat_map(|p| {
                let path = p.path();
                let text = std::fs::read_to_string(path)?;
                let rope = Rope::from_str(&text);
                Ok::<(PathBuf, Rope), std::io::Error>((path.into(), rope))
            })
            .collect::<HashMap<_, _>>();

        Ok(Vault {
            ropes: ropes.into(),
            files: files.into(),
            root_dir: root_dir.into(),
        })
    }

    pub fn update(context: &Settings, old: &mut Vault, new_file: (&PathBuf, &str)) {
        let new_my_file = MyFile::new(context, new_file.1, new_file.0.clone());
        let new = old.files.get_mut(new_file.0);
        match new {
            Some(file) => *file = new_my_file,
            None => {
                old.files.insert(new_file.0.into(), new_my_file);
            }
        };

        let new_rope = Rope::from_str(new_file.1);
        let rope_entry = old.ropes.get_mut(new_file.0);
        match rope_entry {
            Some(rope) => *rope = new_rope,
            None => {
                old.ropes.insert(new_file.0.into(), new_rope);
            }
        }
    }
}

impl Vault {
    pub fn get_knotables<'a>(&'a self, path: Option<&'a Path>) -> Vec<KnotAble<'a>> {
        match path {
            Some(path) => std::iter::once(self.files.get(path).map(|file| file.get_knotables()))
                .flatten()
                .flatten()
                .collect::<Vec<_>>(),
            None => self
                .files
                .values()
                .par_bridge()
                .into_par_iter()
                .flat_map(|file| file.get_knotables())
                .collect::<Vec<_>>(),
        }
    }

    pub fn get_knots<'a>(&'a self, path: Option<&'a Path>) -> Option<Vec<(&'a Path, &'a Knot)>> {
        Some(match path {
            Some(path) => self
                .files
                .get(path)?
                .knots
                .iter()
                .map(|knot| (path, knot))
                .collect(),
            None => self
                .files
                .iter()
                .flat_map(|(path, file)| file.knots.iter().map(|knot| (path.as_path(), knot)))
                .collect(),
        })
    }

    pub fn find_knotables_with(&self, knot_info: &impl KnotInfo) -> Vec<KnotAble> {
        self.get_knotables(None)
            .into_iter()
            .filter(|knotable| knot_matches(knotable, knot_info, &self.root_dir))
            .collect::<Vec<_>>()
    }

    pub fn find_knots_with(&self, knot_info: &impl KnotInfo) -> Option<Vec<(&Path, &Knot)>> {
        Some(
            self.get_knots(None)?
                .into_iter()
                .filter(|&(_, knot)| knot_matches(knot_info, knot, &self.root_dir))
                .collect::<Vec<(_, _)>>(),
        )
    }

    pub fn get_anchors(&self, path: &Path) -> Option<&Vec<Anchor>> {
        Some(&self.files.get(path)?.anchors)
    }
}

impl Vault {
    pub fn root_dir(&self) -> &PathBuf {
        &self.root_dir
    }

    pub fn select_line(&self, path: &Path, line: usize) -> Option<Vec<char>> {
        let rope = self.ropes.get(path)?;
        rope.get_line(line)
            .map(|slice| slice.chars().collect::<Vec<_>>())
    }

    pub fn pick_knotable_at<'a>(
        &'a self,
        path: &'a Path,
        position: Position,
    ) -> Option<KnotAble<'a>> {
        self.get_knotables(Some(path))
            .into_iter()
            .find(|knotable| match knotable.range() {
                Some(range) => {
                    range.start.line <= position.line
                        && position.line <= range.end.line
                        && range.start.character <= position.character
                        && position.character <= range.end.character
                }
                None => false,
            })
            .map_or_else(
                || {
                    self.files
                        .iter()
                        .find(|(path_iter, _)| *path_iter == path)
                        .map(|(_, file)| KnotAble::MyFile(file))
                },
                |knotable| Some(knotable),
            )
    }

    pub fn pick_knot_at<'a>(&'a self, path: &'a Path, position: Position) -> Option<&'a Knot> {
        let knots = self.get_knots(Some(path))?;
        let (_, knot) = knots.into_iter().find(|&(_, knot)| {
            let range = &knot.data().range;
            range.start.line <= position.line
                && position.line <= range.end.line
                && range.start.character <= position.character
                && position.character <= range.end.character
        })?;
        Some(knot)
    }

    pub fn find_related_at(
        &self,
        path: &Path,
        position: Position,
    ) -> Option<(KnotTarget, Vec<KnotAble>, Vec<(&Path, &Knot)>)> {
        match (
            self.pick_knotable_at(path, position),
            self.pick_knot_at(path, position),
        ) {
            (_, Some(knot)) => Some((
                knot.target(),
                self.find_knotables_with(knot),
                self.find_knots_with(knot).unwrap_or(vec![]),
            )),
            (Some(knotable), None) => Some((
                knotable.target(),
                self.find_knotables_with(&knotable),
                self.find_knots_with(&knotable).unwrap_or(vec![]),
            )),
            (None, None) => None,
        }
    }
}

#[derive(Debug, Hash)]
pub struct MyFile {
    pub path: PathBuf,
    pub anchors: Vec<Anchor>,
    pub knots: Vec<Knot>,
}

impl MyFile {
    fn new(settings: &Settings, text: &str, path: PathBuf) -> Self {
        if path.extension().and_then(|ext| ext.to_str()) != Some(&settings.file_extension_default) {
            return Self {
                path,
                anchors: vec![],
                knots: vec![],
            };
        } // DNF: Temperary Solution.
        let knots = Knot::new(settings, text).collect();
        let anchors = Anchor::new(settings, text).collect();
        Self {
            path,
            anchors,
            knots,
        }
    }

    pub fn get_knotables(&self) -> Vec<KnotAble> {
        std::iter::once(KnotAble::MyFile(self))
            .chain(
                self.anchors
                    .iter()
                    .map(|anchor| KnotAble::Anchor(&self.path, anchor)),
            )
            .collect::<Vec<_>>()
    }
}
