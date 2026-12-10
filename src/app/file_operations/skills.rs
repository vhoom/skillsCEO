use super::{Dialog, Outcome, SkillsCeoApp};
use crate::{
    domain::locale::Text,
    infrastructure::removal::{Removal, RemovalError, RemovalKind},
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

impl SkillsCeoApp {
    /// 用系统应用打开技能文档。`path` 为入口路径。
    pub fn open_skill_file(&mut self, path: &Path) {
        if let Err(error) = crate::infrastructure::directories::open(path) {
            self.notify(format!("{} · {error}", self.text(Text::OpenFailed)), true);
        }
    }

    /// 确认删除单个技能。`document` 为列表中的文档路径。
    pub fn delete_skill(&mut self, document: &Path) {
        self.confirm_skill_removals(vec![document.to_owned()]);
    }

    /// 将当前选中技能固定为删除确认清单。
    pub fn delete_selected_skills(&mut self) {
        let documents = self
            .selected_skills()
            .iter()
            .map(|skill| skill.path.clone())
            .collect();
        self.confirm_skill_removals(documents);
    }

    /// 校验并冻结删除范围。`documents` 为待删除的文档路径。
    fn confirm_skill_removals(&mut self, documents: Vec<PathBuf>) {
        if documents.is_empty() || self.is_busy() {
            return;
        }
        let entries: Result<Vec<_>, _> = documents
            .iter()
            .map(|document| {
                let skill = self
                    .skills
                    .iter()
                    .find(|skill| &skill.path == document)
                    .ok_or(RemovalError::Changed)?;
                Removal::prepare(document, &skill.hash, &self.managed_directories)
            })
            .collect();
        match entries {
            Ok(entries) => self.dialog = Some(Dialog::DeleteSkills(entries.into())),
            Err(error) => self.removal_error(error),
        }
    }

    /// 后台删除已确认的技能。`entries` 为不可变删除计划，`context` 用于刷新列表。
    pub fn remove_skills(&mut self, entries: Arc<[Removal]>, context: &egui::Context) {
        self.dialog = None;
        if entries.is_empty() || self.is_busy() {
            return;
        }
        self.selected_paths.clear();
        let sources = self.managed_directories.clone();
        let peers: std::collections::BTreeMap<_, Vec<_>> = self
            .skill_index
            .by_sha256
            .iter()
            .map(|(hash, record)| (hash.clone(), record.locations.keys().cloned().collect()))
            .collect();
        let mut entries = entries.to_vec();
        entries.sort_by_key(|entry| {
            (
                !matches!(
                    entry.kind,
                    RemovalKind::DirectoryLink | RemovalKind::FileLink
                ),
                std::cmp::Reverse(entry.path.components().count()),
            )
        });
        self.start_operation(Text::DeletingSkill, context, move || {
            let results = entries
                .iter()
                .map(|entry| {
                    let result = match peers.get(&entry.hash) {
                        Some(locations) if locations.contains(&entry.document) => {
                            entry.execute(&sources, locations, false)
                        }
                        _ => Err(RemovalError::Changed),
                    };
                    (entry.path.clone(), result)
                })
                .collect();
            Outcome::SkillRemovals(results)
        });
    }

    /// 展示删除结果并刷新索引。`results` 为逐项结果，`context` 为刷新上下文。
    pub(super) fn finish_skill_removals(
        &mut self,
        results: Vec<(PathBuf, Result<(), RemovalError>)>,
        context: &egui::Context,
    ) {
        let removed = results.iter().filter(|(_, result)| result.is_ok()).count();
        let failed = results.len() - removed;
        let mut message = self
            .text(Text::SkillsDeleted)
            .replace("{removed}", &removed.to_string())
            .replace("{failed}", &failed.to_string());
        for (path, result) in &results {
            if let Err(error) = result {
                message.push_str(&format!(
                    "\n{} · {}",
                    path.display(),
                    self.removal_error_message(error)
                ));
            }
        }
        self.notify(message, failed > 0);
        self.refresh(context);
    }
}
