use super::{Dialog, Outcome, SkillsCeoApp};
use crate::{
    domain::locale::Text,
    infrastructure::removal::{JunctionRemoval, JunctionReport},
};
use eframe::egui;
use std::{collections::BTreeMap, sync::Arc};

impl SkillsCeoApp {
    /// 将勾选的联接入口固定为本次确认清单。
    pub fn confirm_junction_removals(&mut self) {
        if self.duplicate_view.is_none()
            || self.selected_paths.len() < 2
            || self.is_scanning()
            || self.is_file_operation_running()
        {
            return;
        }
        let entries: Arc<[_]> = self.selected_junctions().collect();
        if !entries.is_empty() {
            self.dialog = Some(Dialog::DeleteJunctions(entries));
        }
    }

    /// 后台删除确认清单中的联接。`entries` 为确认的入口，`context` 为刷新上下文。
    pub fn remove_junctions(&mut self, entries: Arc<[JunctionRemoval]>, context: &egui::Context) {
        self.dialog = None;
        if entries.is_empty() || self.is_scanning() || self.is_file_operation_running() {
            return;
        }
        let mut peers = BTreeMap::new();
        for entry in &*entries {
            peers.entry(entry.hash.clone()).or_insert_with(|| {
                self.skill_index
                    .by_sha256
                    .get(&entry.hash)
                    .into_iter()
                    .flat_map(|record| record.locations.keys().cloned())
                    .collect()
            });
        }
        let sources = self.managed_directories.clone();
        self.start_operation(Text::DeletingSkill, context, move || {
            Outcome::Junctions(JunctionReport::remove(&entries, &sources, &peers))
        });
    }

    /// 刷新索引并展示批量删除结果。`report` 为删除计数和失败原因，`context` 用于刷新。
    pub(super) fn finish_junction_removals(
        &mut self,
        report: JunctionReport,
        context: &egui::Context,
    ) {
        let mut message = self
            .text(Text::JunctionsRemoved)
            .replace("{removed}", &report.removed.to_string())
            .replace("{failed}", &report.failures.len().to_string());
        if let Some((path, error)) = report.failures.first() {
            message.push_str(&format!(
                "\n{} · {}",
                path.display(),
                self.removal_error_message(error)
            ));
        }
        self.notify(message, !report.failures.is_empty());
        self.refresh(context);
    }
}
