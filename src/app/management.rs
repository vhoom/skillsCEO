use super::SkillsCeoApp;
use crate::infrastructure::management::{ManagedDirectory, MoveRequest};
use eframe::egui;
use std::{path::Path, time::Duration};

const CHECK_INTERVAL: Duration = Duration::from_secs(10);

impl SkillsCeoApp {
    /// 取得目录的管理状态。`path` 为来源或 agent 的配置路径。
    pub fn managed_source(&self, path: &str) -> Option<&ManagedDirectory> {
        self.managed_directories
            .iter()
            .skip(1)
            .find(|dir| dir.has_path(path))
    }

    /// 切换整个目录的管理状态。`path` 为配置路径，`context` 用于重新检测。
    pub fn toggle_management(&mut self, path: &str, context: &egui::Context) {
        if self.is_file_operation_running() || self.is_scanning() {
            return;
        }
        let Some(source) = self
            .managed_directories
            .iter()
            .skip(1)
            .find(|dir| dir.has_path(path))
        else {
            return;
        };
        let enabled = !source.entry.move_to_center;
        let original_sources = self.preferences.skill_directories.clone();
        let original_agents = self.preferences.agent_directories.clone();
        for entry in self
            .preferences
            .skill_directories
            .iter_mut()
            .skip(1)
            .chain(&mut self.preferences.agent_directories)
        {
            if source.has_path(&entry.path) {
                entry.move_to_center = enabled;
            }
        }
        if self.save() {
            self.refresh(context);
        } else {
            self.preferences.skill_directories = original_sources;
            self.preferences.agent_directories = original_agents;
        }
    }

    /// 将指定受管目录的待整理技能移入仓库。`root` 为真实来源根目录，`context` 为刷新上下文。
    pub fn move_managed_source(&mut self, root: &Path, context: &egui::Context) {
        if self.load_error.is_some() || self.is_scanning() || self.is_file_operation_running() {
            return;
        }
        #[cfg(feature = "ui-preview")]
        if self.preview.is_some() {
            return;
        }
        if self.managed_directories.iter().skip(1).any(|dir| {
            dir.root == root && dir.entry.move_to_center && !dir.changes.pending.is_empty()
        }) {
            self.start_scan(Some(MoveRequest::Source(root.to_owned())), context);
        }
    }

    /// 将当前勾选的外部技能移至仓库。`context` 为刷新上下文。
    pub fn move_selected_to_repository(&mut self, context: &egui::Context) {
        if self.load_error.is_some() || self.is_scanning() || self.is_file_operation_running() {
            return;
        }
        let documents: Vec<_> = self
            .selected_skills()
            .iter()
            .filter(|skill| {
                !matches!(
                    skill.source,
                    crate::domain::catalog::SkillSource::Repository
                )
            })
            .map(|skill| skill.path.clone())
            .collect();
        if !documents.is_empty() {
            self.start_scan(Some(MoveRequest::Selected(documents)), context);
        }
    }

    /// 在设置页定时检测目录变动。`context` 用于安排下次检测。
    pub fn check_managed_changes(&mut self, context: &egui::Context) {
        if self.is_scanning()
            || self.is_file_operation_running()
            || self.dialog.is_some()
            || !self
                .managed_directories
                .iter()
                .any(|dir| dir.entry.move_to_center)
        {
            return;
        }
        let wait = CHECK_INTERVAL.saturating_sub(self.last_scan.elapsed());
        if wait.is_zero() {
            self.refresh(context);
        } else {
            context.request_repaint_after(wait);
        }
    }
}
