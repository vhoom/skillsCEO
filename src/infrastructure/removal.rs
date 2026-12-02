use super::{directories, files::document_hash, management::ManagedDirectory};
use crate::domain::directory::DirectoryKind;
use std::{
    collections::{BTreeSet, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

mod junctions;
pub use junctions::{JunctionRemoval, JunctionReport};

/// 确认删除时显示的实际操作范围。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RemovalKind {
    Folder,
    Document,
    DirectoryLink,
    FileLink,
}

/// 单个重复位置的删除计划。
#[derive(Clone, PartialEq, Eq)]
pub struct Removal {
    pub document: PathBuf,
    pub hash: String,
    pub path: PathBuf,
    pub kind: RemovalKind,
    real_document: PathBuf,
    entry: PathBuf,
}

/// 重复位置删除失败的原因。
#[derive(Debug)]
pub enum RemovalError {
    Changed,
    Shared(Vec<PathBuf>),
    LinkedContainer,
    Io(io::Error),
}

impl From<io::Error> for RemovalError {
    /// 保留底层文件操作的错误。 `error` 为系统错误。
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::NotFound {
            Self::Changed
        } else {
            Self::Io(error)
        }
    }
}

impl Removal {
    /// 确定所选位置的删除范围。 `document` 为索引路径，`hash` 为内容标识，`sources` 为配置来源。
    pub fn prepare(
        document: &Path,
        hash: &str,
        sources: &[ManagedDirectory],
    ) -> Result<Self, RemovalError> {
        let folder = document.parent().ok_or(RemovalError::Changed)?;
        let in_source = |path: &Path| {
            sources
                .iter()
                .any(|s| s.paths().any(|root| path.starts_with(root)))
        };
        if !document.is_absolute()
            || !document
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("SKILL.md"))
            || !in_source(folder)
        {
            return Err(RemovalError::Changed);
        }
        for parent in folder.ancestors().skip(1).take_while(|p| in_source(p)) {
            if directories::kind(parent)? != DirectoryKind::Normal {
                return Err(RemovalError::LinkedContainer);
            }
        }
        let real_folder = folder.canonicalize()?;
        let (path, kind) = if directories::kind(folder)? != DirectoryKind::Normal {
            (folder, RemovalKind::DirectoryLink)
        } else if directories::kind(document)? != DirectoryKind::Normal {
            (document, RemovalKind::FileLink)
        } else if sources.iter().any(|s| {
            s.root.starts_with(&real_folder) || s.paths().any(|root| root.starts_with(folder))
        }) {
            (document, RemovalKind::Document)
        } else {
            (folder, RemovalKind::Folder)
        };
        let entry = path
            .parent()
            .ok_or(RemovalError::Changed)?
            .canonicalize()?
            .join(path.file_name().ok_or(RemovalError::Changed)?);
        if !sources.iter().any(|source| {
            source.paths().any(|root| {
                path == root || (path.starts_with(root) && entry.starts_with(&source.root))
            })
        }) {
            return Err(RemovalError::Changed);
        }
        Ok(Self {
            document: document.into(),
            hash: hash.into(),
            path: path.into(),
            kind,
            real_document: document.canonicalize()?,
            entry,
        })
    }

    /// 核对快照后删除所选项。`sources` 为来源，`peers` 为同内容位置，`require_copy` 指定是否必须保留副本。
    pub fn execute(
        &self,
        sources: &[ManagedDirectory],
        peers: &[PathBuf],
        require_copy: bool,
    ) -> Result<(), RemovalError> {
        if &Self::prepare(&self.document, &self.hash, sources)? != self
            || document_hash(&fs::read(&self.document)?) != self.hash
        {
            return Err(RemovalError::Changed);
        }
        self.check_peers(peers, require_copy)?;
        match self.kind {
            RemovalKind::Folder => fs::remove_dir_all(&self.entry)?,
            RemovalKind::DirectoryLink if cfg!(windows) => fs::remove_dir(&self.entry)?,
            _ => fs::remove_file(&self.entry)?,
        }
        Ok(())
    }

    /// 检查其他位置是否依赖当前入口。`peers` 为同内容的位置，`require_copy` 指定是否须保留一个已索引副本。
    fn check_peers(&self, peers: &[PathBuf], require_copy: bool) -> Result<(), RemovalError> {
        let mut has_copy = !require_copy;
        let mut references = BTreeSet::new();
        for peer in peers.iter().filter(|peer| *peer != &self.document) {
            let real = match peer.canonicalize() {
                Ok(real) => real,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            };
            if real.starts_with(&self.entry)
                || (real == self.real_document && uses_link(peer, &self.entry)?)
            {
                references.insert(reference_entry(peer)?);
            }
            if !has_copy {
                has_copy =
                    real == self.real_document || document_hash(&fs::read(peer)?) == self.hash;
            }
        }
        if !references.is_empty() {
            return Err(RemovalError::Shared(references.into_iter().collect()));
        }
        if !has_copy {
            return Err(RemovalError::Changed);
        }
        Ok(())
    }
}

/// 定位引用路径中的最近链接入口，无链接时保留文档路径。`document` 为引用方的技能文档。
fn reference_entry(document: &Path) -> io::Result<PathBuf> {
    for path in document.ancestors() {
        if fs::symlink_metadata(path)?.is_symlink() {
            return Ok(path.into());
        }
    }
    Ok(document.into())
}

/// 检查其他位置的链接链是否经过待删入口。`path` 为其他出现路径，`entry` 为待删入口的绝对路径。
fn uses_link(path: &Path, entry: &Path) -> io::Result<bool> {
    let mut pending = vec![path.to_owned()];
    let mut checked = HashSet::new();
    while let Some(path) = pending.pop() {
        for part in path.ancestors() {
            if !checked.insert(part.to_owned()) {
                break;
            }
            if fs::symlink_metadata(part)?.is_symlink()
                && let (Some(parent), Some(name)) = (part.parent(), part.file_name())
            {
                if parent.canonicalize()?.join(name) == entry {
                    return Ok(true);
                }
                pending.push(parent.join(fs::read_link(part)?));
            }
        }
    }
    Ok(false)
}
