use super::defaults;
use crate::domain::preferences::Preferences;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// JSON 设置适配器；写入位置由 debug / release 数据目录策略决定。
pub struct PreferencesStore {
    /// 设置文件的固定路径。
    path: PathBuf,
}

impl PreferencesStore {
    /// `directory` 为模式策略解析出的唯一数据根目录。
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join("preferences.json"),
        }
    }

    /// 返回实际保存路径，供关于页展示，避免界面和存储位置不一致。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 读取设置并补齐默认目录。`center` 为置顶的技能中心。
    pub fn load(&self, center: &Path) -> Result<Preferences, String> {
        let mut preferences = if self.path.exists() {
            let json = fs::read_to_string(&self.path).map_err(|error| error.to_string())?;
            serde_json::from_str(&json).map_err(|error| error.to_string())?
        } else {
            Preferences::default()
        };
        let initialized = defaults::apply(&mut preferences)?;
        let pinned = defaults::pin_center(&mut preferences.skill_directories, center);
        if initialized || pinned {
            self.save(&preferences)?;
        }
        Ok(preferences)
    }

    /// `preferences` 为完整状态；先写临时文件再替换，避免写入中断截断旧文件。
    pub fn save(&self, preferences: &Preferences) -> Result<(), String> {
        let parent = self.path.parent().ok_or("invalid settings path")?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let json = serde_json::to_vec_pretty(preferences).map_err(|error| error.to_string())?;
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, json).map_err(|error| error.to_string())?;
        fs::rename(temporary, &self.path).map_err(|error| error.to_string())
    }
}
