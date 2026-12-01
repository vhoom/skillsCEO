use super::SkillsCeoApp;
use crate::{
    domain::{locale::Text, preferences::Project},
    infrastructure::project::ProjectContents,
};
use eframe::egui;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
};

mod instructions;
pub use instructions::ProjectInstructionsForm;

impl SkillsCeoApp {
    /// 准备项目技能删除确认。`document` 为入口，`hash` 为内容摘要。
    pub fn confirm_project_removal(&mut self, document: &Path, hash: &str) {
        if self.is_busy() {
            return;
        }
        let Some(selection) = &self.selected_project else {
            return;
        };
        match crate::infrastructure::project::ProjectRemoval::prepare(
            &selection.root,
            document,
            hash,
        ) {
            Ok(removal) => self.dialog = Some(super::Dialog::DeleteProjectSkill(removal)),
            Err(error) => self.removal_error(error),
        }
    }
}

/// 所选项目及最近一次读取结果。
pub struct ProjectSelection {
    /// 登记的项目根路径。
    pub root: PathBuf,
    pub view: ProjectView,
}

/// 项目详情的后台读取状态。
pub enum ProjectView {
    Loading(mpsc::Receiver<io::Result<ProjectContents>>),
    Ready(ProjectContents),
    Failed(String),
}

impl ProjectSelection {
    /// 接收当前项目的后台读取结果。
    pub(super) fn poll(&mut self) {
        if let ProjectView::Loading(receiver) = &self.view {
            self.view = match receiver.try_recv() {
                Ok(Ok(contents)) => ProjectView::Ready(contents),
                Ok(Err(error)) => {
                    log::warn!("Could not read project: {error}");
                    ProjectView::Failed(error.to_string())
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    ProjectView::Failed("Project read interrupted".into())
                }
                Err(mpsc::TryRecvError::Empty) => return,
            };
        }
    }
}

impl SkillsCeoApp {
    /// 选择并读取项目。`index` 为登记下标，`context` 用于读取完成后刷新界面。
    pub fn select_project(&mut self, index: usize, context: &egui::Context) {
        if let Some(project) = self.preferences.projects.get(index) {
            self.load_project(project.root.clone(), context);
        }
    }

    /// 返回当前选中项目的登记下标。
    pub fn selected_project_index(&self) -> Option<usize> {
        let root = &self.selected_project.as_ref()?.root;
        self.preferences
            .projects
            .iter()
            .position(|project| &project.root == root)
    }

    /// 若项目仍处于选中状态则重新读取。`root` 为项目根路径，`context` 用于刷新界面。
    pub(super) fn reload_project(&mut self, root: &Path, context: &egui::Context) {
        if self
            .selected_project
            .as_ref()
            .is_some_and(|selection| selection.root == root)
        {
            self.load_project(root.to_owned(), context);
        }
    }

    /// 后台读取项目内容。`root` 为项目根路径，`context` 用于读取完成后刷新界面。
    fn load_project(&mut self, root: PathBuf, context: &egui::Context) {
        let path = root.clone();
        let receiver = super::worker::run("project-read", context, move || {
            ProjectContents::read(&path)
        });
        self.selected_project = Some(ProjectSelection {
            root,
            view: ProjectView::Loading(receiver),
        });
    }

    /// 登记并选中项目。`root` 为已有目录的绝对路径，`context` 用于刷新界面。
    pub fn add_project_root(&mut self, root: &Path, context: &egui::Context) -> Result<(), String> {
        if !root.is_absolute() || !root.is_dir() {
            return Err(self.text(Text::InvalidPath).into());
        }
        let canonical = fs::canonicalize(root).map_err(|error| error.to_string())?;
        if let Some(index) = self.preferences.projects.iter().position(|project| {
            project.root == root
                || fs::canonicalize(&project.root).is_ok_and(|existing| existing == canonical)
        }) {
            self.select_project(index, context);
            return Ok(());
        }
        let index = self.preferences.projects.len();
        self.preferences.projects.push(Project {
            name: root
                .file_name()
                .unwrap_or(root.as_os_str())
                .to_string_lossy()
                .into_owned(),
            root: root.to_owned(),
        });
        if !self.save() {
            self.preferences.projects.pop();
            return Err(self
                .notice
                .as_ref()
                .map(|n| n.message.clone())
                .unwrap_or_else(|| self.text(Text::SaveError).into()));
        }
        self.select_project(index, context);
        Ok(())
    }

    /// 创建并登记文件夹。`parent` 为上级路径，`name` 为目录名，`context` 用于刷新界面。
    pub fn create_project_folder(
        &mut self,
        parent: &Path,
        name: &str,
        context: &egui::Context,
    ) -> Result<(), String> {
        let name = name.trim();
        if !parent.is_absolute() || Path::new(name).file_name() != Some(std::ffi::OsStr::new(name))
        {
            return Err(self.text(Text::InvalidFolderName).into());
        }
        let root = parent.join(name);
        fs::create_dir(&root).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                self.text(Text::DestinationExists).into()
            } else {
                error.to_string()
            }
        })?;
        self.add_project_root(&root, context).inspect_err(|_| {
            let _ = fs::remove_dir(&root);
        })
    }

    /// 创建选中项目的指令文件。`context` 用于刷新文件内容。
    pub fn add_project_agents_file(&mut self, context: &egui::Context) {
        let Some(selection) = &self.selected_project else {
            return;
        };
        let root = selection.root.clone();
        let result = fs::File::create_new(root.join("AGENTS.md"));
        self.reload_project(&root, context);
        if let Err(error) = result
            && error.kind() != io::ErrorKind::AlreadyExists
        {
            self.notify(error.to_string(), true);
        }
    }
}
