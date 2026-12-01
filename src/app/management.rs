use super::{Dialog, SkillsCeoApp, file_operations::Outcome};
use crate::{
    domain::locale::Text,
    infrastructure::{
        filesystem_watch::FilesystemWatch,
        management::{Collected, ManagedDirectory, MoveRequest, release_all},
    },
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

/// 目录变化停止后等待的时间，避免收纳写入中的技能。
const SETTLE: Duration = Duration::from_secs(2);
/// 监听全部生效时的完整校验间隔。
const VALIDATION_INTERVAL: Duration = Duration::from_secs(300);
/// 监听不可用或部分失败时的检测间隔。
const POLL_INTERVAL: Duration = Duration::from_secs(60);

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

    /// 切换目录的自动管理，开启后立即收纳一次并创建目录联接。`path` 为配置路径，`context` 用于重新检测。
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
            self.collect(MoveRequest::Sources(vec![source.root]), Some(true), context);
        } else {
            self.refresh(context);
        }
    }

    /// 对单个目录执行一次收纳，完成后询问原目录处理方式。`root` 为真实来源根目录，`context` 为刷新上下文。
    pub fn collect_once(&mut self, root: &Path, context: &egui::Context) {
        self.collect(MoveRequest::Sources(vec![root.to_owned()]), None, context);
    }

    /// 收纳技能库中勾选的外部技能，完成后询问原目录处理方式。`context` 为刷新上下文。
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
            self.collect(MoveRequest::Selected(documents), None, context);
        }
    }

    /// 在后台复制范围内的技能到仓库。`request` 为范围，`link` 为原目录处理方式（`None` 完成后询问），`context` 为刷新上下文。
    fn collect(&mut self, request: MoveRequest, link: Option<bool>, context: &egui::Context) {
        if self.load_error.is_some() || self.is_busy() || self.pending_release.is_some() {
            return;
        }
        #[cfg(feature = "ui-preview")]
        if self.preview.is_some() {
            return;
        }
        self.collect_link = link;
        self.start_scan(Some(request), context);
    }

    /// 创建目录监听器，事件到达时唤醒界面。`context` 为窗口。
    pub(super) fn start_watch(&mut self, context: &egui::Context) {
        #[cfg(feature = "ui-preview")]
        if self.preview.is_some() {
            return;
        }
        let context = context.clone();
        match FilesystemWatch::new(move || context.request_repaint()) {
            Ok(watch) => self.filesystem_watch = Some(watch),
            Err(error) => log::warn!("Filesystem watcher unavailable: {error}"),
        }
    }

    /// 按当前配置更新监听的来源、Agent 和仓库目录。
    pub(super) fn sync_watch(&mut self) {
        let Some(watch) = &mut self.filesystem_watch else {
            return;
        };
        let paths = self
            .preferences
            .skill_directories
            .iter()
            .chain(&self.preferences.agent_directories)
            .map(|entry| PathBuf::from(&entry.path))
            .chain([self.skills_center.clone()]);
        watch.sync(paths);
    }

    /// 记录监听到的目录变化。`context` 用于在变化稳定后唤醒。
    pub(super) fn poll_filesystem_watch(&mut self, context: &egui::Context) {
        if self
            .filesystem_watch
            .as_ref()
            .is_some_and(FilesystemWatch::changed)
        {
            self.watch_changed_at = Some(Instant::now());
            context.request_repaint_after(SETTLE);
        }
    }

    /// 目录变化稳定后或到达校验间隔时检测；有自动管理目录时收纳并创建目录联接。`context` 用于安排下次检测。
    pub(super) fn scheduled_scan(&mut self, context: &egui::Context) {
        #[cfg(feature = "ui-preview")]
        if self.preview.is_some() {
            return;
        }
        if self.is_busy() {
            return;
        }
        let interval = if self
            .filesystem_watch
            .as_ref()
            .is_some_and(FilesystemWatch::complete)
        {
            VALIDATION_INTERVAL
        } else {
            POLL_INTERVAL
        };
        let wait = match self.watch_changed_at {
            Some(at) => SETTLE.saturating_sub(at.elapsed()),
            None => interval.saturating_sub(self.last_scan.elapsed()),
        };
        if !wait.is_zero() {
            context.request_repaint_after(wait);
        } else if !self.preferences.has_auto_managed() || self.load_error.is_some() {
            self.refresh(context);
        } else if self.dialog.is_none() && self.pending_release.is_none() {
            self.collect(MoveRequest::Auto, Some(true), context);
        }
    }

    /// 处理已收纳技能的原目录。`items` 为已复制并核对的技能，`link` 指定是否创建目录联接，`context` 为刷新上下文。
    pub fn release_collected(
        &mut self,
        items: Arc<[Collected]>,
        link: bool,
        context: &egui::Context,
    ) {
        if matches!(self.dialog, Some(Dialog::ReleaseChoice(_))) {
            self.dialog = None;
        }
        if self.is_busy() {
            self.pending_release = Some((items, Some(link)));
            return;
        }
        self.start_operation(Text::ReleasingSkills, context, move || {
            Outcome::Release(release_all(&items, link))
        });
    }

    /// 空闲时处理排队的原目录，需询问的等主弹窗空闲再弹出。`context` 为刷新上下文。
    pub(super) fn show_pending_release(&mut self, context: &egui::Context) {
        if self.is_busy() {
            return;
        }
        match self.pending_release.take() {
            Some((items, Some(link))) => self.release_collected(items, link, context),
            Some((items, None)) if self.dialog.is_none() => {
                self.dialog = Some(Dialog::ReleaseChoice(items));
            }
            pending => self.pending_release = pending,
        }
    }
}
