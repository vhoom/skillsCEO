use crate::domain::skill_index::SkillIndex;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// 持久化按内容哈希索引的扫描快照。
#[derive(Clone)]
pub struct SkillIndexStore(PathBuf);

impl SkillIndexStore {
    /// 定位索引文件。`directory` 为应用数据目录。
    pub fn new(directory: &Path) -> Self {
        Self(directory.join("skill-index.json"))
    }

    /// 读取最近的技能位置快照，首次使用时返回空索引。
    pub fn load(&self) -> io::Result<SkillIndex> {
        match fs::read(&self.0) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(SkillIndex::default()),
            Err(error) => Err(error),
        }
    }

    /// 原子替换变化的快照。`index` 为本次扫描的完整内容索引。
    pub fn save(&self, index: &SkillIndex) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(index)?;
        if fs::read(&self.0).is_ok_and(|previous| previous == bytes) {
            return Ok(());
        }
        super::atomic::write(&self.0, &bytes)
    }
}
