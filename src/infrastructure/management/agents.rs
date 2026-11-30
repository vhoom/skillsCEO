use crate::{
    domain::directory::DirectoryEntry,
    infrastructure::{discovery::skill_entries, paths::resolve_directory},
};
use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
};

/// 来源目录与 agent 保护范围的关系。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum AgentOverlap {
    #[default]
    None,
    Agent,
    ContainsAgent,
}

/// agent 使用的目录、链接目标以及不能整体移动的上级目录。
#[derive(Default)]
pub(super) struct AgentPaths {
    roots: HashSet<PathBuf>,
    parents: HashSet<PathBuf>,
}

impl AgentPaths {
    /// 登记 agent 目录。`agents` 为当前配置的目标目录。
    pub(super) fn new(agents: &[DirectoryEntry]) -> Self {
        let mut paths = Self::default();
        for agent in agents {
            let path = Path::new(&agent.path);
            let root = resolve_directory(path).unwrap_or_else(|_| path.into());
            paths.protect(root);
            // 配置路径可能通过目录联接进入另一个磁盘，其入口的上级也必须保留。
            paths.parents.extend(
                path.ancestors()
                    .skip(1)
                    .filter_map(|p| p.canonicalize().ok()),
            );
        }
        paths
    }

    /// 判断目录是否位于保护范围或包含受保护项。`path` 为解析后的路径。
    pub(super) fn overlap(&self, path: &Path) -> AgentOverlap {
        if path.ancestors().any(|p| self.roots.contains(p)) {
            AgentOverlap::Agent
        } else if self.parents.contains(path) {
            AgentOverlap::ContainsAgent
        } else {
            AgentOverlap::None
        }
    }

    /// 登记受保护的文件或目录。`path` 为真实路径。
    fn protect(&mut self, path: PathBuf) {
        self.parents
            .extend(path.ancestors().skip(1).map(Path::to_owned));
        self.roots.insert(path);
    }

    /// 识别经 agent 内部链接配置的来源。`logical` 为配置路径，`resolved` 为真实路径。
    pub(super) fn source_mark(&self, logical: &Path, resolved: &Path) -> AgentOverlap {
        let overlap = self.overlap(resolved);
        if overlap != AgentOverlap::Agent
            && logical
                .ancestors()
                .skip(1)
                .filter_map(|parent| parent.canonicalize().ok())
                .any(|parent| self.roots.contains(&parent))
        {
            AgentOverlap::Agent
        } else {
            overlap
        }
    }

    /// 判断目录是否为 agent 根目录或包含其入口。`path` 为真实目录。
    pub(super) fn contains_root(&self, path: &Path) -> bool {
        self.roots.contains(path) || self.parents.contains(path)
    }

    /// 收集 agent 目录中现有链接的入口与目标。
    pub(super) fn protected_links(&self) -> io::Result<Self> {
        let mut protected = Self::default();
        let mut pending: Vec<_> = self.roots.iter().cloned().collect();
        let mut visited = HashSet::new();
        while let Some(dir) = pending.pop() {
            if !visited.insert(dir.clone()) {
                continue;
            }
            let entries = match skill_entries(&dir) {
                Ok(entries) => entries,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(io::Error::new(
                        error.kind(),
                        format!("{}: {error}", dir.display()),
                    ));
                }
            };
            for entry in entries {
                let entry = entry?;
                let kind = entry.file_type()?;
                if kind.is_symlink() {
                    protected.protect(entry.path());
                    let target = match entry.path().canonicalize() {
                        Ok(target) => target,
                        Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                        Err(error) => return Err(error),
                    };
                    if target.is_dir() {
                        pending.push(target.clone());
                    }
                    protected.protect(target);
                } else if kind.is_dir() {
                    pending.push(entry.path());
                }
            }
        }
        Ok(protected)
    }
}
