use super::install_report::InstallResult;
use super::{Dialog, SkillsCeoApp};
use crate::{
    domain::{directory::DirectoryEntry, locale::Text},
    infrastructure::{
        installation::{FileSkillInstaller, InstallError, InstallOutcome},
        project::{ProjectRemoval, copy_skill},
        removal::{JunctionReport, Removal, RemovalError},
    },
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};

mod agents;
mod junctions;
mod skills;

/// 单项后台文件任务和界面进度词条。
pub(super) struct FileOperation {
    progress: Text,
    receiver: mpsc::Receiver<Outcome>,
}

/// 文件操作完成后的结果。
enum Outcome {
    AgentToggle(agents::AgentReport),
    Installation(InstallTarget, Vec<InstallResult>),
    Removal(Result<(), RemovalError>),
    ProjectRemoval(PathBuf, Result<(), RemovalError>),
    Junctions(JunctionReport),
    SkillRemovals(Vec<(PathBuf, Result<(), RemovalError>)>),
}

/// 添加结果所属的 agent 或项目。
enum InstallTarget {
    Project(usize),
    Folder(PathBuf),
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
    fn start_operation(
        &mut self,
        progress: Text,
        context: &egui::Context,
        operation: impl FnOnce() -> Outcome + Send + 'static,
    ) {
        let receiver = super::worker::run(
            match progress {
                Text::DeletingSkill => "skill-removal",
                Text::ToggleAgentSkills => "agent-toggle",
                _ => "skill-install",
            },
            context,
            operation,
        );
        self.file_operation = Some(FileOperation { progress, receiver });
        self.notify(self.text(progress).into(), false);
    }

    /// 将所选技能复制到项目。`index` 为项目下标，`documents` 为所选文档路径，`context` 用于刷新界面。
    pub fn add_to_project(
        &mut self,
        index: usize,
        documents: Vec<PathBuf>,
        context: &egui::Context,
    ) {
        let Some(project) = self.preferences.projects.get(index) else {
            return;
        };
        let root = project.root.clone();
        self.install_documents(
            InstallTarget::Project(index),
            documents,
            context,
            move |document| copy_skill(document, &root),
        );
    }

    /// 将技能完整复制到选定目录。`root` 为目标目录，`documents` 为技能文档，`context` 为刷新上下文。
    pub fn copy_to_folder(
        &mut self,
        root: PathBuf,
        documents: Vec<PathBuf>,
        context: &egui::Context,
    ) {
        let agent = DirectoryEntry::from_path(&root);
        let center = self.skills_center.clone();
        self.install_documents(
            InstallTarget::Folder(root),
            documents,
            context,
            move |document| {
                FileSkillInstaller.install(
                    document,
                    &agent,
                    crate::domain::directory::SkillOperation::Copy,
                    &center,
                )
            },
        );
    }

    /// 串行处理所选文件。`target` 为结果归属，`documents` 为技能文档，`context` 用于刷新，`install` 执行单项添加。
    fn install_documents(
        &mut self,
        target: InstallTarget,
        documents: Vec<PathBuf>,
        context: &egui::Context,
        install: impl Fn(&Path) -> Result<InstallOutcome, InstallError> + Send + 'static,
    ) {
        if documents.is_empty() || self.file_operation.is_some() || self.is_scanning() {
            return;
        }
        self.start_operation(Text::AddingSkill, context, move || {
            let results = documents
                .into_iter()
                .map(|document| {
                    let result = install(&document);
                    (document, result)
                })
                .collect();
            Outcome::Installation(target, results)
        });
    }

    /// 打开所选位置的删除确认。 `document` 为索引路径，`hash` 为重复文档的内容标识。
    pub fn confirm_removal(&mut self, document: &Path, hash: &str) {
        if self.is_scanning() || self.file_operation.is_some() {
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
        if self.is_scanning() || self.file_operation.is_some() {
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

    /// 后台移除确认的项目技能。`removal` 为删除快照，`context` 为窗口上下文。
    pub fn remove_project_skill(&mut self, removal: ProjectRemoval, context: &egui::Context) {
        if self.is_scanning() || self.is_file_operation_running() {
            return;
        }
        let mut peers = std::collections::BTreeSet::new();
        if let Some(record) = self.skill_index.by_sha256.get(&removal.location.hash) {
            peers.extend(record.locations.keys().cloned());
        }
        if let Some(selection) = &self.selected_project
            && let super::ProjectView::Ready(contents) = &selection.view
            && let Some(record) = contents.skills.index.by_sha256.get(&removal.location.hash)
        {
            peers.extend(record.locations.keys().cloned());
        }
        let peers: Vec<_> = peers.into_iter().collect();
        self.dialog = None;
        self.start_operation(Text::DeletingSkill, context, move || {
            let result = removal.execute(&peers);
            Outcome::ProjectRemoval(removal.root, result)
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
            RemovalError::Shared => self.text(Text::SharedLocation).into(),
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
                    Text::DeletingSkill => Text::DeleteFailed,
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
            Outcome::ProjectRemoval(root, result) => {
                match result {
                    Ok(()) => self.notify(self.text(Text::LocationDeleted).into(), false),
                    Err(error) => self.removal_error(error),
                }
                if let Some(selection) = &self.selected_project
                    && self.preferences.projects[selection.index].root == root
                {
                    self.select_project(selection.index, context);
                }
                self.refresh(context);
            }
            Outcome::Junctions(report) => self.finish_junction_removals(report, context),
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
            Outcome::Installation(target, results) => {
                let name = match target {
                    InstallTarget::Folder(root) => root.display().to_string(),
                    InstallTarget::Project(index) => {
                        if self
                            .selected_project
                            .as_ref()
                            .is_some_and(|project| project.index == index)
                        {
                            self.select_project(index, context);
                        }
                        self.preferences.projects[index].name.clone()
                    }
                };
                self.finish_installations(&name, &results, context);
            }
        }
    }
}
