use crate::{
    domain::catalog::ScanResult,
    infrastructure::{
        files::FileSkillRepository,
        installation::{InstallError, InstallOutcome},
    },
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

mod analysis;
mod snapshot;
mod sources;
mod transaction;
pub use analysis::ImportAnalysis;
use analysis::ImportAnalyzer;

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
    /// 识别时的源目录内容，用于写入前核对。
    source_snapshot: snapshot::Tree,
    /// 识别时允许覆盖的目标内容。
    target_snapshot: Option<snapshot::Tree>,
    /// 识别时仓库根目录解析后的路径。
    repository: PathBuf,
    /// 技能文档中的显示名称。
    pub name: String,
    /// 技能文档内容摘要。
    pub hash: String,
    /// 技能入口文档路径。
    pub document: PathBuf,
    /// 确认前对仓库和本批次目标的核对结果。
    pub analysis: ImportAnalysis,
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

/// 解析路径并扫描其中的技能。`path` 为文件夹或 ZIP 压缩包，`analyzer` 为批次目标核对器。
fn prepare(path: &Path, analyzer: &mut ImportAnalyzer<'_>) -> PreparedPackage {
    let name = package_name(path);
    if path.is_dir() {
        return scan_package(path, name, None, analyzer);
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
    scan_package(&root, name, Some(archive), analyzer)
}

/// 扫描技能并核对目标。`root` 为来源根目录，`name` 为包名，`archive` 持有解压目录，`analyzer` 为批次核对器。
fn scan_package(
    root: &Path,
    name: String,
    archive: Option<TempDir>,
    analyzer: &mut ImportAnalyzer<'_>,
) -> PreparedPackage {
    let mut warnings = Vec::new();
    let sources = sources::select(root, &mut warnings);
    let mut scan = scan_sources(&sources.primary);
    if scan.skills.is_empty() {
        warnings.extend(scan.warnings);
        scan = scan_sources(&sources.fallback);
    }
    warnings.extend(scan.warnings);
    let skills = scan
        .skills
        .into_iter()
        .filter_map(|skill| {
            let source_snapshot = match snapshot::capture(skill.path.parent()?) {
                Ok(snapshot) => snapshot,
                Err(error) => {
                    warnings.push(format!("{}: {error}", skill.path.display()));
                    return None;
                }
            };
            let analysis = analyzer.analyze(&skill.path);
            let target_snapshot = if let ImportAnalysis::Replace(target) = &analysis {
                match snapshot::capture(target) {
                    Ok(snapshot) => Some(snapshot),
                    Err(error) => {
                        warnings.push(format!("{}: {error}", target.display()));
                        return None;
                    }
                }
            } else {
                None
            };
            Some(PreparedSkill {
                name: skill.name,
                hash: skill.hash,
                document: skill.path,
                analysis,
                source_snapshot,
                target_snapshot,
                repository: match crate::infrastructure::paths::resolve_directory(analyzer.center())
                {
                    Ok(path) => path,
                    Err(error) => {
                        warnings.push(error.to_string());
                        return None;
                    }
                },
            })
        })
        .collect();
    PreparedPackage {
        name,
        skills,
        warnings,
        _archive: archive,
    }
}

/// 扫描选定来源并排除嵌套插件目录。`roots` 为技能来源根目录。
fn scan_sources(roots: &[PathBuf]) -> ScanResult {
    FileSkillRepository { center: None }.scan_import_sources(roots)
}

/// 单个压缩包允许的条目数。
const ARCHIVE_ENTRY_LIMIT: usize = 10_000;
/// 单个压缩包允许解压的总字节数。
const ARCHIVE_SIZE_LIMIT: u64 = 1 << 30;

/// 解压 ZIP 内容，拒绝链接、越界路径和超限内容。`path` 为压缩包，`destination` 为隔离的临时目录。
fn extract_archive(path: &Path, destination: &Path) -> io::Result<()> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path)?).map_err(io::Error::other)?;
    if archive.len() > ARCHIVE_ENTRY_LIMIT {
        return Err(io::Error::other(format!(
            "Archive has more than {ARCHIVE_ENTRY_LIMIT} entries"
        )));
    }
    let mut remaining = ARCHIVE_SIZE_LIMIT;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(io::Error::other)?;
        if entry.is_symlink() {
            return Err(io::Error::other(format!(
                "Archive links are not supported: {}",
                entry.name()
            )));
        }
        let relative = entry
            .enclosed_name()
            .ok_or_else(|| io::Error::other(format!("Unsafe archive path: {}", entry.name())))?;
        let target = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output = fs::File::create(&target)?;
        let written = io::copy(&mut io::Read::take(&mut entry, remaining + 1), &mut output)?;
        if written > remaining {
            return Err(io::Error::other(format!(
                "Archive expands beyond {} MiB",
                ARCHIVE_SIZE_LIMIT >> 20
            )));
        }
        remaining -= written;
    }
    Ok(())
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

/// 按导入顺序扫描来源并分析目标。`paths` 为目录或压缩包，`center` 为仓库根目录，`overwrite` 表示允许覆盖同名技能。
pub fn prepare_packages(
    paths: Vec<PathBuf>,
    center: &Path,
    overwrite: bool,
) -> Vec<PreparedPackage> {
    let mut analyzer = ImportAnalyzer::new(center, overwrite);
    paths
        .into_iter()
        .map(|path| prepare(&path, &mut analyzer))
        .collect()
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
                result: transaction::install(&skill, center),
                skill,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::extract_archive;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    /// 生成测试压缩包。`build` 写入条目。
    fn archive(build: impl FnOnce(&mut zip::ZipWriter<std::fs::File>)) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut writer = zip::ZipWriter::new(file.reopen().unwrap());
        build(&mut writer);
        writer.finish().unwrap();
        file
    }

    #[test]
    fn extracts_regular_entries() {
        let zip = archive(|w| {
            w.start_file("demo/SKILL.md", SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"---\nname: demo\n---\n").unwrap();
        });
        let out = tempfile::tempdir().unwrap();
        extract_archive(zip.path(), out.path()).unwrap();
        assert!(out.path().join("demo/SKILL.md").is_file());
    }

    #[test]
    fn rejects_links_and_escaping_paths() {
        let link = archive(|w| {
            w.add_symlink("demo", "C:/Users", SimpleFileOptions::default())
                .unwrap();
        });
        let escape = archive(|w| {
            w.start_file("../escape.txt", SimpleFileOptions::default())
                .unwrap();
        });
        let out = tempfile::tempdir().unwrap();
        assert!(extract_archive(link.path(), out.path()).is_err());
        assert!(extract_archive(escape.path(), out.path()).is_err());
        assert!(!out.path().join("demo").exists());
        assert!(!out.path().parent().unwrap().join("escape.txt").exists());
    }
}
