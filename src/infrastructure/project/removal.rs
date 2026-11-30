use crate::{
    domain::directory::DirectoryEntry,
    infrastructure::{
        management::{ManagedDirectory, MoveSources},
        removal::{Removal, RemovalError},
    },
};
use std::{
    io,
    path::{Path, PathBuf},
};

/// 固定项目内技能的删除范围。
#[derive(Clone)]
pub struct ProjectRemoval {
    /// 登记的项目根路径。
    pub root: PathBuf,
    /// 删除确认快照。
    pub location: Removal,
}

impl ProjectRemoval {
    /// 校验项目边界并准备删除。`root` 为项目，`document` 为入口，`hash` 为内容摘要。
    pub fn prepare(root: &Path, document: &Path, hash: &str) -> Result<Self, RemovalError> {
        let sources = sources(root)?;
        let location = Removal::prepare(document, hash, &sources)?;
        Ok(Self {
            root: root.into(),
            location,
        })
    }

    /// 复查范围后移除项目副本或链接。`peers` 为已知同内容位置。
    pub fn execute(&self, peers: &[PathBuf]) -> Result<(), RemovalError> {
        self.location.execute(&sources(&self.root)?, peers, false)
    }
}

/// 生成限定于项目 skills 的删除来源。`root` 为登记的项目根路径。
fn sources(root: &Path) -> Result<Vec<ManagedDirectory>, RemovalError> {
    let project = root.canonicalize()?;
    let skills = root.join("skills");
    let resolved = skills.canonicalize()?;
    if !resolved.starts_with(&project) || resolved == project {
        return Err(
            io::Error::other("Project skills directory points outside its project folder").into(),
        );
    }
    Ok(MoveSources::new(&[DirectoryEntry::from_path(&skills)], &[]).directories)
}
