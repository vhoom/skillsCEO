use super::{removal::AgentInstallation, same_contents};
use crate::domain::{
    catalog::Skill,
    directory::{DirectoryEntry, SkillOperation},
};
use std::{
    collections::HashMap,
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Agent 按钮的目标状态，已安装项携带已核实的移除范围。
#[derive(Clone)]
pub enum DestinationStatus {
    Vacant,
    Added(Arc<AgentInstallation>),
    Conflict,
}

/// 磁盘入口相对于某个来源的实际类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EntryState {
    Vacant,
    Installed(SkillOperation),
    Original,
    Conflict,
}

/// 核对实际安装位置。`source` 为真实技能目录，`destination` 为目标入口。
pub(super) fn inspect(source: &Path, destination: &Path) -> io::Result<EntryState> {
    let metadata = match fs::symlink_metadata(destination) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(EntryState::Vacant);
        }
        Err(error) => return Err(error),
    };
    if metadata.file_type().is_symlink() {
        return match destination.canonicalize() {
            Ok(path) if path == source => Ok(EntryState::Installed(SkillOperation::Link)),
            Ok(_) => Ok(EntryState::Conflict),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(EntryState::Conflict),
            Err(error) => Err(error),
        };
    }
    Ok(if !metadata.is_dir() {
        EntryState::Conflict
    } else if destination.canonicalize()? == source {
        EntryState::Original
    } else if same_contents(source, destination)? {
        EntryState::Installed(SkillOperation::Copy)
    } else {
        EntryState::Conflict
    })
}

/// 目标目录的真实路径和已占用位置的核对结果。
struct Target {
    root: PathBuf,
    occupied: HashMap<PathBuf, Option<DestinationStatus>>,
}

impl Target {
    /// 核对与来源同名的入口。`path` 为 Agent 根目录，`sources` 按目录名索引技能。
    fn scan(path: &Path, sources: &HashMap<OsString, Vec<&Skill>>) -> io::Result<Self> {
        let root = crate::infrastructure::paths::resolve_directory(path)?;
        let mut target = Self {
            root,
            occupied: HashMap::new(),
        };
        let entries = match fs::read_dir(&target.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(target),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            if let Some(skills) = sources.get(&name_key(&entry.file_name())) {
                target.index_entry(&entry, skills);
            }
        }
        Ok(target)
    }

    /// 记录各技能行在目标的安装状态。`entry` 为目标目录项，`skills` 为同名的来源候选。
    fn index_entry(&mut self, entry: &fs::DirEntry, skills: &[&Skill]) {
        let destination = entry.path();
        for skill in skills {
            let Some(document_name) = skill.path.file_name() else {
                continue;
            };
            let status = match inspect(&skill.folder, &destination) {
                Ok(expected @ (EntryState::Installed(_) | EntryState::Original)) => {
                    Some(DestinationStatus::Added(Arc::new(AgentInstallation {
                        source: skill.folder.clone(),
                        destination: destination.clone(),
                        document_name: document_name.to_owned(),
                        hash: skill.hash.clone(),
                        expected,
                    })))
                }
                Ok(EntryState::Vacant) => Some(DestinationStatus::Vacant),
                Ok(EntryState::Conflict) => Some(DestinationStatus::Conflict),
                Err(_) => None,
            };
            self.occupied.insert(skill.path.clone(), status);
        }
    }
}

/// 最近一次后台扫描获得的 agent 安装状态。
#[derive(Default)]
pub struct AgentDestinations(HashMap<String, Target>);

impl AgentDestinations {
    /// 扫描目标目录。`agents` 为配置项，`skills` 为本次技能快照。
    pub fn scan<'a>(agents: &[DirectoryEntry], skills: impl Iterator<Item = &'a Skill>) -> Self {
        let mut sources: HashMap<_, Vec<_>> = HashMap::new();
        for skill in skills {
            if let Some(name) = agent_slot(&skill.path) {
                sources.entry(name).or_default().push(skill);
            }
        }
        Self(
            agents
                .iter()
                .filter_map(|agent| {
                    let target = Target::scan(Path::new(&agent.path), &sources).ok()?;
                    Some((agent.path.clone(), target))
                })
                .collect(),
        )
    }

    /// 查询缓存的安装状态。`agent` 为目标，`skill` 为源技能，无法核实的结果为空。
    pub fn status(&self, agent: &DirectoryEntry, skill: &Skill) -> Option<&DestinationStatus> {
        let target = self.0.get(&agent.path)?;
        if let Some(status) = target.occupied.get(&skill.path) {
            return status.as_ref();
        }
        skill.path.parent()?.file_name()?;
        (!target.root.starts_with(&skill.folder)).then_some(&DestinationStatus::Vacant)
    }
}

/// 取目标目录名的比较键。`document` 为技能的入口文档。
pub fn agent_slot(document: &Path) -> Option<OsString> {
    Some(name_key(document.parent()?.file_name()?))
}

/// 按平台路径习惯生成目录名比较键。`name` 为一级目录项名称。
fn name_key(name: &OsStr) -> OsString {
    #[cfg(windows)]
    if let Some(name) = name.to_str() {
        return name.to_lowercase().into();
    }
    name.into()
}
