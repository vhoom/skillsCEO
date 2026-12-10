mod browser;
pub use browser::{PromptBrowser, PromptSort};

use super::{Dialog, SkillsCeoApp};
use crate::{
    domain::{locale::Text, prompt::Prompt},
    infrastructure::prompts::{PromptFile, PromptStore},
};
use eframe::egui;
use std::{io, path::Path};

/// 提示词浏览、编辑和草稿的导航目标。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PromptRoute {
    Browse,
    New,
    NewTemplate,
    Edit(usize),
    LoadTemplate(usize),
    Close,
}

/// 正在填写的文件信息、正文与校验状态。
#[derive(Default)]
pub struct PromptEditor {
    pub original: Option<usize>,
    pub name: String,
    pub description: String,
    pub body: String,
    pub is_template: bool,
    pub focus_name: bool,
    pub error: Option<String>,
}

impl PromptEditor {
    /// 创建待命名的空白草稿。`template` 指定是否存为模板。
    fn blank(template: bool) -> Self {
        Self {
            is_template: template,
            focus_name: true,
            ..Default::default()
        }
    }

    /// 取去除可选 TXT 扩展名后的文件标题。
    fn title(&self) -> &str {
        let name = self.name.trim();
        name.rsplit_once('.')
            .filter(|(_, ext)| ext.eq_ignore_ascii_case("txt"))
            .map_or(name, |(stem, _)| stem)
    }

    /// 返回当前文件名的校验错误。
    pub fn name_error(&self) -> Option<Text> {
        if self.name.trim().is_empty() {
            Some(Text::RequiredName)
        } else if !crate::infrastructure::prompts::valid_title(self.title()) {
            Some(Text::InvalidPromptTitle)
        } else {
            None
        }
    }
}

/// 合并索引中的文件共享编辑器，模板标记由其保存位置持久化。
pub struct PromptLibrary {
    documents: PromptStore,
    templates: PromptStore,
    pub files: Vec<PromptFile>,
    pub order: Vec<usize>,
    pub editor: Option<PromptEditor>,
    pub browser: PromptBrowser,
    pub visible: Vec<usize>,
    pub edit_session: u64,
}

impl PromptLibrary {
    /// 绑定两个纯文本存储位置。`data` 为应用数据根目录。
    pub(super) fn new(data: &Path) -> Self {
        Self {
            documents: PromptStore {
                directory: data.join("prompts"),
            },
            templates: PromptStore {
                directory: data.join("prompt-templates"),
            },
            files: Vec::new(),
            order: Vec::new(),
            editor: None,
            browser: Default::default(),
            visible: Vec::new(),
            edit_session: 0,
        }
    }

    /// 判断文件是否出现在载入菜单中。`index` 为统一列表下标。
    pub fn is_template(&self, index: usize) -> bool {
        self.files[index].path.parent() == Some(self.templates.directory.as_path())
    }

    /// 选择写入目录。`marked` 为“设为模板”的值。
    fn store(&self, marked: bool) -> &PromptStore {
        if marked {
            &self.templates
        } else {
            &self.documents
        }
    }

    /// 重建侧栏的名称顺序与浏览区结果，保留编辑中使用的文件下标。
    fn reindex(&mut self) {
        self.order = (0..self.files.len()).collect();
        self.order
            .sort_by_cached_key(|&i| self.files[i].prompt.title.to_lowercase());
        self.refresh_browser();
    }

    /// 在搜索或排序变化后更新浏览宫格。
    pub fn refresh_browser(&mut self) {
        self.visible = self.browser.matches(&self.files);
        self.visible
            .retain(|&i| self.files[i].path.parent() == Some(self.documents.directory.as_path()));
    }

    /// 取得编辑中的原文件，新建或从模板载入的草稿没有原文件。
    pub fn original(&self) -> Option<&PromptFile> {
        self.editor
            .as_ref()?
            .original
            .map(|index| &self.files[index])
    }

    /// 比较文件名、描述和正文，同时识别新稿的模板标记。
    pub fn dirty(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|editor| match self.original() {
                Some(original) => {
                    original.prompt.body != editor.body
                        || original.prompt.title != editor.title()
                        || original.prompt.description != editor.description
                }
                None => {
                    !editor.name.is_empty()
                        || !editor.description.is_empty()
                        || !editor.body.is_empty()
                        || editor.is_template
                }
            })
    }

    /// 修改当前文件标记；新稿随首次保存落盘。`marked` 为勾选状态。
    pub fn set_template(&mut self, marked: bool) -> io::Result<()> {
        let Some(editor) = &self.editor else {
            return Ok(());
        };
        if let Some(index) = editor.original {
            let original = &self.files[index];
            let file = self.store(marked).save(Some(original), &original.prompt)?;
            self.files[index] = file;
            self.refresh_browser();
        }
        if let Some(editor) = &mut self.editor {
            editor.is_template = marked;
        }
        Ok(())
    }

    /// 保存当前草稿并同步编辑基线。
    fn save(&mut self) -> io::Result<()> {
        let editor = self.editor.as_ref().ok_or(io::ErrorKind::InvalidInput)?;
        let file = self.store(editor.is_template).save(
            self.original(),
            &Prompt {
                title: editor.title().into(),
                body: editor.body.clone(),
                description: editor.description.trim().into(),
            },
        )?;
        let index = if let Some(index) = editor.original {
            self.files[index] = file;
            index
        } else {
            self.files.push(file);
            self.files.len() - 1
        };
        let original = &self.files[index];
        let editor = self.editor.as_mut().unwrap();
        editor.original = Some(index);
        editor.name = original
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        editor.description.clone_from(&original.prompt.description);
        editor.error = None;
        self.reindex();
        Ok(())
    }
}

impl SkillsCeoApp {
    /// 读取本地 TXT 和描述，编辑期间保持草稿及其文件快照。
    pub fn open_prompts(&mut self) {
        if self.prompts.editor.is_some() {
            return;
        }
        let mut warnings = Vec::new();
        let pending = self.preferences.prompts.len();
        self.preferences
            .prompts
            .retain(|prompt| match self.prompts.documents.import(prompt) {
                Ok(()) => false,
                Err(error) => {
                    warnings.push(format!("{} · {error}", prompt.title));
                    true
                }
            });
        if pending != self.preferences.prompts.len() {
            self.save();
        }
        self.prompts.files.clear();
        for store in [&self.prompts.documents, &self.prompts.templates] {
            match store.load() {
                Ok((files, notices)) => {
                    self.prompts.files.extend(files);
                    warnings.extend(notices);
                }
                Err(error) => warnings.push(format!("{} · {error}", store.directory.display())),
            }
        }
        self.prompts.reindex();
        if !warnings.is_empty() {
            self.notify(warnings.join("\n"), true);
        }
    }

    /// 切换工作区，有修改时先保存或放弃。`next` 为目标，`context` 为窗口上下文。
    pub fn navigate_prompt(&mut self, next: PromptRoute, context: &egui::Context) {
        if self.prompts.dirty() {
            self.dialog = Some(Dialog::UnsavedPrompt(next));
        } else {
            self.switch_prompt(next, context);
        }
    }

    /// 打开正文或复制模板原文到新稿。`next` 为目标，`context` 用于关闭窗口。
    pub fn switch_prompt(&mut self, next: PromptRoute, context: &egui::Context) {
        self.dialog = None;
        self.prompts.edit_session += 1;
        self.prompts.editor = match next {
            PromptRoute::Browse | PromptRoute::Close => None,
            PromptRoute::New | PromptRoute::NewTemplate => {
                Some(PromptEditor::blank(next == PromptRoute::NewTemplate))
            }
            PromptRoute::Edit(index) => Some(PromptEditor {
                original: Some(index),
                name: self.prompts.files[index]
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                description: self.prompts.files[index].prompt.description.clone(),
                body: self.prompts.files[index].prompt.body.clone(),
                is_template: self.prompts.is_template(index),
                ..Default::default()
            }),
            PromptRoute::LoadTemplate(index) => Some(PromptEditor {
                body: self.prompts.files[index].prompt.body.clone(),
                focus_name: true,
                ..Default::default()
            }),
        };
        match next {
            PromptRoute::Browse => self.open_prompts(),
            PromptRoute::Close => context.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }

    /// 保存表单并执行后续导航。`after` 为可选目标，`context` 为窗口上下文。
    pub fn save_prompt(&mut self, after: Option<PromptRoute>, context: &egui::Context) {
        if self.is_removing_prompt() {
            return;
        }
        let Some(editor) = self.prompts.editor.as_ref() else {
            return;
        };
        let error = if let Some(key) = editor.name_error() {
            Some(self.text(key).to_owned())
        } else {
            self.prompts
                .save()
                .err()
                .map(|error| self.prompt_error(&error))
        };
        if let Some(error) = error {
            if let Some(editor) = &mut self.prompts.editor {
                editor.error = Some(error);
                editor.focus_name = true;
            }
            return;
        }
        if let Some(next) = after {
            self.switch_prompt(next, context);
        }
        self.notify(self.text(Text::Saved).into(), false);
    }

    /// 判断是否有提示词文件正在删除。
    pub fn is_removing_prompt(&self) -> bool {
        matches!(self.file_operation_status(), Some(Text::DeletingPrompt))
    }

    /// 在后台核对并删除文件。`index` 为已确认的文件下标，`context` 用于通知完成。
    pub fn remove_prompt(&mut self, index: usize, context: &egui::Context) {
        if self.is_busy() {
            return;
        }
        let Some(file) = self.prompts.files.get(index).cloned() else {
            return;
        };
        self.start_operation(Text::DeletingPrompt, context, move || {
            let result = PromptStore::remove(&file);
            super::file_operations::Outcome::PromptRemoval(file.path, result)
        });
    }

    /// 同步已删除的文件和当前草稿。`path` 为原路径，`result` 为后台核对及删除结果。
    pub(super) fn finish_prompt_removal(&mut self, path: &Path, result: io::Result<()>) {
        if let Err(error) = result {
            self.notify(self.prompt_error(&error), true);
            return;
        }
        self.notify(self.text(Text::LocationDeleted).into(), false);
        let Some(index) = self.prompts.files.iter().position(|f| f.path == path) else {
            return;
        };
        self.prompts.files.remove(index);
        let current = self
            .prompts
            .editor
            .as_mut()
            .and_then(|e| e.original.as_mut());
        let deleted = match current {
            Some(original) if *original == index => true,
            Some(original) => {
                if *original > index {
                    *original -= 1;
                }
                false
            }
            None => false,
        };
        self.prompts.reindex();
        if deleted {
            self.prompts.edit_session += 1;
            self.prompts.editor = Some(PromptEditor::blank(false));
        }
    }

    /// 复制完整正文。`index` 为文件下标，`context` 为剪贴板上下文。
    pub fn copy_prompt(&mut self, index: usize, context: &egui::Context) {
        context.copy_text(self.prompts.files[index].prompt.body.clone());
        self.notify(self.text(Text::Copied).into(), false);
    }

    /// 复制编辑中的正文。`context` 为剪贴板上下文。
    pub fn copy_prompt_draft(&mut self, context: &egui::Context) {
        let Some(editor) = &self.prompts.editor else {
            return;
        };
        context.copy_text(editor.body.clone());
        self.notify(self.text(Text::Copied).into(), false);
    }

    /// 复制正文、描述和模板标记，并聚焦新稿名称。
    pub fn duplicate_prompt(&mut self) {
        if let Some(editor) = &mut self.prompts.editor {
            editor.original = None;
            editor.name.clear();
            editor.focus_name = true;
            editor.error = None;
            self.prompts.edit_session += 1;
        }
    }

    /// 在系统文件管理器中打开当前文件所在的文件夹。
    pub fn open_prompt_folder(&mut self) {
        let Some(folder) = self.prompts.original().and_then(|file| file.path.parent()) else {
            return;
        };
        if let Err(error) = crate::infrastructure::directories::open(folder) {
            self.notify(self.prompt_error(&error), true);
        }
    }

    /// 格式化文本文件错误。`error` 为文件名校验或磁盘操作的错误。
    pub fn prompt_error(&self, error: &io::Error) -> String {
        match error.kind() {
            io::ErrorKind::AlreadyExists => self.text(Text::Duplicate).into(),
            io::ErrorKind::InvalidInput => self.text(Text::InvalidPromptTitle).into(),
            io::ErrorKind::WouldBlock => self.text(Text::PromptChanged).into(),
            _ => format!("{} · {error}", self.text(Text::PromptFileError)),
        }
    }
}
