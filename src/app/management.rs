use super::{Dialog, SkillsCeoApp, file_operations::Outcome};
use crate::{
    domain::locale::Text,
    infrastructure::management::{Collected, ManagedDirectory, MoveRequest, release_all},
};
use eframe::egui;
use std::{path::Path, sync::Arc, time::Duration};

const CHECK_INTERVAL: Duration = Duration::from_secs(60);

impl SkillsCeoApp {
    /// 取得目录的检测状态。`path` 为来源或 agent 的配置路径。
    pub fn managed_source(&self, path: &str) -> Option<&ManagedDirectory> {
        self.managed_directories
            .iter()
            .skip(1)
            .find(|dir| dir.has_path(path))
    }

    /// 返回纳入自动管理的目录。
    pub fn auto_managed(&self) -> impl Iterator<Item = &ManagedDirectory> {
        self.managed_directories
            .iter()
            .skip(1)
            .filter(|dir| dir.entry.move_to_center)
    }

    /// 切换目录的自动管理，开启后立即收纳一次。`path` 为配置路径，`context` 用于重新检测。
    pub fn toggle_management(&mut self, path: &str, context: &egui::Context) {
        if self.is_busy() {
            return;
        }
        let Some(source) = self.managed_source(path) else {
            return;
        };
        let enabled = !source.entry.move_to_center;
        let source = source.clone();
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
        if !self.save() {
            self.preferences.skill_directories = original_sources;
            self.preferences.agent_directories = original_agents;
        } else if enabled {
            self.collect(MoveRequest::Sources(vec![source.root]), context);
        } else {
            self.refresh(context);
        }
    }

    /// 对单个目录执行一次收纳。`root` 为真实来源根目录，`context` 为刷新上下文。
    pub fn collect_once(&mut self, root: &Path, context: &egui::Context) {
        self.collect(MoveRequest::Sources(vec![root.to_owned()]), context);
    }

    /// 收纳技能库中勾选的外部技能。`context` 为刷新上下文。
    pub fn move_selected_to_repository(&mut self, context: &egui::Context) {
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
            self.collect(MoveRequest::Selected(documents), context);
        }
    }

    /// 收纳检查窗口中的全部自动管理目录。`context` 为刷新上下文。
    pub fn collect_auto_managed(&mut self, context: &egui::Context) {
        self.dialog = None;
        self.collect(MoveRequest::Auto, context);
    }

    /// 在后台复制范围内的技能到仓库，完成后询问原目录的处理方式。`request` 为范围，`context` 为刷新上下文。
    fn collect(&mut self, request: MoveRequest, context: &egui::Context) {
        if self.load_error.is_some() || self.is_busy() || self.pending_release.is_some() {
            return;
        }
        #[cfg(feature = "ui-preview")]
        if self.preview.is_some() {
            return;
        }
        self.start_scan(Some(request), context);
    }

    /// 检测后打开变化窗口。`context` 为刷新上下文。
    pub fn check_changes(&mut self, context: &egui::Context) {
        self.show_changes_after_scan = true;
        self.refresh(context);
    }

    /// 每分钟自动收纳一次已纳入自动管理的目录。`context` 用于安排下次检测。
    pub(super) fn auto_collect(&mut self, context: &egui::Context) {
        if self.is_busy()
            || self.dialog.is_some()
            || self.pending_release.is_some()
            || !self.preferences.has_auto_managed()
        {
            return;
        }
        let wait = CHECK_INTERVAL.saturating_sub(self.last_scan.elapsed());
        if wait.is_zero() {
            self.collect(MoveRequest::Auto, context);
        } else {
            context.request_repaint_after(wait);
        }
    }

    /// 处理已收纳技能的原目录。`items` 为已复制并核对的技能，`link` 指定是否创建目录联接，`context` 为刷新上下文。
    pub fn release_collected(
        &mut self,
        items: Arc<[Collected]>,
        link: bool,
        context: &egui::Context,
    ) {
        self.dialog = None;
        if self.is_busy() {
            self.pending_release = Some(items);
            return;
        }
        self.start_operation(Text::ReleasingSkills, context, move || {
            Outcome::Release(release_all(&items, link))
        });
    }

    /// 在主弹窗空闲时询问原目录处理方式。
    pub(super) fn show_pending_release(&mut self) {
        if self.dialog.is_none()
            && !self.is_busy()
            && let Some(items) = self.pending_release.take()
        {
            self.dialog = Some(Dialog::ReleaseChoice(items));
        }
    }
}
