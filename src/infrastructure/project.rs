use super::{
    files::FileSkillRepository,
    installation::{InstallError, InstallOutcome, copy_directory, same_contents, skill_source},
};
use crate::domain::{
    catalog::{ScanResult, SkillRepository},
    directory::DirectoryEntry,
};
use std::{fs, io, path::Path};

mod instructions;
mod removal;
pub use instructions::save as save_instructions;
pub use removal::ProjectRemoval;

/// 一次读取的项目技能和根目录指令。
pub struct ProjectContents {
    pub skills: ScanResult,
    pub instructions: io::Result<Option<String>>,
}

impl ProjectContents {
    /// 读取项目技能目录和指令正文。`root` 为登记的项目目录。
    pub fn read(root: &Path) -> io::Result<Self> {
        if !fs::metadata(root)?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        let skills_root = root.join("skills");
        let skills = match fs::symlink_metadata(&skills_root) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => ScanResult::default(),
            _ => FileSkillRepository { center: None }
                .scan(&[DirectoryEntry::from_path(&skills_root)]),
        };
        Ok(Self {
            skills,
            instructions: read_instructions(&root.join("AGENTS.md")),
        })
    }
}

/// 读取指令正文，区分未创建、空文件和读取失败。`path` 为指令文件路径。
fn read_instructions(path: &Path) -> io::Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
        Ok(_) => fs::read_to_string(path).map(Some),
    }
}

/// 将完整技能复制到项目内。`document` 为所选技能文档，`root` 为已登记的项目根目录。
pub fn copy_skill(document: &Path, root: &Path) -> Result<InstallOutcome, InstallError> {
    let (folder, source) = skill_source(document)?;
    let project = fs::canonicalize(root)?;
    let skills = project.join("skills");
    let resolved = super::paths::resolve_directory(&skills)?;
    if !resolved.starts_with(&project) || resolved == project {
        return Err(
            io::Error::other("Project skills directory points outside its project folder").into(),
        );
    }
    let destination = resolved.join(folder);
    match fs::symlink_metadata(&destination) {
        Ok(metadata) => {
            return if metadata.is_dir() && same_contents(&source, &destination)? {
                Ok(InstallOutcome::AlreadyPresent(destination))
            } else {
                Err(InstallError::DestinationExists(destination))
            };
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    if resolved.starts_with(&source) {
        return Err(io::Error::other("Destination must be outside the source skill folder").into());
    }
    match fs::create_dir(&skills) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.into()),
    }
    if skills.canonicalize()? != resolved {
        return Err(io::Error::other("Project skills directory changed during copy").into());
    }
    copy_directory(&source, &destination)?;
    Ok(InstallOutcome::Added(destination))
}
