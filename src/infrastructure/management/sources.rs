use super::{
    agents::{AgentOverlap, AgentPaths},
    changes::DirectoryChanges,
};
use crate::{
    domain::{catalog::Skill, directory::DirectoryEntry},
    infrastructure::paths::resolve_directory,
};
use std::{
    io,
    path::{Path, PathBuf},
};

/// 来源目录、同一位置的配置别名及本次检测结果。
#[derive(Clone)]
pub struct ManagedDirectory {
    pub entry: DirectoryEntry,
    pub root: PathBuf,
    pub agent: AgentOverlap,
    pub changes: DirectoryChanges,
    aliases: Vec<String>,
}

impl ManagedDirectory {
    /// 判断配置路径是否指向该来源。`path` 为技能或 agent 的配置路径。
    pub fn has_path(&self, path: &str) -> bool {
        self.entry.path == path || self.aliases.iter().any(|alias| alias == path)
    }

    /// 取得来源的所有配置入口。
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        std::iter::once(&self.entry.path)
            .chain(&self.aliases)
            .map(Path::new)
    }
}

/// 来源目录、agent 配置及受保护的链接范围。
pub struct MoveSources {
    pub directories: Vec<ManagedDirectory>,
    pub(super) scan_entries: Vec<DirectoryEntry>,
    agents: AgentPaths,
    protected: AgentPaths,
}

impl MoveSources {
    /// 合并同一真实目录的配置。`entries` 为技能来源，`agents` 为 agent 目录。
    pub fn new(entries: &[DirectoryEntry], agents: &[DirectoryEntry]) -> Self {
        let paths = AgentPaths::new(agents);
        let mut directories: Vec<ManagedDirectory> = Vec::new();
        let mut scan_entries = entries.to_vec();
        for (index, entry) in entries.iter().chain(agents).enumerate() {
            let path = Path::new(&entry.path);
            let root = resolve_directory(path).unwrap_or_else(|_| path.into());
            if let Some(source) = directories.iter_mut().find(|source| source.root == root) {
                if entries
                    .first()
                    .is_none_or(|center| source.entry.path != center.path)
                {
                    source.entry.move_to_center |= entry.move_to_center;
                }
                if !source.has_path(&entry.path) {
                    source.aliases.push(entry.path.clone());
                }
                continue;
            }
            if index >= entries.len() {
                scan_entries.push(entry.clone());
            }
            directories.push(ManagedDirectory {
                agent: paths.source_mark(path, &root),
                entry: entry.clone(),
                root,
                aliases: Vec::new(),
                changes: DirectoryChanges::default(),
            });
        }
        Self {
            directories,
            scan_entries,
            agents: paths,
            protected: AgentPaths::default(),
        }
    }

    /// 登记已有 agent 链接的边界。
    pub(super) fn protect_agent_links(&mut self) -> io::Result<()> {
        self.protected = self.agents.protected_links()?;
        Ok(())
    }

    /// 判断仓库目标是否落在 Agent 目录或其链接范围内。`destination` 为待移入的仓库位置。
    pub(super) fn blocked_destination(&self, destination: &Path) -> bool {
        self.agents.overlap(destination) != AgentOverlap::None
            || self.protected.overlap(destination) != AgentOverlap::None
    }

    /// 取得可整体整理该技能的受管来源下标。`skill` 为扫描结果。
    pub(super) fn owner(&self, skill: &Skill) -> Option<usize> {
        let source = &skill.folder;
        if self.agents.contains_root(source)
            || self.protected.overlap(source) != AgentOverlap::None
            || self
                .directories
                .iter()
                .any(|dir| dir.root != *source && dir.root.starts_with(source))
        {
            return None;
        }
        let (index, owner) = self
            .directories
            .iter()
            .enumerate()
            .filter(|(_, dir)| source.starts_with(&dir.root))
            .max_by_key(|(_, dir)| dir.root.components().count())?;
        owner.entry.move_to_center.then_some(index)
    }
}
