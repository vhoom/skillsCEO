use super::{CollectionKind, Dialog, SkillsCeoApp};
use crate::domain::{
    catalog::Skill,
    directory::{DirectoryEntry, DirectoryRole},
    locale::{Locale, Text},
};
use eframe::egui;
use std::sync::Arc;

/// 按名称、路径或内容哈希固定待确认的配置变更。
#[derive(Clone)]
pub enum PreferenceRemoval {
    Collection(CollectionKind, String),
    Members(CollectionKind, String, Arc<[String]>),
    Directory(DirectoryRole, DirectoryEntry),
    Favorite { hash: String, name: String },
}

impl PreferenceRemoval {
    /// 生成确认标题。`locale` 为显示语言。
    pub fn heading(&self, locale: Locale) -> String {
        let key = match self {
            Self::Collection(CollectionKind::Group, _) => Text::ConfirmRemoveGroup,
            Self::Collection(CollectionKind::Tag, _) => Text::ConfirmRemoveTag,
            Self::Members(kind, _, hashes) => {
                let key = match kind {
                    CollectionKind::Group => Text::ConfirmGroupMembers,
                    CollectionKind::Tag => Text::ConfirmTagMembers,
                };
                return locale
                    .text(key)
                    .replace("{count}", &hashes.len().to_string());
            }
            Self::Directory(..) => Text::ConfirmDirectoryRemoval,
            Self::Favorite { .. } => Text::ConfirmUnfavorite,
        };
        locale.text(key).into()
    }

    /// 返回本次确认的目标名称。
    pub fn name(&self) -> &str {
        match self {
            Self::Collection(_, name) | Self::Members(_, name, _) | Self::Favorite { name, .. } => {
                name
            }
            Self::Directory(_, entry) => &entry.name,
        }
    }
}

impl SkillsCeoApp {
    /// 确认移除整个集合。`kind` 为集合类型，`index` 为所选位置。
    pub fn confirm_collection_removal(&mut self, kind: CollectionKind, index: usize) {
        if let Some(collection) = self.collections(kind).get(index) {
            self.dialog = Some(Dialog::RemovePreference(PreferenceRemoval::Collection(
                kind,
                collection.name.clone(),
            )));
        }
    }

    /// 切换技能收藏，移除前请求确认。`skill` 为选中的技能。
    pub fn toggle_favorite(&mut self, skill: &Skill) {
        if self.preferences.favorites.contains(&skill.hash) {
            self.dialog = Some(Dialog::RemovePreference(PreferenceRemoval::Favorite {
                hash: skill.hash.clone(),
                name: skill.name.clone(),
            }));
        } else {
            self.preferences.favorites.push(skill.hash.clone());
            if !self.save() {
                self.preferences.favorites.pop();
            }
        }
    }

    /// 提交已经确认的移除。`removal` 为固定目标，`context` 用于目录变更后的刷新。
    pub fn apply_preference_removal(
        &mut self,
        removal: PreferenceRemoval,
        context: &egui::Context,
    ) {
        match removal {
            PreferenceRemoval::Collection(kind, name) => {
                if let Some(index) = self.collections(kind).iter().position(|c| c.name == name) {
                    self.remove_collection(kind, index);
                }
            }
            PreferenceRemoval::Members(kind, name, hashes) => {
                if let Some(index) = self.collections(kind).iter().position(|c| c.name == name) {
                    self.update_collection_members(kind, index, &hashes, false);
                }
            }
            PreferenceRemoval::Directory(role, entry) => {
                if let Some(index) = self
                    .preferences
                    .directories(role)
                    .iter()
                    .position(|d| d.path == entry.path)
                {
                    self.remove_directory(role, index, context);
                }
            }
            PreferenceRemoval::Favorite { hash, .. } => {
                if let Some(index) = self.preferences.favorites.iter().position(|id| *id == hash) {
                    self.preferences.favorites.remove(index);
                    if !self.save() {
                        self.preferences.favorites.insert(index, hash);
                    }
                }
            }
        }
    }
}
