use crate::{
    domain::{catalog::SkillRepository, directory::DirectoryEntry},
    infrastructure::{
        files::FileSkillRepository,
        installation::{InstallError, InstallOutcome, copy_directory, same_contents, skill_source},
    },
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

/// 一份待导入来源及其已识别技能。
pub struct PreparedPackage {
    /// 来源目录名或压缩包名。
    pub name: String,
    /// 来源中通过仓库扫描器识别的技能。
    pub skills: Vec<PreparedSkill>,
    /// 来源扫描或解压时遇到的问题。
    pub warnings: Vec<String>,
    /// 压缩包解压结果的生命周期。
    _archive: Option<TempDir>,
}

/// 一份待复制技能的摘要和入口文档路径。
pub struct PreparedSkill {
    /// 技能文档中的显示名称。
    pub name: String,
    /// 技能文档内容摘要。
    pub hash: String,
    /// 技能入口文档路径。
    pub document: PathBuf,
}

/// 一份来源的复制结果。
pub struct PackageResult {
    /// 来源目录名或压缩包名。
    pub name: String,
    /// 导入前识别到的技能数量。
    pub discovered: usize,
    /// 解压或扫描时遇到的问题。
    pub warnings: Vec<String>,
    /// 每个技能对应的仓库复制结果。
    pub skills: Vec<SkillResult>,
}

/// 单个技能复制后的结果。
pub struct SkillResult {
    /// 待复制技能的识别信息。
    pub skill: PreparedSkill,
    /// 仓库中的添加状态。
    pub result: Result<InstallOutcome, InstallError>,
}

/// 解析路径并扫描其中的技能。`path` 为文件夹或 ZIP 压缩包。
pub fn prepare(path: &Path) -> PreparedPackage {
    let name = package_name(path);
    if path.is_dir() {
        return scan_package(path, name, None);
    }
    if !is_zip(path) {
        return PreparedPackage {
            name,
            skills: Vec::new(),
            warnings: vec![format!("Unsupported import source: {}", path.display())],
            _archive: None,
        };
    }
    let archive = match tempfile::tempdir() {
        Ok(directory) => directory,
        Err(error) => {
            return PreparedPackage {
                name,
                skills: Vec::new(),
                warnings: vec![format!("{}: {error}", path.display())],
                _archive: None,
            };
        }
    };
    let extracted = extract_archive(path, archive.path());
    if let Err(error) = extracted {
        return PreparedPackage {
            name,
            skills: Vec::new(),
            warnings: vec![format!("{}: {error}", path.display())],
            _archive: Some(archive),
        };
    }
    let root = archive.path().to_owned();
    scan_package(&root, name, Some(archive))
}

/// 将已确认的技能复制到仓库。`document` 为入口文件，`center` 为仓库根目录。
pub fn copy_to_repository(document: &Path, center: &Path) -> Result<InstallOutcome, InstallError> {
    let (folder, source) = skill_source(document)?;
    let destination = center.join(folder);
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
    if center.starts_with(&source) {
        return Err(io::Error::other("Repository must be outside the source skill folder").into());
    }
    copy_directory(&source, &destination)?;
    Ok(InstallOutcome::Added(destination))
}

/// 保留与仓库扫描相同的入口识别规则。`root` 为解压根目录或来源文件夹。
fn scan_package(root: &Path, name: String, archive: Option<TempDir>) -> PreparedPackage {
    let scan = FileSkillRepository { center: None }.scan(&[DirectoryEntry::from_path(root)]);
    PreparedPackage {
        name,
        skills: scan
            .skills
            .into_iter()
            .map(|skill| PreparedSkill {
                name: skill.name,
                hash: skill.hash,
                document: skill.path,
            })
            .collect(),
        warnings: scan.warnings,
        _archive: archive,
    }
}

/// 解压 ZIP 内容。`path` 为压缩包，`destination` 为隔离的临时目录。
fn extract_archive(path: &Path, destination: &Path) -> io::Result<()> {
    let file = fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(io::Error::other)?;
    archive.extract(destination).map_err(io::Error::other)
}

/// 读取文件夹名或压缩包主文件名。`path` 为来源路径。
fn package_name(path: &Path) -> String {
    let name = if is_zip(path) {
        path.file_stem()
    } else {
        path.file_name()
    };
    name.map(|value| value.to_string_lossy().into_owned())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// 判断路径是否为 ZIP 压缩包。`path` 为来源路径。
fn is_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
}

/// 保存一份来源的技能扫描和问题。`path` 为被拖入的目录或压缩包。
pub fn prepare_package(path: PathBuf) -> PreparedPackage {
    prepare(&path)
}

/// 将来源中的技能依次复制到仓库。`package` 为已确认来源，`center` 为仓库根目录。
pub fn import_package(package: PreparedPackage, center: &Path) -> PackageResult {
    let discovered = package.skills.len();
    PackageResult {
        name: package.name,
        discovered,
        warnings: package.warnings,
        skills: package
            .skills
            .into_iter()
            .map(|skill| SkillResult {
                result: copy_to_repository(&skill.document, center),
                skill,
            })
            .collect(),
    }
}
