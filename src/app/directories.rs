use super::{Dialog, SkillsCeoApp};
use crate::domain::{
    catalog::SkillSource,
    directory::{DirectoryNameError, DirectoryRole},
    locale::{Locale, Text},
};
use eframe::egui;
use std::path::{Path, PathBuf};

/// 目录名称编辑目标，以路径标识已有目录项。
#[derive(Clone)]
pub enum DirectoryNameTarget {
    /// 选定但尚未保存的 agent 目录。
    Add(PathBuf),
    /// 待重命名的配置路径。
    Rename(String),
}

/// 新增或重命名目录的临时表单。
#[derive(Clone)]
pub struct DirectoryNameForm {
    /// 目录用途，决定名称限制。
    pub role: DirectoryRole,
    /// 新增或重命名目标。
    pub target: DirectoryNameTarget,
    /// 名称编辑缓冲。
    pub name: String,
    /// 名称字段的校验错误。
    pub error: Option<DirectoryNameError>,
    /// 首帧是否聚焦名称字段。
    pub focus_name: bool,
}

/// 格式化名称校验消息。`locale` 为语言，`error` 为字段错误。
pub fn directory_name_error(locale: Locale, error: DirectoryNameError) -> String {
    match error {
        DirectoryNameError::Required => locale.text(Text::RequiredName).into(),
        DirectoryNameError::TooLong { limit } => locale
            .text(Text::NameTooLong)
            .replace("{limit}", &limit.to_string()),
    }
}

impl SkillsCeoApp {
    /// 处理选定目录。`role` 为用途，`path` 为选择结果，`context` 用于技能快照刷新。
    pub fn begin_add_directory(
        &mut self,
        role: DirectoryRole,
        path: &Path,
        context: &egui::Context,
    ) {
        match role {
            DirectoryRole::Skills => {
                self.add_directory(role, path, None, context);
            }
            DirectoryRole::Agents => {
                if self.directory_available(role, path) {
                    self.dialog = Some(Dialog::DirectoryName(DirectoryNameForm {
                        role,
                        target: DirectoryNameTarget::Add(path.into()),
                        name: String::new(),
                        error: None,
                        focus_name: true,
                    }));
                }
            }
        }
    }

    /// 打开名称编辑。`role` 为用途，`path` 为配置路径。
    pub fn begin_rename_directory(&mut self, role: DirectoryRole, path: &str) {
        if self.is_file_operation_running() {
            return;
        }
        if let Some(entry) = self
            .preferences
            .directories(role)
            .iter()
            .find(|entry| entry.path == path)
        {
            self.dialog = Some(Dialog::DirectoryName(DirectoryNameForm {
                role,
                target: DirectoryNameTarget::Rename(entry.path.clone()),
                name: entry.name.clone(),
                error: None,
                focus_name: true,
            }));
        }
    }

    /// 添加目录。`role` 为用途，`path` 为目录，`name` 为手动名称，`context` 为刷新上下文；返回是否保存成功。
    pub fn add_directory(
        &mut self,
        role: DirectoryRole,
        path: &Path,
        name: Option<&str>,
        context: &egui::Context,
    ) -> bool {
        let entry = match role.create_entry(path, name) {
            Ok(entry) => entry,
            Err(error) => {
                self.notify(directory_name_error(self.preferences.locale, error), true);
                return false;
            }
        };
        if !self.directory_available(role, path) {
            return false;
        }
        self.preferences.directories_mut(role).push(entry);
        if !self.save() {
            self.preferences.directories_mut(role).pop();
            return false;
        }
        self.refresh(context);
        true
    }

    /// 保存显示名称。`role` 为用途，`path` 为配置路径，`name` 为新名称，`context` 用于刷新索引。
    pub fn rename_directory(
        &mut self,
        role: DirectoryRole,
        path: &str,
        name: &str,
        context: &egui::Context,
    ) -> bool {
        if self.is_file_operation_running() {
            return false;
        }
        let name = match role.validate_name(name) {
            Ok(name) => name,
            Err(error) => {
                self.notify(directory_name_error(self.preferences.locale, error), true);
                return false;
            }
        };
        let Some(index) = self
            .preferences
            .directories(role)
            .iter()
            .position(|entry| entry.path == path)
        else {
            self.notify(self.text(Text::DirectoryEntryMissing).into(), true);
            return false;
        };
        let previous = self.preferences.directories(role)[index].name.clone();
        if previous == name {
            return true;
        }
        self.preferences.directories_mut(role)[index].name = name.clone();
        if !self.save() {
            self.preferences.directories_mut(role)[index].name = previous;
            return false;
        }
        if role == DirectoryRole::Skills {
            for skill in &mut self.skills {
                if let SkillSource::Directory(source) = &mut skill.source
                    && *source == previous
                    && skill.path.starts_with(path)
                {
                    source.clone_from(&name);
                }
            }
            if self.source_filter.as_ref() == Some(&SkillSource::Directory(previous)) {
                self.source_filter = Some(SkillSource::Directory(name));
            }
        }
        self.refresh(context);
        true
    }

    /// 检查选定目录是否可添加。`role` 为用途，`path` 为绝对目录路径。
    fn directory_available(&mut self, role: DirectoryRole, path: &Path) -> bool {
        if self.is_file_operation_running() {
            return false;
        }
        if !path.is_absolute() || !path.is_dir() {
            self.notify(self.text(Text::InvalidPath).into(), true);
            return false;
        }
        let canonical = match std::fs::canonicalize(path) {
            Ok(path) => path,
            Err(error) => {
                self.notify(format!("{}: {error}", self.text(Text::InvalidPath)), true);
                return false;
            }
        };
        if self.preferences.directories(role).iter().any(|entry| {
            std::fs::canonicalize(&entry.path).is_ok_and(|existing| existing == canonical)
        }) {
            self.notify(self.text(Text::Duplicate).into(), true);
            return false;
        }
        true
    }

    /// 移除目录。`role` 为用途，`index` 为列表位置，`context` 为刷新上下文。
    pub(super) fn remove_directory(
        &mut self,
        role: DirectoryRole,
        index: usize,
        context: &egui::Context,
    ) {
        if self.is_busy() || index >= self.preferences.directories(role).len() {
            return;
        }
        if role == DirectoryRole::Skills && index == 0 {
            return;
        }
        let removed = self.preferences.directories_mut(role).remove(index);
        if !self.save() {
            self.preferences
                .directories_mut(role)
                .insert(index, removed);
            return;
        }
        self.refresh(context);
    }
}
