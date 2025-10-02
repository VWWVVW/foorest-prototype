use std::path::{Path, PathBuf};

use crate::vault::{
    MyFile,
    knot::{Anchor, Knot, KnotAble, KnotForm, KnotTarget, KnotTextData},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnotId<'a> {
    Str(&'a str),
    Path(&'a Path),
}

impl std::fmt::Display for KnotId<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                KnotId::Str(str) => str,
                KnotId::Path(path) => path.as_os_str().to_str().unwrap_or(""),
            }
        )
    }
}

impl Default for KnotId<'_> {
    fn default() -> Self {
        Self::Str("")
    }
}

pub trait KnotInfo {
    fn target(&self) -> KnotTarget;
    fn is_knot(&self) -> bool;
    fn form(&self) -> Option<&KnotForm>;
    fn data(&self) -> Option<&KnotTextData>;
    fn id(&self) -> KnotId;
}

pub fn knot_matches(
    knot1: &impl KnotInfo,
    knot2: &impl KnotInfo,
    root_dir: &Path,
    // default_extension: &str,
) -> bool {
    if knot1.target() != knot2.target() {
        return false;
    }
    match knot1.target() {
        KnotTarget::ANCHOR => knot1.id() == knot2.id(),
        KnotTarget::MYFILE => {
            let KnotId::Path(x) = knot1.id() else {
                return false;
            };
            let KnotId::Path(y) = knot2.id() else {
                return false;
            };
            path_matches(x, y, root_dir).is_some_and(|a| a)
        }
    }
}

fn path_matches(
    path1: &Path,
    path2: &Path,
    root_dir: &Path,
    // default_extension: &str,
) -> Option<bool> {
    let Some(path1) = path_canonicalizer(path1, root_dir) else {
        return None;
    };
    let Some(path2) = path_canonicalizer(path2, root_dir) else {
        return None;
    };
    Some(path1.canonicalize().ok()? == path2.canonicalize().ok()?)
}

fn path_canonicalizer(path: &Path, root_dir: &Path) -> Option<PathBuf> {
    let default_extension = "test";
    let mut result = PathBuf::from(path);
    if !result.is_absolute() {
        result = PathBuf::from(root_dir).join(path);
    }
    if !result.is_file() {
        match result.extension() {
            Some(_) => return None,
            None => {
                let _ = result.set_extension(default_extension);
            }
        }
    }
    if !result.is_file() {
        return None;
    }
    Some(result)
}

impl KnotInfo for Knot {
    fn target(&self) -> KnotTarget {
        match self {
            Knot::ToAnchor(..) => KnotTarget::ANCHOR,
            Knot::ToMyFile(..) => KnotTarget::MYFILE,
        }
    }

    fn is_knot(&self) -> bool {
        true
    }

    fn form(&self) -> Option<&KnotForm> {
        match self {
            Knot::ToAnchor(form, _) => Some(form),
            Knot::ToMyFile(form, _) => Some(form),
        }
    }

    fn data(&self) -> Option<&KnotTextData> {
        match self {
            Knot::ToAnchor(_, data) => Some(data),
            Knot::ToMyFile(_, data) => Some(data),
        }
    }

    fn id(&self) -> KnotId {
        match self.target() {
            KnotTarget::ANCHOR => KnotId::Str(&self.data().text),
            KnotTarget::MYFILE => KnotId::Path(Path::new(&self.data().text)),
        }
    }
}

impl KnotInfo for Anchor {
    fn target(&self) -> KnotTarget {
        KnotTarget::ANCHOR
    }

    fn is_knot(&self) -> bool {
        false
    }

    fn form(&self) -> Option<&KnotForm> {
        Some(&self.form)
    }

    fn data(&self) -> Option<&KnotTextData> {
        Some(&self.text_data)
    }

    fn id(&self) -> KnotId {
        match self.data() {
            Some(data) => KnotId::Str(&data.text),
            None => KnotId::default(),
        }
    }
}

impl KnotInfo for MyFile {
    fn target(&self) -> KnotTarget {
        KnotTarget::MYFILE
    }

    fn is_knot(&self) -> bool {
        false
    }

    fn form(&self) -> Option<&KnotForm> {
        None
    }

    fn data(&self) -> Option<&KnotTextData> {
        None
    }

    fn id(&self) -> KnotId {
        KnotId::Path(&self.path)
    }
}

impl KnotInfo for KnotAble<'_> {
    fn target(&self) -> KnotTarget {
        match self {
            KnotAble::MyFile(file) => file.target(),
            KnotAble::Anchor(_, anchor) => anchor.target(),
        }
    }

    fn is_knot(&self) -> bool {
        false
    }

    fn form(&self) -> Option<&KnotForm> {
        match self {
            KnotAble::MyFile(file) => file.form(),
            KnotAble::Anchor(_, anchor) => anchor.form(),
        }
    }

    fn data(&self) -> Option<&KnotTextData> {
        match self {
            KnotAble::MyFile(file) => file.data(),
            KnotAble::Anchor(_, anchor) => anchor.data(),
        }
    }

    fn id(&self) -> KnotId {
        match self {
            KnotAble::MyFile(file) => file.id(),
            KnotAble::Anchor(_, anchor) => anchor.id(),
        }
    }
}
