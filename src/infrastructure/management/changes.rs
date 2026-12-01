use super::MoveSources;
use crate::{
    domain::{catalog::ScanResult, directory::DirectoryKind},
    infrastructure::installation::same_contents,
};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

/// 一次扫描中待处理的技能目录和文档内容标识。
#[derive(Clone)]
pub struct SkillChange {
    /// 来源中的真实技能目录。
    pub folder: PathBuf,
    /// 仓库中的移入位置或已有的相同副本。
    pub target: PathBuf,
    hash: String,
    /// 与上次检测相比文档内容是否变化。
    pub updated: bool,
}

/// 一个受管目录待移入、仓库已有相同副本的技能和读取错误。
#[derive(Clone, Default)]
pub struct DirectoryChanges {
    pub pending: Vec<SkillChange>,
    pub duplicates: Vec<SkillChange>,
    pub errors: Vec<String>,
}

impl DirectoryChanges {
    /// 判断是否有可整理的技能。
    pub fn has_work(&self) -> bool {
        !self.pending.is_empty() || !self.duplicates.is_empty()
    }

    /// 标识同一目录中文档有更新的技能。`previous` 为上次检测结果。
    pub fn mark_updates(&mut self, previous: &Self) {
        let known: HashMap<_, _> = previous
            .pending
            .iter()
            .chain(&previous.duplicates)
            .map(|item| (&item.folder, item))
            .collect();
        for item in self.pending.iter_mut().chain(&mut self.duplicates) {
            item.updated = known
                .get(&item.folder)
                .is_some_and(|prior| prior.updated || prior.hash != item.hash);
        }
    }
}

impl MoveSources {
    /// 检测已管理目录并记录读取错误。`catalog` 为扫描结果，`real_center` 为仓库路径的解析结果。
    pub(super) fn detect(&mut self, catalog: &mut ScanResult, real_center: &io::Result<PathBuf>) {
        if !self.directories.iter().any(|dir| dir.entry.move_to_center) {
            return;
        }
        let ready = match real_center {
            Ok(center) => self
                .protect_agent_links()
                .map(|()| center)
                .map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        match ready {
            Ok(center) => self.inspect(catalog, center),
            Err(message) => {
                for dir in self
                    .directories
                    .iter_mut()
                    .filter(|dir| dir.entry.move_to_center)
                {
                    dir.changes = DirectoryChanges::default();
                    dir.changes.errors.push(message.clone());
                }
                catalog.warnings.push(message);
            }
        }
    }

    /// 按所属目录统计可移动项与冲突。`catalog` 为当前扫描，`center` 为仓库真实路径。
    fn inspect(&mut self, catalog: &ScanResult, center: &Path) {
        for dir in &mut self.directories {
            dir.changes = DirectoryChanges::default();
            if dir.entry.move_to_center {
                dir.changes.errors.extend(
                    catalog
                        .warnings
                        .iter()
                        .filter(|warning| {
                            warning.split_once(": ").is_some_and(|(path, _)| {
                                Path::new(path).starts_with(&dir.entry.path)
                            })
                        })
                        .cloned(),
                );
            }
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
        for skill in &catalog.skills {
            let folder = &skill.folder;
            if folder.starts_with(center) || skill.directory_kind != DirectoryKind::Normal {
                continue;
            }
            let Some(name) = folder.file_name() else {
                continue;
            };
            let destination = center.join(name);
            let Some(owner) = self.owner(skill) else {
                continue;
            };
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
            let (duplicate, target) = match found {
                Ok((false, target)) if self.blocked_destination(&target) => continue,
                Ok(found) => found,
                Err(error) => {
                    self.directories[owner]
                        .changes
                        .errors
                        .push(format!("{}: {error}", destination.display()));
                    continue;
                }
            };
            let changes = &mut self.directories[owner].changes;
            let list = if duplicate {
                &mut changes.duplicates
            } else {
                &mut changes.pending
            };
            list.push(SkillChange {
                folder: folder.clone(),
                target,
                hash: skill.hash.clone(),
                updated: false,
            });
        }
    }
}
