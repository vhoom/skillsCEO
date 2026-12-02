use super::discovery::skill_entries;
use crate::domain::catalog::{ScanResult, Skill, SkillRepository, SkillSource};
use crate::domain::directory::{DirectoryEntry, DirectoryKind};
use crate::domain::manual_skill::{MalformedSkill, ManualSkillCatalog};
use crate::domain::skill_index::{IndexedSkill, SkillLocation};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

/// 文件系统技能仓储。
pub struct FileSkillRepository<'a> {
    /// 仓库真实路径，仓库不可用时仅扫描普通来源。
    pub center: Option<&'a Path>,
}

/// 只提取初版需要的标准 frontmatter 字段，其余字段留给扩展。
#[derive(Deserialize)]
struct Frontmatter {
    /// 技能名，缺失或空白时报告文件错误。
    name: String,
    /// 技能描述，兼容没有 description 的文档。
    #[serde(default)]
    description: String,
}

impl SkillRepository for FileSkillRepository<'_> {
    /// 扫描配置目录。`directories` 为名称与路径列表。
    fn scan(&self, directories: &[DirectoryEntry]) -> ScanResult {
        let metadata = super::paths::data_directory()
            .and_then(|directory| super::manual_skills::ManualSkillStore::new(&directory).load());
        match metadata {
            Ok(metadata) => self.scan_with_metadata(directories, &metadata),
            Err(error) => {
                let mut result = self.scan_with_metadata(directories, &Default::default());
                result.warnings.push(format!("manual-skills.json: {error}"));
                result
            }
        }
    }
}

impl FileSkillRepository<'_> {
    /// 严格校验导入目录并跳过插件子目录。`roots` 为已选择的技能根目录。
    pub(super) fn scan_import_sources(&self, roots: &[PathBuf]) -> ScanResult {
        let directories: Vec<_> = roots
            .iter()
            .map(|path| DirectoryEntry::from_path(path))
            .collect();
        let mut scan = CatalogScan {
            exclude_plugins: true,
            ..Default::default()
        };
        for directory in &directories {
            scan.directory(
                Path::new(&directory.path),
                &directory.name,
                &DirectoryKind::Normal,
            );
        }
        scan.result
            .skills
            .sort_by_cached_key(|skill| skill.name.to_lowercase());
        scan.result
    }

    /// 按指定手动信息扫描。`directories` 为来源，`metadata` 为按内容摘要登记的信息。
    pub fn scan_with_metadata(
        &self,
        directories: &[DirectoryEntry],
        metadata: &ManualSkillCatalog,
    ) -> ScanResult {
        let mut scan = CatalogScan {
            center: self.center,
            center_entry: directories.first().map(|entry| Path::new(&entry.path)),
            manual_metadata: Some(metadata),
            ..Default::default()
        };
        for directory in directories {
            scan.directory(
                Path::new(&directory.path),
                &directory.name,
                &DirectoryKind::Normal,
            );
        }
        scan.result
            .skills
            .sort_by_cached_key(|skill| skill.name.to_lowercase());
        scan.result
            .malformed_skills
            .sort_by(|left, right| left.path.cmp(&right.path));
        scan.result
    }
}

#[derive(Default)]
struct CatalogScan<'a> {
    /// 是否跳过插件子目录。
    exclude_plugins: bool,
    center: Option<&'a Path>,
    center_entry: Option<&'a Path>,
    visited_paths: HashSet<PathBuf>,
    ancestors: HashSet<PathBuf>,
    files: HashMap<PathBuf, usize>,
    manual_metadata: Option<&'a ManualSkillCatalog>,
    rejected_files: HashSet<PathBuf>,
    result: ScanResult,
}

impl CatalogScan<'_> {
    /// 扫描目录。`path` 为目录，`source` 为来源名，`inherited_kind` 为父目录链接类型。
    fn directory(&mut self, path: &Path, source: &str, inherited_kind: &DirectoryKind) {
        let canonical = match fs::canonicalize(path) {
            Ok(path) => path,
            Err(error) => {
                self.warning(path, error);
                return;
            }
        };
        if self.ancestors.contains(&canonical) || !self.visited_paths.insert(path.into()) {
            return;
        }
        self.ancestors.insert(canonical.clone());
        self.children(path, &canonical, source, inherited_kind);
        self.ancestors.remove(&canonical);
    }

    /// 扫描子项。`path` 为出现路径，`canonical` 为真实目录，`source` 为配置来源，`inherited_kind` 为上层链接类型。
    fn children(
        &mut self,
        path: &Path,
        canonical: &Path,
        source: &str,
        inherited_kind: &DirectoryKind,
    ) {
        let local_kind = super::directories::kind(path);
        let kind = match &local_kind {
            Ok(DirectoryKind::Normal) => inherited_kind,
            Ok(kind) => kind,
            Err(error) => {
                self.warning(path, error);
                return;
            }
        };
        let entries = match skill_entries(path) {
            Ok(entries) => entries,
            Err(error) => {
                self.warning(path, error);
                return;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    self.warning(path, error);
                    continue;
                }
            };
            let child = entry.path();
            let file_type = match entry.file_type() {
                Ok(file_type) if file_type.is_symlink() => match fs::metadata(&child) {
                    Ok(metadata) => metadata.file_type(),
                    Err(error) => {
                        self.warning(&child, error);
                        continue;
                    }
                },
                Ok(file_type) => file_type,
                Err(error) => {
                    self.warning(&child, error);
                    continue;
                }
            };
            if file_type.is_dir()
                && !(self.exclude_plugins
                    && (entry.file_name().eq_ignore_ascii_case("plugins")
                        || entry.file_name().eq_ignore_ascii_case("plugin")))
                && !entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".skillsceo-moving-")
                && !matches!(
                    entry.file_name().to_str(),
                    Some(".git" | "node_modules" | "target")
                )
            {
                self.directory(&child, source, kind);
            } else if file_type.is_file() && entry.file_name().eq_ignore_ascii_case("SKILL.md") {
                let junction_target = match (&local_kind, inherited_kind) {
                    (Ok(DirectoryKind::Junction(target)), DirectoryKind::Normal) => {
                        Some(target.as_path())
                    }
                    _ => None,
                };
                self.skill(&child, canonical, source, kind, junction_target);
            }
        }
    }

    /// 读取技能并去重。`path` 为文档，`folder` 为真实父目录，`source` 为来源，`inherited_kind` 为目录链接类型，`junction_target` 为直接联接的目标。
    fn skill(
        &mut self,
        path: &Path,
        folder: &Path,
        source: &str,
        inherited_kind: &DirectoryKind,
        junction_target: Option<&Path>,
    ) {
        let kind = match super::directories::kind(path) {
            Ok(DirectoryKind::Normal) => inherited_kind.clone(),
            Ok(kind) => kind,
            Err(error) => {
                self.warning(path, error);
                return;
            }
        };
        let canonical = match path.canonicalize() {
            Ok(real) => real,
            Err(error) => {
                self.warning(path, error);
                return;
            }
        };
        let managed = self
            .center
            .is_some_and(|center| super::paths::contains_skill(center, folder, &canonical));
        let index = if let Some(&index) = self.files.get(&canonical) {
            index
        } else {
            if self.exclude_plugins
                && let Err(error) = validate_import_document(path)
            {
                self.warning(path, error);
                return;
            }
            let primary = if managed {
                SkillSource::Repository
            } else {
                SkillSource::Directory(source.into())
            };
            let skill = match read_skill(
                path,
                &canonical,
                folder,
                primary,
                kind.clone(),
                self.manual_metadata,
            ) {
                Ok(skill) => skill,
                Err(SkillReadError::File(error)) => {
                    self.warning(path, error);
                    return;
                }
                Err(SkillReadError::Metadata {
                    markdown,
                    hash,
                    error,
                }) => {
                    if self.rejected_files.insert(canonical.clone()) {
                        let malformed = MalformedSkill {
                            path: path.into(),
                            hash,
                            markdown: markdown.into(),
                            error,
                        };
                        self.result.warnings.push(malformed.warning());
                        self.result.malformed_skills.push(malformed);
                    }
                    return;
                }
            };
            let index = self.result.skills.len();
            self.files.insert(canonical, index);
            self.result.skills.push(skill);
            index
        };
        let skill = &self.result.skills[index];
        let record = self
            .result
            .index
            .by_sha256
            .entry(skill.hash.clone())
            .or_insert_with(|| IndexedSkill {
                name: skill.name.clone(),
                locations: Default::default(),
            });
        let source = if managed && self.center_entry.is_some_and(|root| path.starts_with(root)) {
            SkillSource::Repository
        } else {
            SkillSource::Directory(source.into())
        };
        record.locations.insert(
            path.into(),
            SkillLocation {
                source,
                kind,
                junction_target: junction_target.map(Path::to_owned),
            },
        );
    }

    /// 记录读取错误。`path` 为错误路径，`error` 为错误内容。
    fn warning(&mut self, path: &Path, error: impl std::fmt::Display) {
        self.result
            .warnings
            .push(format!("{}: {error}", path.display()));
    }
}

/// 技能读取失败的文件错误或可手动补全的元数据错误。
enum SkillReadError {
    File(String),
    Metadata {
        markdown: String,
        hash: String,
        error: String,
    },
}

/// 读取技能文档。`path` 为入口，`canonical` 为真实文件，`folder` 为目录，`source` 为来源，`directory_kind` 为链接类型，`manual` 为手动信息。
fn read_skill(
    path: &Path,
    canonical: &Path,
    folder: &Path,
    source: SkillSource,
    directory_kind: DirectoryKind,
    manual: Option<&ManualSkillCatalog>,
) -> Result<Skill, SkillReadError> {
    let markdown =
        fs::read_to_string(path).map_err(|error| SkillReadError::File(error.to_string()))?;
    let hash = document_hash(markdown.as_bytes());
    let metadata = match read_metadata(&markdown) {
        Ok(metadata) => metadata,
        Err(error) => {
            if let Some(metadata) = manual
                .and_then(|catalog| catalog.get(&hash))
                .filter(|metadata| metadata.is_complete())
            {
                Frontmatter {
                    name: metadata.name.clone(),
                    description: metadata.description.clone(),
                }
            } else {
                return Err(SkillReadError::Metadata {
                    markdown,
                    hash,
                    error,
                });
            }
        }
    };
    Ok(Skill {
        id: canonical.to_string_lossy().into_owned(),
        hash,
        name: metadata.name.trim().into(),
        description: metadata.description.trim().into(),
        source,
        directory_kind,
        path: path.into(),
        folder: folder.into(),
        markdown: markdown.into(),
    })
}

/// 提取并解析入口开头的 YAML 映射。`markdown` 为完整原文。
fn read_header(markdown: &str) -> Result<serde_yaml::Value, String> {
    let normalized = markdown
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n");
    let mut lines = normalized.lines();
    if lines.next() != Some("---") {
        return Err("missing YAML frontmatter".into());
    }
    let mut yaml = String::new();
    let mut closed = false;
    for line in lines {
        if line == "---" || line == "..." {
            closed = true;
            break;
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    if !closed {
        return Err("unclosed YAML frontmatter".into());
    }
    serde_yaml::from_str(&yaml).map_err(|error| error.to_string())
}

/// 解析技能入口的元数据。`markdown` 为完整原文。
fn read_metadata(markdown: &str) -> Result<Frontmatter, String> {
    let metadata: Frontmatter =
        serde_yaml::from_value(read_header(markdown)?).map_err(|error| error.to_string())?;
    if metadata.name.trim().is_empty() {
        return Err("empty skill name".into());
    }
    Ok(metadata)
}

/// 校验导入入口的原始 frontmatter，禁止使用手动补全数据。`path` 为技能入口文档，返回原文字节摘要。
pub(super) fn validate_import_document(path: &Path) -> Result<String, String> {
    let markdown = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let header = read_header(&markdown)?;
    for field in ["name", "description"] {
        if !header
            .get(field)
            .and_then(serde_yaml::Value::as_str)
            .is_some_and(|value| !value.trim().is_empty())
        {
            return Err(format!("{field} must be a non-empty YAML string"));
        }
    }
    Ok(document_hash(markdown.as_bytes()))
}

/// 计算技能文档的 SHA-256。 `bytes` 为文件原始内容。
pub(super) fn document_hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
