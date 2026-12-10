use crate::domain::directory::{DirectoryEntry, SkillOperation};
mod contents;
mod destinations;
mod removal;
pub(super) use contents::same_contents;
use destinations::EntryState;
pub use destinations::{AgentDestinations, DestinationStatus, agent_slot};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

/// 后台技能添加结果。
#[derive(Debug)]
pub enum InstallOutcome {
    /// 新增技能的目标目录。
    Added(PathBuf),
    /// 目标已包含此技能。
    AlreadyPresent(PathBuf),
}

/// 文件操作错误，保留目标冲突类型供界面本地化。
#[derive(Debug)]
pub enum InstallError {
    /// 链接来源尚未纳入统一管理。
    LinkRequiresManaged,
    /// 已存在的同名目标路径。
    DestinationExists(PathBuf),
    /// 目标根目录位于源技能内部。
    InsideSource,
    /// 文件系统返回的错误。
    FileSystem(io::Error),
}

impl std::error::Error for InstallError {}

impl InstallError {
    /// 区分目标冲突与其他写入错误。`error` 为文件系统错误，`destination` 为要创建的路径。
    fn at_destination(error: io::Error, destination: &Path) -> Self {
        if error.kind() == io::ErrorKind::AlreadyExists {
            Self::DestinationExists(destination.into())
        } else {
            error.into()
        }
    }
}

impl From<io::Error> for InstallError {
    /// 封装文件错误。`error` 为底层错误。
    fn from(error: io::Error) -> Self {
        Self::FileSystem(error)
    }
}

impl std::fmt::Display for InstallError {
    /// 格式化文件操作错误。`formatter` 为输出缓冲。
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LinkRequiresManaged => {
                formatter.write_str("Only managed skills can be linked to an agent")
            }
            Self::DestinationExists(path) => {
                write!(formatter, "Destination already exists: {}", path.display())
            }
            Self::InsideSource => formatter.write_str("Choose a folder outside the source skill"),
            Self::FileSystem(error) => error.fmt(formatter),
        }
    }
}

/// 文件系统安装适配器；操作策略不依赖图形界面。
pub struct FileSkillInstaller;

impl FileSkillInstaller {
    /// 添加完整技能目录。`document` 为技能文档，`agent` 为目标，`operation` 为添加方式，`center` 为统一管理仓库。
    pub fn install(
        &self,
        document: &Path,
        agent: &DirectoryEntry,
        operation: SkillOperation,
        center: &Path,
    ) -> Result<InstallOutcome, InstallError> {
        let (folder, source) = skill_source(document)?;
        let root = super::paths::resolve_directory(Path::new(&agent.path))?;
        let destination = root.join(folder);
        match destinations::inspect(&source, &destination)? {
            EntryState::Installed(_) | EntryState::Original => {
                return Ok(InstallOutcome::AlreadyPresent(destination));
            }
            EntryState::Conflict => return Err(InstallError::DestinationExists(destination)),
            EntryState::Vacant => {}
        }
        if operation == SkillOperation::Link
            && !super::paths::contains_skill(
                &center.canonicalize()?,
                &source,
                &document.canonicalize()?,
            )
        {
            return Err(InstallError::LinkRequiresManaged);
        }
        check_copy_root(&root, &source)?;
        fs::create_dir_all(&root)?;
        match operation {
            SkillOperation::Link => super::links::create(&source, &destination)?,
            SkillOperation::Copy => copy_directory(&source, &destination)?,
        }
        Ok(InstallOutcome::Added(destination))
    }
}

/// 将技能复制为独立目录。`document` 为技能入口，`root` 为用户选择的现有目录。
pub fn copy_to_folder(document: &Path, root: &Path) -> Result<InstallOutcome, InstallError> {
    let (folder, source) = skill_source(document)?;
    let root = root.canonicalize()?;
    check_copy_root(&root, &source)?;
    let destination = root.join(folder);
    match destinations::inspect(&source, &destination)? {
        EntryState::Vacant => {
            let temporary = tempfile::Builder::new()
                .prefix(".skillsceo-moving-copy-")
                .tempdir_in(&root)?;
            let staged = temporary.path().join("skill");
            copy_directory(&source, &staged)?;
            if !same_contents(&source, &staged)? {
                return Err(io::Error::other("Source skill changed during copy").into());
            }
            super::atomic::rename_directory(&staged, &destination)
                .map_err(|error| InstallError::at_destination(error, &destination))?;
            Ok(InstallOutcome::Added(destination))
        }
        EntryState::Original | EntryState::Installed(SkillOperation::Copy) => {
            Ok(InstallOutcome::AlreadyPresent(destination))
        }
        EntryState::Conflict | EntryState::Installed(SkillOperation::Link) => {
            Err(InstallError::DestinationExists(destination))
        }
    }
}

/// 检查目标是否落在源目录内部。`root` 和 `source` 分别为解析后的目标根和技能目录。
fn check_copy_root(root: &Path, source: &Path) -> Result<(), InstallError> {
    if root.starts_with(source) {
        Err(InstallError::InsideSource)
    } else {
        Ok(())
    }
}

/// 解析技能的入口目录名和真实来源。`document` 为所选技能文档。
pub(super) fn skill_source(document: &Path) -> io::Result<(&std::ffi::OsStr, PathBuf)> {
    let parent = document
        .parent()
        .ok_or_else(|| io::Error::other("Skill document has no parent directory"))?;
    let name = parent
        .file_name()
        .ok_or_else(|| io::Error::other("Skill folder has no name"))?;
    if !fs::metadata(document)?.is_file() {
        return Err(io::Error::other("Skill document is not a file"));
    }
    Ok((name, fs::canonicalize(parent)?))
}

/// 预留目标目录并复制完整内容。`source` 为真实源目录，`destination` 为尚不存在的目标。
pub(super) fn copy_directory(source: &Path, destination: &Path) -> Result<(), InstallError> {
    fs::create_dir(destination)
        .map_err(|error| InstallError::at_destination(error, destination))?;
    let result = destination
        .canonicalize()
        .and_then(|reserved| copy_contents(source, destination, &mut HashSet::from([reserved])));
    if let Err(error) = result {
        if let Err(cleanup) = fs::remove_dir_all(destination) {
            return Err(io::Error::other(format!(
                "{error}; cleanup failed at {}: {cleanup}",
                destination.display()
            ))
            .into());
        }
        return Err(error.into());
    }
    Ok(())
}

/// 复制目录内容并解引用文件链接。`source` 为源，`destination` 为空目标，`ancestors` 检测循环目录链接。
fn copy_contents(
    source: &Path,
    destination: &Path,
    ancestors: &mut HashSet<PathBuf>,
) -> io::Result<()> {
    let canonical = fs::canonicalize(source)?;
    if !ancestors.insert(canonical.clone()) {
        return Err(io::Error::other(format!(
            "Cyclic directory link: {}",
            source.display()
        )));
    }
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        let metadata = fs::metadata(&path)?;
        if metadata.is_dir() {
            fs::create_dir(&target)?;
            copy_contents(&path, &target, ancestors)?;
        } else if metadata.is_file() {
            fs::copy(&path, &target)?;
        } else {
            return Err(io::Error::other(format!(
                "Unsupported file: {}",
                path.display()
            )));
        }
    }
    ancestors.remove(&canonical);
    Ok(())
}
