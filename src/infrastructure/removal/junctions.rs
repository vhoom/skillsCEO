use super::{Removal, RemovalError, RemovalKind};
use crate::infrastructure::{files::document_hash, links, management::ManagedDirectory};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// 查重视图确认的单个目录联接及扫描时的目标。
pub struct JunctionRemoval {
    pub document: PathBuf,
    pub hash: String,
    pub target: PathBuf,
}

impl JunctionRemoval {
    /// 返回待删除的目录联接入口。
    pub fn path(&self) -> &Path {
        self.document.parent().unwrap_or(&self.document)
    }

    /// 核对内容与依赖后移除联接。`sources` 为配置目录，`peers` 为同内容的出现位置。
    fn execute(&self, sources: &[ManagedDirectory], peers: &[PathBuf]) -> Result<(), RemovalError> {
        let removal = Removal::prepare(&self.document, &self.hash, sources)?;
        if removal.kind != RemovalKind::DirectoryLink
            || document_hash(&fs::read(&self.document)?) != self.hash
        {
            return Err(RemovalError::Changed);
        }
        removal.check_peers(peers, false)?;
        if !links::remove_junction(&removal.entry, &self.target)? {
            return Err(RemovalError::Changed);
        }
        Ok(())
    }
}

/// 批量移除联接的成功数和未移除的入口。
#[derive(Default)]
pub struct JunctionReport {
    pub removed: usize,
    pub failures: Vec<(PathBuf, RemovalError)>,
}

impl JunctionReport {
    /// 在相互引用的联接中先移除依赖方。`entries` 为确认的入口，`sources` 为配置目录，`peers` 按内容记录所有出现位置。
    pub fn remove(
        entries: &[JunctionRemoval],
        sources: &[ManagedDirectory],
        peers: &BTreeMap<String, Vec<PathBuf>>,
    ) -> Self {
        let mut report = Self::default();
        let mut pending: Vec<_> = entries.iter().collect();
        while !pending.is_empty() {
            let before = report.removed;
            let mut blocked = Vec::new();
            pending.retain(|entry| {
                let result = peers
                    .get(&entry.hash)
                    .filter(|paths| paths.contains(&entry.document))
                    .ok_or(RemovalError::Changed)
                    .and_then(|paths| entry.execute(sources, paths));
                match result {
                    Ok(()) => report.removed += 1,
                    Err(error @ RemovalError::Shared(_)) => {
                        blocked.push((entry.path().to_owned(), error));
                        return true;
                    }
                    Err(error) => report.failures.push((entry.path().to_owned(), error)),
                }
                false
            });
            if report.removed == before {
                report.failures.extend(blocked);
                break;
            }
        }
        report
    }
}
