use super::{ProjectView, SkillsCeoApp};
use crate::{app::Dialog, domain::locale::Text, infrastructure::project};
use eframe::egui;
use std::{io, path::PathBuf};

/// 项目指令文件的编辑草稿。
#[derive(Clone)]
pub struct ProjectInstructionsForm {
    /// 项目根路径。
    pub root: PathBuf,
    /// 编辑前的完整原文。
    pub original: String,
    /// 可编辑正文。
    pub body: String,
    /// 最近一次保存错误。
    pub error: Option<String>,
}

impl ProjectInstructionsForm {
    /// 判断正文是否有未保存修改。
    pub fn dirty(&self) -> bool {
        self.body != self.original.trim_start_matches('\u{feff}')
    }
}

impl SkillsCeoApp {
    /// 打开当前项目的指令编辑器。
    pub fn edit_project_instructions(&mut self) {
        let Some(selection) = &self.selected_project else {
            return;
        };
        let ProjectView::Ready(contents) = &selection.view else {
            return;
        };
        let Ok(Some(body)) = &contents.instructions else {
            return;
        };
        self.dialog = Some(Dialog::ProjectInstructions(ProjectInstructionsForm {
            root: self.preferences.projects[selection.index].root.clone(),
            original: body.clone(),
            body: body.trim_start_matches('\u{feff}').into(),
            error: None,
        }));
    }

    /// 保存项目指令并刷新对应详情。`form` 为草稿，`context` 为窗口上下文。
    pub fn save_project_instructions(
        &mut self,
        form: &ProjectInstructionsForm,
        context: &egui::Context,
    ) -> Result<(), String> {
        project::save_instructions(&form.root, &form.original, &form.body).map_err(|error| {
            if error.kind() == io::ErrorKind::WouldBlock {
                self.text(Text::PromptChanged).into()
            } else {
                format!("{} · {error}", self.text(Text::SaveError))
            }
        })?;
        if let Some(selection) = &self.selected_project
            && self.preferences.projects[selection.index].root == form.root
        {
            self.select_project(selection.index, context);
        }
        self.notify(self.text(Text::Saved).into(), false);
        Ok(())
    }
}
