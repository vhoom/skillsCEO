use super::MoveSources;
use crate::domain::catalog::ScanResult;
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

/// 一次扫描中待处理的技能目录和文档内容标识。
#[derive(Clone)]
pub struct SkillChange {
    pub folder: PathBuf,
    hash: String,
    pub updated: bool,
}

/// 一个受管目录等待移入的技能、仓库同名项和读取错误。
#[derive(Clone, Default)]
pub struct DirectoryChanges {
    pub pending: Vec<SkillChange>,
    pub conflicts: Vec<SkillChange>,
    pub errors: Vec<String>,
}

impl DirectoryChanges {
    /// 标识同一目录中文档有更新的技能。`previous` 为上次检测结果。
    pub fn mark_updates(&mut self, previous: &Self) {
        let known: HashMap<_, _> = previous
            .pending
            .iter()
            .chain(&previous.conflicts)
            .map(|item| (&item.folder, item))
            .collect();
        for item in self.pending.iter_mut().chain(&mut self.conflicts) {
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
        for skill in &catalog.skills {
            let folder = &skill.folder;
            if folder.starts_with(center) {
                continue;
            }
            let Some(name) = folder.file_name() else {
                continue;
            };
            let destination = center.join(name);
            let Some(owner) = self.owner(skill, &destination) else {
                continue;
            };
            let changes = &mut self.directories[owner].changes;
            let item = SkillChange {
                folder: folder.clone(),
                hash: skill.hash.clone(),
                updated: false,
            };
            match fs::symlink_metadata(&destination) {
                Ok(_) => changes.conflicts.push(item),
                Err(error) if error.kind() == io::ErrorKind::NotFound => changes.pending.push(item),
                Err(error) => changes
                    .errors
                    .push(format!("{}: {error}", destination.display())),
            }
        }
    }
}
