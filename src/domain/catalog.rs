use super::directory::{DirectoryEntry, DirectoryKind, SkillOperation};
use super::locale::{Locale, Text};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc};

/// 仓库与普通目录使用独立的来源标识。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub enum SkillSource {
    Repository,
    Directory(String),
}

impl SkillSource {
    /// 返回来源支持的应用方式。`preferred` 为设置中的首选操作。
    pub fn operation(&self, preferred: SkillOperation) -> SkillOperation {
        match self {
            Self::Repository => preferred,
            Self::Directory(_) => SkillOperation::Copy,
        }
    }

    /// 返回技能来源标签。`locale` 为显示语言。
    pub fn label(&self, locale: Locale) -> &str {
        match self {
            Self::Repository => locale.text(Text::Repository),
            Self::Directory(name) => name,
        }
    }
}

/// 领域模型仅描述技能，不依赖 egui 或磁盘读取实现。
#[derive(Clone, Debug)]
pub struct Skill {
    /// 稳定标识，使用 SKILL.md 的完整路径避免同名技能冲突。
    pub id: String,
    /// 文档原始字节的 SHA-256 内容标识。
    pub hash: String,
    /// Frontmatter 中的技能名称。
    pub name: String,
    /// Frontmatter 中的用途描述。
    pub description: String,
    /// 技能的仓库或目录来源。
    pub source: SkillSource,
    /// 技能目录或文档的链接类型。
    pub directory_kind: DirectoryKind,
    /// 原始技能文件路径。
    pub path: PathBuf,
    /// 技能目录的真实路径。
    pub folder: PathBuf,
    /// 原始 Markdown，供详情面板阅读和复制。
    pub markdown: Arc<str>,
}

impl Skill {
    /// 判断技能是否属于列表来源。`directories` 为配置的技能根目录。
    pub fn in_directories(&self, directories: &[DirectoryEntry]) -> bool {
        directories
            .iter()
            .any(|dir| self.path.starts_with(&dir.path))
    }
}

/// 分组和标签共用的本地集合模型。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Collection {
    /// 用户设置的集合名称。
    pub name: String,
    /// 集合的简短说明。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// 集合内的技能稳定标识。
    pub skill_ids: Vec<String>,
}

/// 技能组名称允许的最大字符数。
pub const GROUP_NAME_LIMIT: usize = 50;

/// 仓储适配器的扫描结果，损坏文件不会阻断其他技能。
#[derive(Default)]
pub struct ScanResult {
    pub index: super::skill_index::SkillIndex,
    /// 成功读取的技能。
    pub skills: Vec<Skill>,
    /// 等待手动填写元数据的可读文档。
    pub malformed_skills: Vec<super::manual_skill::MalformedSkill>,
    /// 带路径的读取警告。
    pub warnings: Vec<String>,
}

/// 仓储端口，后续可替换为缓存、远程目录或数据库适配器。
pub trait SkillRepository {
    /// `directories` 为待扫描的根目录；返回去重后的目录快照。
    fn scan(&self, directories: &[DirectoryEntry]) -> ScanResult;
}
