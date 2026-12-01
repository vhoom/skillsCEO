use super::destinations::{EntryState, inspect};
use crate::{
    domain::directory::{DirectoryEntry, SkillOperation},
    infrastructure::{
        management::MoveSources,
        paths::resolve_directory,
        removal::{Removal, RemovalError, RemovalKind},
    },
};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

/// 已核实的技能源、Agent 入口及其实际类型。
#[derive(Debug)]
pub struct AgentInstallation {
    pub(super) source: PathBuf,
    pub(super) destination: PathBuf,
    pub(super) document_name: OsString,
    pub hash: String,
    pub(super) expected: EntryState,
}

impl AgentInstallation {
    /// 判断移除入口是否会删除技能原件而非 Agent 副本或链接。
    pub fn removes_original(&self) -> bool {
        self.expected == EntryState::Original
    }

    /// 复查实际安装方式及内容后移除入口。`agent` 为目标配置，`peers` 为同摘要的已知文档。
    pub fn remove(&self, agent: &DirectoryEntry, peers: &[PathBuf]) -> Result<(), RemovalError> {
        let configured = Path::new(&agent.path);
        let root = resolve_directory(configured)?;
        if self.destination.parent() != Some(&root)
            || (self.expected != EntryState::Original && self.source.starts_with(&self.destination))
            || self.source.canonicalize()? != self.source
            || inspect(&self.source, &self.destination)? != self.expected
        {
            return Err(RemovalError::Changed);
        }

        let target = self.destination.join(&self.document_name);
        let sources = MoveSources::new(&[DirectoryEntry::from_path(&root)], &[]).directories;
        let removal = Removal::prepare(&target, &self.hash, &sources)?;
        if !matches!(
            (self.expected, removal.kind),
            (
                EntryState::Installed(SkillOperation::Copy) | EntryState::Original,
                RemovalKind::Folder
            ) | (
                EntryState::Installed(SkillOperation::Link),
                RemovalKind::DirectoryLink
            )
        ) {
            return Err(RemovalError::Changed);
        }
        let mut peers: Vec<_> = peers
            .iter()
            .map(|path| match path.strip_prefix(configured) {
                Ok(relative) => root.join(relative),
                Err(_) => path.clone(),
            })
            .collect();
        let independent_source = self.expected != EntryState::Original;
        if independent_source {
            peers.push(self.source.join(&self.document_name));
        }
        removal.execute(&sources, &peers, independent_source)
    }
}
