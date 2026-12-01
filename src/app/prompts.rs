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

/// 保存弹窗的文件名、描述与后续导航。
#[derive(Clone)]
pub struct PromptSaveForm {
    pub name: String,
    pub description: String,
    pub after: Option<PromptRoute>,
    pub error: Option<String>,
    pub focus: bool,
}

/// 普通文本草稿，载入模板时创建一份独立的新稿。
#[derive(Default)]
pub struct PromptEditor {
    pub original: Option<usize>,
    pub body: String,
    pub is_template: bool,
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

    /// 比较草稿正文，新稿同时考虑尚未保存的模板标记。
    pub fn dirty(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|editor| match self.original() {
                Some(original) => original.prompt.body != editor.body,
                None => !editor.body.is_empty() || editor.is_template,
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

    /// 保存普通文本。`filename` 可含 TXT 扩展名，`description` 可留空。
    fn save(&mut self, filename: &str, description: &str) -> io::Result<usize> {
        let editor = self.editor.as_ref().ok_or(io::ErrorKind::InvalidInput)?;
        let name = filename.trim();
        let title = name
            .rsplit_once('.')
            .filter(|(_, ext)| ext.eq_ignore_ascii_case("txt"))
            .map_or(name, |(stem, _)| stem);
        let file = self.store(editor.is_template).save(
            self.original(),
            &Prompt {
                title: title.into(),
                body: editor.body.clone(),
                description: description.trim().into(),
            },
        )?;
        let index = if let Some(index) = editor.original {
            self.files[index] = file;
            index
        } else {
            self.files.push(file);
            self.files.len() - 1
        };
        self.reindex();
        Ok(index)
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
            self.name_prompt(Some(next));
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
            PromptRoute::New => Some(PromptEditor::default()),
            PromptRoute::NewTemplate => Some(PromptEditor {
                is_template: true,
                ..Default::default()
            }),
            PromptRoute::Edit(index) => Some(PromptEditor {
                original: Some(index),
                body: self.prompts.files[index].prompt.body.clone(),
                is_template: self.prompts.is_template(index),
            }),
            PromptRoute::LoadTemplate(index) => Some(PromptEditor {
                body: self.prompts.files[index].prompt.body.clone(),
                ..Default::default()
            }),
        };
        match next {
            PromptRoute::Browse => self.open_prompts(),
            PromptRoute::Close => context.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }

    /// 打开命名表单。`after` 为保存或放弃后要执行的导航。
    pub fn name_prompt(&mut self, after: Option<PromptRoute>) {
        let original = self.prompts.original();
        self.dialog = Some(Dialog::PromptName(PromptSaveForm {
            name: original
                .and_then(|file| file.path.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            description: original
                .map(|f| f.prompt.description.clone())
                .unwrap_or_default(),
            after,
            error: None,
            focus: true,
        }));
    }

    /// 提交命名表单。`form` 为文件名和描述，`context` 用于后续导航。
    pub fn save_named_prompt(
        &mut self,
        form: &PromptSaveForm,
        context: &egui::Context,
    ) -> Result<(), String> {
        let index = self
            .prompts
            .save(&form.name, &form.description)
            .map_err(|error| self.prompt_error(&error))?;
        self.switch_prompt(form.after.unwrap_or(PromptRoute::Edit(index)), context);
        self.notify(self.text(Text::Saved).into(), false);
        Ok(())
    }

    /// 删除文件；删除正在编辑的文件时打开空白编辑器。`index` 为文件下标，`context` 为窗口上下文。
    pub fn remove_prompt(&mut self, index: usize, context: &egui::Context) {
        if let Err(error) = self.prompts.documents.remove(&self.prompts.files[index]) {
            self.notify(self.prompt_error(&error), true);
            return;
        }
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
            self.switch_prompt(PromptRoute::New, context);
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

    /// 把当前正文和模板标记转为未保存的新稿，原文件保持不变。
    pub fn duplicate_prompt(&mut self) {
        if let Some(editor) = &mut self.prompts.editor {
            editor.original = None;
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
