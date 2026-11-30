use super::{
    catalog::Collection,
    directory::{DirectoryEntry, DirectoryRole, SkillOperation},
    locale::Locale,
};
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

/// 外观选择与具体颜色解耦，由 UI 主题适配器应用。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    System,
}

impl Preferences {
    /// 收集需要转换为内容哈希的已有路径关联。
    pub fn stored_skill_ids(&self) -> Vec<String> {
        self.favorites
            .iter()
            .chain(
                self.groups
                    .iter()
                    .chain(&self.tags)
                    .flat_map(|collection| &collection.skill_ids),
            )
            .filter(|id| std::path::Path::new(id).is_absolute())
            .cloned()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect()
    }

    /// 更新技能路径关联。`relocations` 为旧标识到新标识的映射，返回是否发生变更。
    pub fn remap_skill_ids(&mut self, relocations: &HashMap<String, String>) -> bool {
        let mut changed = false;
        for ids in std::iter::once(&mut self.favorites).chain(
            self.groups
                .iter_mut()
                .chain(&mut self.tags)
                .map(|collection| &mut collection.skill_ids),
        ) {
            for id in ids.iter_mut() {
                if let Some(replacement) = relocations.get(id)
                    && id != replacement
                {
                    *id = replacement.clone();
                    changed = true;
                }
            }
            let mut seen = HashSet::new();
            let previous = ids.len();
            ids.retain(|id| seen.insert(id.clone()));
            changed |= previous != ids.len();
        }
        changed
    }

    /// 读取目录列表。`role` 为目录用途。
    pub fn directories(&self, role: DirectoryRole) -> &[DirectoryEntry] {
        match role {
            DirectoryRole::Skills => &self.skill_directories,
            DirectoryRole::Agents => &self.agent_directories,
        }
    }

    /// 修改目录列表。`role` 为目录用途。
    pub fn directories_mut(&mut self, role: DirectoryRole) -> &mut Vec<DirectoryEntry> {
        match role {
            DirectoryRole::Skills => &mut self.skill_directories,
            DirectoryRole::Agents => &mut self.agent_directories,
        }
    }
}

/// 唯一本地持久化模型；serde 默认值兼容后续增加设置。
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// 当前国家语言。
    pub locale: Locale,
    /// 当前主题策略。
    pub theme: ThemeMode,
    /// 用户确认的技能根目录。
    pub skill_directories: Vec<DirectoryEntry>,
    /// 添加技能时可选择的 agent 目标目录。
    pub agent_directories: Vec<DirectoryEntry>,
    /// 添加技能使用的首选操作，默认为链接。
    pub agent_skill_operation: SkillOperation,
    /// 已应用的默认目录版本。
    pub directory_defaults_version: u32,
    /// 收藏技能的稳定标识。
    pub favorites: Vec<String>,
    /// 技能组及成员。
    pub groups: Vec<Collection>,
    /// 标签及关联技能。
    pub tags: Vec<Collection>,
    /// 已登记的项目根目录。
    #[serde(deserialize_with = "registered_projects")]
    pub projects: Vec<Project>,
    /// 尚待转存为文本文件的提示词。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prompts: Vec<super::prompt::Prompt>,
}

/// 用户登记的本地项目。
#[derive(Clone, Serialize)]
pub struct Project {
    pub name: String,
    #[serde(rename = "project_root")]
    pub root: PathBuf,
}

/// 读取有绝对根路径的项目记录。`deserializer` 为项目列表读取器。
fn registered_projects<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<Project>, D::Error> {
    #[derive(Deserialize)]
    struct Entry {
        name: String,
        project_root: Option<PathBuf>,
    }
    Ok(Vec::<Entry>::deserialize(deserializer)?
        .into_iter()
        .filter_map(|entry| {
            let root = entry.project_root.filter(|root| root.is_absolute())?;
            Some(Project {
                name: entry.name,
                root,
            })
        })
        .collect())
}
