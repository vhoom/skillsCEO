use super::{ManagedDirectory, MoveSources};
use crate::{
    domain::{
        catalog::{ScanResult, Skill},
        directory::DirectoryKind,
    },
    infrastructure::installation::same_contents,
};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

/// 待收纳的技能目录及其仓库位置。
pub(super) struct SkillChange {
    /// 来源中的真实技能目录。
    pub folder: PathBuf,
    /// 仓库中的新位置或已有的一致副本。
    pub target: PathBuf,
}

impl MoveSources {
    /// 列出范围内较仓库新增和重复的技能。`catalog` 为扫描结果，`center` 为仓库真实路径，`include` 判断技能及其所属目录是否在范围内，`warnings` 收集无法判定的原因。
    pub(super) fn detect(
        &mut self,
        catalog: &ScanResult,
        center: &Path,
        include: impl Fn(&Skill, &ManagedDirectory) -> bool,
        warnings: &mut Vec<String>,
    ) -> Vec<SkillChange> {
        if let Err(error) = self.protect_agent_links() {
            warnings.push(error.to_string());
            return Vec::new();
        }
        let mut repository: HashMap<&str, Vec<&Path>> = HashMap::new();
        for skill in catalog
            .skills
            .iter()
            .filter(|skill| skill.folder.starts_with(center) && skill.folder != center)
        {
            repository
                .entry(skill.hash.as_str())
                .or_default()
                .push(&skill.folder);
        }
        let mut changes = Vec::new();
        for skill in &catalog.skills {
            let folder = &skill.folder;
            if folder.starts_with(center) || skill.directory_kind != DirectoryKind::Normal {
                continue;
            }
            let Some(name) = folder.file_name() else {
                continue;
            };
            if !self
                .owner(skill)
                .is_some_and(|owner| include(skill, &self.directories[owner]))
            {
                continue;
            }
            let destination = center.join(name);
            let copy = |target: &Path| same_contents(folder, target).unwrap_or(false);
            let found = match fs::symlink_metadata(&destination) {
                Ok(_) if copy(&destination) => Ok((true, destination.clone())),
                Ok(_) => super::transfer::vacant(&destination).map(|target| (false, target)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(repository
                    .get(skill.hash.as_str())
                    .and_then(|folders| folders.iter().find(|target| copy(target)))
                    .map_or((false, destination.clone()), |target| {
                        (true, target.to_path_buf())
                    })),
                Err(error) => Err(error),
            };
            match found {
                Ok((false, target)) if self.blocked_destination(&target) => {}
                Ok((_, target)) => changes.push(SkillChange {
                    folder: folder.clone(),
                    target,
                }),
                Err(error) => warnings.push(format!("{}: {error}", destination.display())),
            }
        }
        changes
    }
}
