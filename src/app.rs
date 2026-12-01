use crate::{
    domain::{
        catalog::{Skill, SkillSource},
        locale::Text,
        preferences::Preferences,
        skill_index::SkillIndex,
    },
    infrastructure::{
        installation::AgentDestinations,
        management::{
            Collected, ManagedDirectory, ManagedScan, ManagedSkillRepository, MoveRequest,
            MoveSources,
        },
        paths,
        preferences::PreferencesStore,
        removal::{JunctionRemoval, Removal},
        skill_index::SkillIndexStore,
    },
    ui,
};
use eframe::egui;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

mod agent_install;
mod collections;
mod directories;
mod file_operations;
mod import;
mod install_report;
mod management;
mod manual_import;
mod projects;
mod prompts;
mod selection;
mod worker;
pub use agent_install::{AgentAction, AgentAddState};
pub use collections::GroupForm;
pub use directories::{DirectoryNameForm, DirectoryNameTarget, directory_name_error};
pub use file_operations::AgentRequest;
pub use import::ImportStage;
pub use manual_import::ManualImport;
pub use projects::{ProjectInstructionsForm, ProjectSelection, ProjectView};
pub use prompts::{PromptLibrary, PromptRoute, PromptSaveForm, PromptSort};

/// 一级导航状态。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Library,
    ManualImport,
    Groups,
    Prompts,
    Projects,
    Import,
    Settings,
}

/// 设置页子导航，独立于一级导航。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsPage {
    #[default]
    General,
    Skills,
    Agents,
    About,
}

/// 集合策略标识，复用同一套增删和成员关联界面。
#[derive(Clone, Copy, Hash)]
pub enum CollectionKind {
    Group,
    Tag,
}

/// 模态窗口状态，一次只展示一个主操作。
#[derive(Clone)]
pub enum Dialog {
    Details(String),
    Warnings,
    AgentReminder(String),
    PromptName(PromptSaveForm),
    ReadPrompt(usize),
    RemovePrompt,
    DeleteLocation(Removal),
    DeleteSkills(Arc<[Removal]>),
    DeleteProjectSkill(crate::infrastructure::project::ProjectRemoval),
    ProjectInstructions(ProjectInstructionsForm),
    DeleteJunctions(Arc<[JunctionRemoval]>),
    /// 自动管理目录较仓库的新增与重复项。
    ManagedChanges,
    /// 收纳完成后选择是否为原目录创建目录联接。
    ReleaseChoice(Arc<[Collected]>),
    /// 从 Agent 移除会删除唯一副本的确认。
    ConfirmAgentRemoval(AgentRequest),
    DirectoryName(DirectoryNameForm),
    /// 正在创建或编辑的技能组。
    Group(GroupForm),
    /// 新建项目目录的上级路径和待输入名称。
    NewProjectFolder {
        parent: PathBuf,
        name: String,
        error: Option<String>,
    },
}

/// 短时提示，错误会保留直到下一次操作，避免遗漏保存失败。
pub struct Notice {
    /// 可直接展示的消息文本。
    pub message: String,
    /// 错误标识控制样式和消失策略。
    pub error: bool,
    /// 消息创建时刻。
    pub created: Instant,
}

/// 应用组合根：组装文件适配器、持久化和 UI，不把图形类型引入领域层。
pub struct SkillsCeoApp {
    /// 本地持久化状态。
    pub preferences: Preferences,
    /// 当前技能快照，扫描线程完成后整体替换。
    pub skills: Vec<Skill>,
    pub skill_index: SkillIndex,
    /// 重复视图打开时的帧号，用于独立记录本次展开状态。
    pub duplicate_view: Option<u64>,
    /// 当前列表中选中的文档出现路径。
    pub selected_paths: BTreeSet<PathBuf>,
    /// 最近一次扫描提示。
    pub warnings: Vec<String>,
    /// 可读取但元数据不规范的技能入口。
    pub malformed_skills: Vec<crate::domain::manual_skill::MalformedSkill>,
    /// 手动导入页面的编辑状态。
    pub manual_import: ManualImport,
    /// 一级导航。
    pub page: Page,
    /// 设置子导航。
    pub settings_page: SettingsPage,
    /// 名称、描述、路径全文筛选。
    pub search: String,
    /// 来源筛选，None 表示全部。
    pub source_filter: Option<SkillSource>,
    /// 标签名称筛选。
    pub tag_filter: Option<String>,
    /// 搜索栏标签管理面板是否展开。
    pub tag_manager_open: bool,
    /// 待添加标签名称。
    pub tag_name_input: String,
    /// 分组名称筛选。
    pub group_filter: Option<String>,
    /// 是否只查看收藏。
    pub favorites_only: bool,
    /// 待展示的模态窗口。
    pub dialog: Option<Dialog>,
    /// 本地提示词与当前编辑草稿。
    pub prompts: PromptLibrary,
    /// 当前项目目录和指令文件状态。
    pub selected_project: Option<ProjectSelection>,
    /// 当前操作提示。
    pub notice: Option<Notice>,
    /// 持久化适配器。
    store: PreferencesStore,
    index_store: SkillIndexStore,
    /// 当前构建模式下的固定技能中心绝对路径。
    skills_center: PathBuf,
    /// 统一管理的来源及对应的 agent 目录范围。
    pub managed_directories: Vec<ManagedDirectory>,
    /// 后台扫描通道；UI 不在渲染过程中访问技能文件。
    scan_receiver: Option<mpsc::Receiver<(ManagedScan, AgentDestinations)>>,
    /// 最近一次扫描得到的 agent 目标目录状态。
    agent_destinations: AgentDestinations,
    /// 等待其他编辑弹窗关闭的添加结果。
    pending_agent_reminder: Option<String>,
    /// 当前扫描是否包含收纳。
    scan_managing: bool,
    /// 当前收纳是否由用户指定，无可收纳项时需要提示。
    scan_explicit: bool,
    /// 扫描完成后打开变化窗口。
    show_changes_after_scan: bool,
    /// 等待选择原目录处理方式的收纳结果。
    pending_release: Option<Arc<[Collected]>>,
    /// 最近一次目录检测的完成时间。
    last_scan: Instant,
    /// 后台技能文件操作。
    file_operation: Option<file_operations::FileOperation>,
    /// 待确认的技能导入批次。
    import_state: Option<import::ImportState>,
    /// 本次运行中的来源识别和导入记录。
    pub import_history: Vec<import::ImportRecord>,
    /// 正在等待界面空闲的拖放来源。
    queued_import_paths: Vec<PathBuf>,
    /// 扫描期间目录发生变更时，完成当前快照后重新扫描。
    pending_refresh: bool,
    /// 初始窗口位置是否已经校准。
    window_centered: bool,
    /// 保存文件损坏时禁止自动覆盖，保护原始用户信息。
    load_error: Option<String>,
    /// 可选的原生渲染导出，仅在 ui-preview 开发功能启用时编译。
    #[cfg(feature = "ui-preview")]
    preview: Option<crate::preview::PreviewCapture>,
}

impl SkillsCeoApp {
    /// `creation` 为 eframe 创建上下文；解析固定数据目录后初始化界面，用户目录无效时返回错误。
    pub fn new(creation: &eframe::CreationContext<'_>) -> std::io::Result<Self> {
        let directory = paths::data_directory()?;
        let skills_center = paths::skills_center_directory()?;
        std::fs::create_dir_all(&skills_center)?;
        let store = PreferencesStore::new(&directory);
        let index_store = SkillIndexStore::new(&directory);
        let skill_index = index_store.load().unwrap_or_else(|error| {
            log::warn!("Could not load skill-index.json, rebuilding: {error}");
            SkillIndex::default()
        });
        let (preferences, load_error) = match store.load(&skills_center) {
            Ok(preferences) => (preferences, None),
            Err(error) => {
                let mut preferences = Preferences::default();
                crate::infrastructure::defaults::pin_center(
                    &mut preferences.skill_directories,
                    &skills_center,
                );
                (preferences, Some(error))
            }
        };
        ui::theme::install(&creation.egui_ctx);
        ui::theme::set_mode(&creation.egui_ctx, preferences.theme);
        let mut app = Self {
            preferences,
            store,
            index_store,
            skill_index,
            duplicate_view: None,
            selected_paths: BTreeSet::new(),
            skills_center,
            managed_directories: Vec::new(),
            load_error,
            skills: Vec::new(),
            warnings: Vec::new(),
            malformed_skills: Vec::new(),
            manual_import: ManualImport::default(),
            page: Page::Library,
            settings_page: SettingsPage::General,
            search: String::new(),
            source_filter: None,
            tag_filter: None,
            tag_manager_open: false,
            tag_name_input: String::new(),
            group_filter: None,
            favorites_only: false,
            dialog: None,
            prompts: PromptLibrary::new(&directory),
            selected_project: None,
            notice: None,
            scan_receiver: None,
            agent_destinations: Default::default(),
            pending_agent_reminder: None,
            scan_managing: false,
            scan_explicit: false,
            show_changes_after_scan: false,
            pending_release: None,
            last_scan: Instant::now(),
            file_operation: None,
            import_state: None,
            import_history: Vec::new(),
            queued_import_paths: Vec::new(),
            pending_refresh: false,
            window_centered: false,
            #[cfg(feature = "ui-preview")]
            preview: crate::preview::PreviewCapture::from_args(&directory),
        };
        if let Some(error) = app.load_error.clone() {
            app.notify(error, true);
        }
        app.refresh(&creation.egui_ctx);
        Ok(app)
    }

    /// 返回当前构建模式的真实设置文件路径。
    pub fn preferences_path(&self) -> &Path {
        self.store.path()
    }

    /// 返回固定的技能中心绝对路径。
    pub fn skills_center_path(&self) -> &Path {
        &self.skills_center
    }

    /// 返回是否正在移动、添加或删除技能。
    pub fn is_file_operation_running(&self) -> bool {
        self.file_operation_status().is_some()
    }

    /// 返回是否有扫描或文件任务占用技能目录。
    pub fn is_busy(&self) -> bool {
        self.is_scanning() || self.is_file_operation_running()
    }

    /// `key` 为界面词条，按用户当前语言解析。
    pub fn text(&self, key: Text) -> &'static str {
        self.preferences.locale.text(key)
    }

    /// 重新扫描技能目录，忙碌时排队；完成后保留仍存在的选择。`context` 用于唤醒界面。
    pub fn refresh(&mut self, context: &egui::Context) {
        if self.is_busy() {
            self.pending_refresh = true;
            return;
        }
        self.start_scan(None, context);
    }

    /// 启动后台检测。`apply_to` 为收纳范围，`context` 用于刷新界面。
    fn start_scan(&mut self, apply_to: Option<MoveRequest>, context: &egui::Context) {
        let entries = self.preferences.skill_directories.clone();
        let agents = self.preferences.agent_directories.clone();
        let center = self.skills_center.clone();
        self.scan_managing = apply_to.is_some();
        self.scan_explicit = apply_to
            .as_ref()
            .is_some_and(|request| !matches!(request, MoveRequest::Auto));
        self.pending_refresh = false;
        let index_store = self.load_error.is_none().then(|| self.index_store.clone());
        #[cfg(feature = "ui-preview")]
        let index_store = index_store.filter(|_| self.preview.is_none());
        self.scan_receiver = Some(worker::run("skill-scan", context, move || {
            let sources = MoveSources::new(&entries, &agents);
            let mut scan = ManagedSkillRepository.scan(sources, &center, apply_to.as_ref());
            if let Some(store) = index_store
                && let Err(error) = store.save(&scan.catalog.index)
            {
                log::error!("Could not save skill-index.json: {error}");
                scan.catalog
                    .warnings
                    .push(format!("skill-index.json: {error}"));
            }
            let skills = scan
                .catalog
                .skills
                .iter()
                .filter(|skill| skill.in_directories(&entries));
            let destinations = AgentDestinations::scan(&agents, skills);
            log::debug!(
                "Scanned {} skills in {} sources for {} agents",
                scan.catalog.skills.len(),
                entries.len(),
                agents.len()
            );
            if !scan.catalog.warnings.is_empty() {
                log::warn!(
                    "Skill scan returned {} warnings",
                    scan.catalog.warnings.len()
                );
                for warning in &scan.catalog.warnings {
                    log::debug!("Scan warning: {warning}");
                }
            }
            (scan, destinations)
        }));
    }

    /// 返回是否有进行中的目录扫描。
    pub fn is_scanning(&self) -> bool {
        self.scan_receiver.is_some()
    }

    /// 将当前整理信息写入本地，返回是否保存成功；损坏设置文件保持原样。
    pub fn save(&mut self) -> bool {
        if let Some(error) = &self.load_error {
            self.notify(format!("{}: {error}", self.text(Text::SaveError)), true);
            return false;
        }
        match self.store.save(&self.preferences) {
            Ok(()) => {
                self.notify(self.text(Text::Saved).into(), false);
                true
            }
            Err(error) => {
                self.notify(format!("{}: {error}", self.text(Text::SaveError)), true);
                false
            }
        }
    }

    /// `message` 为显示文本，`error` 控制错误色和持续显示。
    pub fn notify(&mut self, message: String, error: bool) {
        if error {
            let (summary, details) = message.split_once('\n').unwrap_or((&message, ""));
            log::warn!("{summary}");
            if !details.is_empty() {
                log::debug!("{details}");
            }
        }
        self.notice = Some(Notice {
            message,
            error,
            created: Instant::now(),
        });
    }

    /// 清除所有筛选，并恢复全部技能视图。
    pub fn clear_filters(&mut self) {
        self.search.clear();
        self.source_filter = None;
        self.tag_filter = None;
        self.group_filter = None;
        self.favorites_only = false;
        self.duplicate_view = None;
        self.selected_paths.clear();
    }

    /// 判断弹窗是否含未保存的输入。`dialog` 为当前弹窗。
    fn dialog_dirty(&self, dialog: &Dialog) -> bool {
        match dialog {
            Dialog::ProjectInstructions(form) => form.dirty(),
            Dialog::Group(form) => form.index.map_or(
                !form.name.trim().is_empty() || !form.description.trim().is_empty(),
                |index| {
                    self.preferences.groups.get(index).is_none_or(|group| {
                        group.name != form.name.trim()
                            || group.description != form.description.trim()
                    })
                },
            ),
            Dialog::DirectoryName(form) => match &form.target {
                DirectoryNameTarget::Add(_) => !form.name.trim().is_empty(),
                DirectoryNameTarget::Rename(path) => self
                    .preferences
                    .directories(form.role)
                    .iter()
                    .find(|entry| &entry.path == path)
                    .is_none_or(|entry| entry.name != form.name.trim()),
            },
            Dialog::NewProjectFolder { name, .. } => !name.trim().is_empty(),
            _ => false,
        }
    }

    /// 提示收纳结果并排队原目录处理选择。`collected` 为已复制并核对的技能，`warnings` 为未收纳的原因。
    fn finish_collect(&mut self, collected: Vec<Collected>, warnings: Vec<String>) {
        if !warnings.is_empty() || (!collected.is_empty() && self.scan_explicit) {
            let mut message = format!("{} · {}", self.text(Text::SkillsCollected), collected.len());
            for warning in &warnings {
                message.push('\n');
                message.push_str(warning);
            }
            self.notify(message, !warnings.is_empty());
        } else if collected.is_empty() && self.scan_explicit {
            self.notify(self.text(Text::NothingToCollect).into(), false);
        }
        if !collected.is_empty() {
            self.pending_release = Some(collected.into());
        }
    }

    /// 接收后台扫描快照，通道异常也会解除加载状态。
    fn poll_scan(&mut self) {
        let Some(receiver) = &self.scan_receiver else {
            return;
        };
        match receiver.try_recv() {
            Ok((mut result, destinations)) => {
                self.agent_destinations = destinations;
                self.last_scan = Instant::now();
                for dir in &mut result.directories {
                    if let Some(previous) = self
                        .managed_directories
                        .iter()
                        .find(|prior| prior.root == dir.root)
                    {
                        dir.changes.mark_updates(&previous.changes);
                    }
                }
                self.managed_directories = result.directories;
                self.skill_index = result.catalog.index;
                let hashes: std::collections::HashMap<_, _> = result
                    .catalog
                    .skills
                    .iter()
                    .map(|skill| (skill.id.clone(), skill.hash.clone()))
                    .collect();
                self.skills = result
                    .catalog
                    .skills
                    .into_iter()
                    .filter(|skill| skill.in_directories(&self.preferences.skill_directories))
                    .collect();
                self.retain_available_selection();
                self.warnings = result.catalog.warnings;
                self.malformed_skills = result.catalog.malformed_skills;
                self.manual_import.drafts.retain(|path, _| {
                    self.malformed_skills
                        .iter()
                        .any(|entry| &entry.path == path)
                });
                self.scan_receiver = None;
                let collecting = std::mem::take(&mut self.scan_managing);
                if self.preferences.remap_skill_ids(&hashes) {
                    self.save();
                }
                if collecting {
                    self.finish_collect(result.collected, result.warnings);
                }
                if std::mem::take(&mut self.show_changes_after_scan) && self.dialog.is_none() {
                    self.dialog = Some(Dialog::ManagedChanges);
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.last_scan = Instant::now();
                self.scan_receiver = None;
                self.pending_refresh |= self.scan_managing;
                self.scan_managing = false;
                self.notify("Directory scan interrupted".into(), true);
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
}

impl eframe::App for SkillsCeoApp {
    /// 更新界面。`context` 为绘图上下文，`frame` 为原生窗口。
    fn update(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        self.poll_scan();
        self.poll_file_operation(context);
        self.poll_import(context);
        let dropped_paths = context.input_mut(|input| {
            std::mem::take(&mut input.raw.dropped_files)
                .into_iter()
                .filter_map(|file| file.path)
                .collect()
        });
        self.queue_import_paths(dropped_paths);
        self.start_queued_import(context);
        self.show_pending_release();
        if self.dialog.is_none() {
            self.dialog = self
                .pending_agent_reminder
                .take()
                .map(Dialog::AgentReminder);
        }
        self.auto_collect(context);
        if let Some(project) = &mut self.selected_project {
            project.poll();
        }
        if let Some(status) = self.file_operation_status()
            && context.input(|input| input.viewport().close_requested())
        {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.notify(self.text(status).into(), false);
        } else if context.input(|input| input.viewport().close_requested())
            && self
                .dialog
                .as_ref()
                .is_some_and(|dialog| self.dialog_dirty(dialog))
        {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if matches!(self.dialog, Some(Dialog::ProjectInstructions(_))) {
                self.page = Page::Projects;
            }
            self.notify(self.text(Text::UnsavedDraft).into(), false);
        } else if context.input(|input| input.viewport().close_requested())
            && (self.prompts.dirty() || matches!(self.dialog, Some(Dialog::PromptName(_))))
        {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.page = Page::Prompts;
            if let Some(Dialog::PromptName(form)) = &mut self.dialog {
                form.after = Some(PromptRoute::Close);
            } else {
                self.name_prompt(Some(PromptRoute::Close));
            }
        }
        if !self.window_centered {
            self.window_centered = ui::window::center(context);
        }
        if self.pending_refresh && !self.is_busy() {
            self.pending_refresh = false;
            self.refresh(context);
        }
        if self.notice.as_ref().is_some_and(|notice| {
            !notice.error && notice.created.elapsed() > Duration::from_secs(4)
        }) {
            self.notice = None;
        }
        if let Some(notice) = &self.notice
            && !notice.error
        {
            context.request_repaint_after(
                Duration::from_secs(4).saturating_sub(notice.created.elapsed()),
            );
        }
        #[cfg(feature = "ui-preview")]
        if let Some(mut preview) = self.preview.take() {
            preview.advance(self, context, frame);
            self.preview = Some(preview);
        }
        ui::render(self, context, frame);
    }

    /// 退出时保存应用设置。
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        #[cfg(feature = "ui-preview")]
        if self.preview.is_some() {
            return;
        }
        if self.load_error.is_none()
            && let Err(error) = self.store.save(&self.preferences)
        {
            log::error!("Could not save preferences on exit: {error}");
        }
    }
}
