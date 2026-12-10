use super::SkillsCeoApp;
use crate::{
    domain::{catalog::Collection, locale::Text},
    infrastructure::import::{self, ImportAnalysis, PackageResult, PreparedPackage},
};
use eframe::egui;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError},
};

/// 一批来源在本次运行中的识别和处理记录。
pub struct ImportRecord {
    /// 各来源的识别摘要。
    pub packages: Vec<RecognitionRecord>,
    /// 当前处理阶段。
    pub status: Text,
    /// 完成摘要及错误明细。
    pub result: Option<String>,
}

/// 单个来源的识别摘要。
pub struct RecognitionRecord {
    /// 来源名称。
    pub name: String,
    /// 识别到的技能名称和内容摘要。
    pub skills: Vec<RecognizedSkill>,
    /// 识别过程中遇到的问题。
    pub warnings: Vec<String>,
}

/// 导入记录中的技能内容标识。
pub struct RecognizedSkill {
    /// 技能入口所在的源目录。
    pub source: PathBuf,
    /// 文档中的技能名称。
    pub name: String,
    /// 完整文档原始字节的 SHA-256。
    pub hash: String,
    /// 确认前的导入分析快照。
    pub analysis: ImportAnalysis,
}

/// 技能导入批次的当前阶段。
pub(super) enum ImportPhase {
    /// 后台解压并扫描来源。
    Preparing(Receiver<Vec<PreparedPackage>>),
    /// 等待用户确认已识别的技能。
    Review,
    /// 后台复制技能到仓库。
    Installing(Receiver<Vec<PackageResult>>),
}

/// 可供界面绘制的导入阶段。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImportStage {
    /// 后台解压并扫描来源。
    Preparing,
    /// 等待用户确认技能列表。
    Review,
    /// 后台复制技能到仓库。
    Installing,
}

/// 技能导入批次和临时来源的状态。
pub(super) struct ImportState {
    /// 当前导入阶段。
    pub phase: ImportPhase,
    /// 等待用户确认或正在复制的来源包。
    pub packages: Vec<PreparedPackage>,
    /// 后台任务中断时显示的错误。
    pub error: Option<String>,
}

impl ImportState {
    /// 返回导入任务占用界面的状态词条。
    pub fn status(&self) -> Option<Text> {
        match &self.phase {
            ImportPhase::Preparing(_) => Some(Text::PreparingImport),
            ImportPhase::Installing(_) => Some(Text::ImportingSkills),
            ImportPhase::Review => None,
        }
    }

    /// 判断导入批次是否允许取消。
    pub fn can_close(&self) -> bool {
        !matches!(
            &self.phase,
            ImportPhase::Preparing(_) | ImportPhase::Installing(_)
        )
    }
}

enum ImportPoll {
    Idle,
    Prepared(Result<Vec<PreparedPackage>, TryRecvError>),
    Installed(Result<Vec<PackageResult>, TryRecvError>),
}

impl SkillsCeoApp {
    /// 排队导入来源。`paths` 为拖入文件夹或 ZIP 的路径。
    pub fn queue_import_paths(&mut self, paths: Vec<PathBuf>) {
        self.queued_import_paths.extend(paths);
    }

    /// 在界面空闲时开始一批排队的拖放来源。`context` 用于刷新窗口。
    pub fn start_queued_import(&mut self, context: &egui::Context) {
        if self.queued_import_paths.is_empty() {
            return;
        }
        if self.import_state.is_some() {
            return;
        }
        if self.dialog.is_some() || self.is_busy() {
            return;
        }
        let paths = std::mem::take(&mut self.queued_import_paths);
        self.prepare_import(paths, context);
    }

    /// 开始扫描所选来源。`paths` 为一个或多个文件夹或 ZIP，`context` 为窗口上下文。
    pub fn prepare_import(&mut self, paths: Vec<PathBuf>, context: &egui::Context) {
        if paths.is_empty() || self.import_state.is_some() || self.is_busy() {
            return;
        }
        let center = self.skills_center.clone();
        let overwrite = self.import_overwrite;
        let receiver = super::worker::run("import-prepare", context, move || {
            import::prepare_packages(paths, &center, overwrite)
        });
        self.import_state = Some(ImportState {
            phase: ImportPhase::Preparing(receiver),
            packages: Vec::new(),
            error: None,
        });
        self.page = super::Page::Import;
        self.dialog = None;
        self.notify(self.text(Text::PreparingImport).into(), false);
    }

    /// 轮询导入准备或复制任务。`context` 用于完成后刷新技能目录。
    pub fn poll_import(&mut self, context: &egui::Context) {
        let poll = match self.import_state.as_ref().map(|state| &state.phase) {
            Some(ImportPhase::Preparing(receiver)) => ImportPoll::Prepared(receiver.try_recv()),
            Some(ImportPhase::Installing(receiver)) => ImportPoll::Installed(receiver.try_recv()),
            Some(ImportPhase::Review) | None => ImportPoll::Idle,
        };
        match poll {
            ImportPoll::Idle => {}
            ImportPoll::Prepared(Ok(packages)) => {
                let warnings: usize = packages.iter().map(|package| package.warnings.len()).sum();
                if warnings > 0 {
                    log::warn!("Import preparation returned {warnings} warnings");
                }
                self.import_history.push(ImportRecord {
                    packages: packages
                        .iter()
                        .map(|package| RecognitionRecord {
                            name: package.name.clone(),
                            skills: package
                                .skills
                                .iter()
                                .map(|skill| RecognizedSkill {
                                    source: skill
                                        .document
                                        .parent()
                                        .unwrap_or(&skill.document)
                                        .to_owned(),
                                    name: skill.name.clone(),
                                    hash: skill.hash.clone(),
                                    analysis: skill.analysis.clone(),
                                })
                                .collect(),
                            warnings: package.warnings.clone(),
                        })
                        .collect(),
                    status: Text::ImportConfirmHint,
                    result: None,
                });
                if let Some(state) = &mut self.import_state {
                    state.packages = packages;
                    state.phase = ImportPhase::Review;
                }
            }
            ImportPoll::Prepared(Err(TryRecvError::Disconnected)) => {
                let error = self.text(Text::ImportInterrupted).to_owned();
                self.import_history.push(ImportRecord {
                    packages: Vec::new(),
                    status: Text::ImportInterrupted,
                    result: Some(error.clone()),
                });
                if let Some(state) = &mut self.import_state {
                    state.phase = ImportPhase::Review;
                    state.error = Some(error);
                }
            }
            ImportPoll::Prepared(Err(TryRecvError::Empty)) => {}
            ImportPoll::Installed(Ok(packages)) => self.finish_import(packages, context),
            ImportPoll::Installed(Err(TryRecvError::Disconnected)) => {
                self.set_import_record(Text::ImportInterrupted, None);
                self.import_state = None;
                self.notify(self.text(Text::ImportInterrupted).into(), true);
                self.refresh(context);
            }
            ImportPoll::Installed(Err(TryRecvError::Empty)) => {}
        }
    }

    /// 返回当前导入批次阶段。
    pub fn import_stage(&self) -> Option<ImportStage> {
        self.import_state.as_ref().map(|state| match &state.phase {
            ImportPhase::Preparing(_) => ImportStage::Preparing,
            ImportPhase::Review => ImportStage::Review,
            ImportPhase::Installing(_) => ImportStage::Installing,
        })
    }

    /// 返回待确认或正在复制的来源包。
    pub fn import_packages(&self) -> &[PreparedPackage] {
        self.import_state
            .as_ref()
            .map_or(&[], |state| &state.packages)
    }

    /// 返回后台导入任务中断时的错误。
    pub fn import_error(&self) -> Option<&str> {
        self.import_state
            .as_ref()
            .and_then(|state| state.error.as_deref())
    }

    /// 返回下一批导入的覆盖模式。
    pub fn import_overwrite(&self) -> bool {
        self.import_overwrite
    }

    /// 在没有导入批次时更改覆盖模式。`enabled` 表示允许替换同名技能。
    pub fn set_import_overwrite(&mut self, enabled: bool) {
        if self.import_state.is_none() && !self.is_busy() {
            self.import_overwrite = enabled;
        }
    }

    /// 确认复制已识别技能。`context` 用于刷新仓库扫描。
    pub fn confirm_import(&mut self, context: &egui::Context) {
        if self.is_busy() {
            return;
        }
        let Some(state) = &mut self.import_state else {
            return;
        };
        if !matches!(&state.phase, ImportPhase::Review) {
            return;
        }
        let count: usize = state
            .packages
            .iter()
            .map(|package| package.skills.len())
            .sum();
        if count == 0 {
            return;
        }
        let packages = std::mem::take(&mut state.packages);
        let center = self.skills_center.clone();
        state.phase =
            ImportPhase::Installing(super::worker::run("import-install", context, move || {
                packages
                    .into_iter()
                    .map(|package| import::import_package(package, &center))
                    .collect()
            }));
        self.set_import_record(Text::ImportingSkills, None);
        self.notify(self.text(Text::ImportingSkills).into(), false);
    }

    /// 取消当前导入批次并释放未确认的临时来源。
    pub fn cancel_import(&mut self) {
        if self
            .import_state
            .as_ref()
            .is_some_and(ImportState::can_close)
        {
            self.set_import_record(Text::ImportCancelled, None);
            self.import_state = None;
        }
    }

    /// 将成功导入的技能加入来源命名的组并报告结果。`packages` 为后台复制结果，`context` 为窗口上下文。
    fn finish_import(&mut self, packages: Vec<PackageResult>, context: &egui::Context) {
        let mut added = 0;
        let mut present = 0;
        let mut failed = 0;
        let mut group_members = Vec::new();
        for package in &packages {
            let mut members = BTreeSet::new();
            for item in &package.skills {
                match &item.result {
                    Ok(crate::infrastructure::installation::InstallOutcome::Added(_)) => {
                        added += 1;
                        if package.discovered > 1 {
                            members.insert(item.skill.hash.clone());
                        }
                    }
                    Ok(crate::infrastructure::installation::InstallOutcome::AlreadyPresent(_)) => {
                        present += 1;
                        if package.discovered > 1 {
                            members.insert(item.skill.hash.clone());
                        }
                    }
                    Err(error) => {
                        log::warn!("Skill import failed: {error}");
                        failed += 1;
                    }
                }
            }
            if !members.is_empty() {
                group_members.push((package.name.clone(), members));
            }
        }
        log::info!("Import complete: added={added}, present={present}, failed={failed}");
        let group_save_failed = self.save_import_groups(group_members);
        self.import_state = None;
        self.refresh(context);
        let mut message = self
            .text(Text::ImportResult)
            .replace("{added}", &added.to_string())
            .replace("{present}", &present.to_string())
            .replace("{failed}", &failed.to_string());
        if group_save_failed {
            message.push('\n');
            message.push_str(self.text(Text::ImportGroupSaveFailed));
        }
        if let Some(warning) = packages.iter().flat_map(|package| &package.warnings).next() {
            message.push('\n');
            message.push_str(warning);
        }
        for package in &packages {
            for item in &package.skills {
                if let Err(error) = &item.result {
                    message.push_str(&format!(
                        "\n{} · {} · {}: {}",
                        item.skill.name,
                        self.install_error(error, Text::SkillAddFailed),
                        self.text(Text::ImportSourceDirectory),
                        item.skill
                            .document
                            .parent()
                            .unwrap_or(&item.skill.document)
                            .display()
                    ));
                }
            }
        }
        self.set_import_record(Text::ImportCompleted, Some(message));
    }

    /// 更新当前批次记录。`status` 为处理阶段，`result` 为完成摘要和错误明细。
    fn set_import_record(&mut self, status: Text, result: Option<String>) {
        if let Some(record) = self.import_history.last_mut() {
            record.status = status;
            record.result = result;
        }
    }

    /// 创建独立导入组并保存。`members` 为各来源名称及其成功导入的技能摘要。
    fn save_import_groups(&mut self, members: Vec<(String, BTreeSet<String>)>) -> bool {
        let previous = self.preferences.groups.clone();
        let changed = !members.is_empty();
        for (name, hashes) in members {
            let name = group_name(&name, &self.preferences.groups);
            self.preferences.groups.push(Collection {
                name,
                skill_ids: hashes.into_iter().collect(),
                ..Default::default()
            });
        }
        if changed && !self.save() {
            self.preferences.groups = previous;
            return true;
        }
        false
    }
}

/// 生成唯一技能组名。`name` 为来源名称，`groups` 为已有及本批次已创建的组。
fn group_name(name: &str, groups: &[Collection]) -> String {
    let limit = crate::domain::catalog::GROUP_NAME_LIMIT;
    let base: String = name.chars().take(limit).collect();
    let mut candidate = base.clone();
    let mut number = 2;
    while groups.iter().any(|group| group.name == candidate) {
        let suffix = format!(" ({number})");
        candidate = base
            .chars()
            .take(limit.saturating_sub(suffix.chars().count()))
            .collect::<String>()
            + &suffix;
        number += 1;
    }
    candidate
}
