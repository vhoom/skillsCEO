use super::install_report::InstallResult;
use super::{Dialog, SkillsCeoApp};
use crate::{
    domain::locale::Text,
    infrastructure::{
        installation,
        removal::{JunctionReport, Removal, RemovalError},
    },
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};

mod agents;
pub use agents::AgentRequest;
mod junctions;
mod skills;

/// 单项后台文件任务和界面进度词条。
pub(super) struct FileOperation {
    progress: Text,
    receiver: mpsc::Receiver<Outcome>,
}

/// 文件操作完成后的结果。
pub(super) enum Outcome {
    AgentToggle(agents::AgentReport),
    FolderCopy(PathBuf, Vec<InstallResult>),
    Removal(Result<(), RemovalError>),
    PromptRemoval(PathBuf, std::io::Result<()>),
    Junctions(JunctionReport),
    SkillRemovals(Vec<(PathBuf, Result<(), RemovalError>)>),
    Release(crate::infrastructure::management::ReleaseReport),
}

impl SkillsCeoApp {
    /// 返回当前文件操作的进度词条。
    pub fn file_operation_status(&self) -> Option<Text> {
        self.file_operation
            .as_ref()
            .map(|op| op.progress)
            .or_else(|| {
                self.import_state
                    .as_ref()
                    .and_then(super::import::ImportState::status)
            })
            .or(self.scan_managing.then_some(Text::MovingSkills))
    }

    /// 在后台执行单项操作。 `progress` 为进度词条，`context` 为界面上下文，`operation` 为文件操作。
    pub(super) fn start_operation(
        &mut self,
        progress: Text,
        context: &egui::Context,
        operation: impl FnOnce() -> Outcome + Send + 'static,
    ) {
        let receiver = super::worker::run(
            match progress {
                Text::DeletingSkill => "skill-removal",
                Text::DeletingPrompt => "prompt-removal",
                Text::ToggleAgentSkills => "agent-toggle",
                Text::ReleasingSkills => "skill-release",
                Text::CopyingSkills => "skill-copy",
                _ => "skill-install",
            },
            context,
            operation,
        );
        self.file_operation = Some(FileOperation { progress, receiver });
        self.notify(self.text(progress).into(), false);
    }

    /// 将技能完整复制到选定目录。`root` 为目标目录，`documents` 为技能文档，`context` 为刷新上下文。
    pub fn copy_to_folder(
        &mut self,
        root: PathBuf,
        documents: Vec<PathBuf>,
        context: &egui::Context,
    ) {
        if documents.is_empty() || self.is_busy() {
            return;
        }
        self.start_operation(Text::CopyingSkills, context, move || {
            let results = documents
                .into_iter()
                .map(|document| {
                    let result = installation::copy_to_folder(&document, &root);
                    (document, result)
                })
                .collect();
            Outcome::FolderCopy(root, results)
        });
    }

    /// 打开所选位置的删除确认。 `document` 为索引路径，`hash` 为重复文档的内容标识。
    pub fn confirm_removal(&mut self, document: &Path, hash: &str) {
        if self.is_busy() {
            return;
        }
        match Removal::prepare(document, hash, &self.managed_directories) {
            Ok(removal) => self.dialog = Some(Dialog::DeleteLocation(removal)),
            Err(error) => self.removal_error(error),
        }
    }

    /// 删除经过确认的位置。 `removal` 为确认的范围，`context` 为界面上下文。
    pub fn remove_location(&mut self, removal: Removal, context: &egui::Context) {
        self.dialog = None;
        if self.is_busy() {
            return;
        }
        let Some(record) = self
            .skill_index
            .by_sha256
            .get(&removal.hash)
            .filter(|record| record.locations.contains_key(&removal.document))
        else {
            self.removal_error(RemovalError::Changed);
            return;
        };
        let peers: Vec<_> = record
            .locations
            .keys()
            .filter(|path| *path != &removal.document)
            .cloned()
            .collect();
        let sources = self.managed_directories.clone();
        self.start_operation(Text::DeletingSkill, context, move || {
            Outcome::Removal(removal.execute(&sources, &peers, true))
        });
    }

    /// 展示位置删除错误。 `error` 为检查或文件操作失败的原因。
    pub(super) fn removal_error(&mut self, error: RemovalError) {
        self.notify(self.removal_error_message(&error), true);
    }

    /// 生成删除失败提示。`error` 为操作失败原因。
    fn removal_error_message(&self, error: &RemovalError) -> String {
        match error {
            RemovalError::Changed => self.text(Text::LocationChanged).into(),
            RemovalError::Shared(paths) => {
                let mut message = self.text(Text::SharedLocation).to_owned();
                for path in paths {
                    message.push('\n');
                    message.push_str(&path.display().to_string());
                }
                message
            }
            RemovalError::LinkedContainer => self.text(Text::LinkedContainer).into(),
            RemovalError::Io(error) => format!("{} · {error}", self.text(Text::DeleteFailed)),
        }
    }

    /// 接收当前操作的结果。 `context` 用于刷新目录与哈希索引。
    pub(super) fn poll_file_operation(&mut self, context: &egui::Context) {
        let Some(operation) = &self.file_operation else {
            return;
        };
        let outcome = match operation.receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                let key = match operation.progress {
                    Text::DeletingSkill | Text::DeletingPrompt => Text::DeleteFailed,
                    Text::CopyingSkills => Text::CopyFailed,
                    _ => Text::SkillAddFailed,
                };
                self.file_operation = None;
                self.notify(self.text(key).into(), true);
                self.refresh(context);
                return;
            }
        };
        self.file_operation = None;
        match outcome {
            Outcome::AgentToggle(report) => self.finish_agent_toggle(report, context),
            Outcome::PromptRemoval(path, result) => self.finish_prompt_removal(&path, result),
            Outcome::Junctions(report) => self.finish_junction_removals(report, context),
            Outcome::Release(report) => {
                let mut message = self
                    .text(Text::ReleaseResult)
                    .replace("{released}", &report.released.to_string())
                    .replace("{linked}", &report.linked.to_string())
                    .replace("{failed}", &report.failed.to_string());
                for warning in &report.warnings {
                    message.push('\n');
                    message.push_str(warning);
                }
                self.notify(message, !report.warnings.is_empty());
                self.refresh(context);
            }
            Outcome::SkillRemovals(results) => self.finish_skill_removals(results, context),
            Outcome::Removal(result) => {
                match result {
                    Ok(()) => {
                        self.notify(self.text(Text::LocationDeleted).into(), false);
                    }
                    Err(error) => self.removal_error(error),
                }
                self.refresh(context);
            }
            Outcome::FolderCopy(root, results) => self.finish_folder_copy(&root, &results, context),
        }
    }
}
