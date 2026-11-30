use super::{catalog::SkillSource, directory::DirectoryKind};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

/// 按 SKILL.md 原始字节的 SHA-256 保存技能及其出现位置。
#[derive(Default, Deserialize, Serialize)]
pub struct SkillIndex {
    pub by_sha256: BTreeMap<String, IndexedSkill>,
}

/// 一份技能文档可以出现在多个目录中。
#[derive(Deserialize, Serialize)]
pub struct IndexedSkill {
    pub name: String,
    pub locations: BTreeMap<PathBuf, SkillLocation>,
}

/// 扫描路径对应的来源和链接类型。
#[derive(Deserialize, Serialize)]
pub struct SkillLocation {
    pub source: SkillSource,
    pub kind: DirectoryKind,
    /// 技能目录本身是可独立移除的联接时，记录其目标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub junction_target: Option<PathBuf>,
}
