use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

/// 按文档内容摘要保存的手动技能信息。
pub type ManualSkillCatalog = BTreeMap<String, ManualSkillMetadata>;

/// 用户从原文填写的技能元数据。
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct ManualSkillMetadata {
    /// 技能显示名称。
    pub name: String,
    /// 技能用途描述。
    pub description: String,
}

impl ManualSkillMetadata {
    /// 判断名称和描述是否均已填写。
    pub fn is_complete(&self) -> bool {
        !self.name.trim().is_empty() && !self.description.trim().is_empty()
    }
}

/// 可读取但元数据格式不合规的技能入口。
#[derive(Clone)]
pub struct MalformedSkill {
    /// 原始入口路径。
    pub path: PathBuf,
    /// 文档原始字节的内容摘要。
    pub hash: String,
    /// 可复制的完整原文。
    pub markdown: Arc<str>,
    /// 元数据解析错误。
    pub error: String,
}

impl MalformedSkill {
    /// 生成带路径的扫描提醒。
    pub fn warning(&self) -> String {
        format!("{}: {}", self.path.display(), self.error)
    }
}
