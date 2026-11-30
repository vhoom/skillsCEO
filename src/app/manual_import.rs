use super::{Page, SkillsCeoApp};
use crate::{
    domain::{
        locale::Text,
        manual_skill::{MalformedSkill, ManualSkillMetadata},
    },
    infrastructure::{manual_skills::ManualSkillStore, paths},
};
use eframe::egui;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::PathBuf,
};

/// 手动导入页面的选择和逐文档草稿。
#[derive(Default)]
pub struct ManualImport {
    /// 当前选中的入口路径。
    pub selected: Option<PathBuf>,
    /// 各入口尚未提交的名字与描述。
    pub drafts: BTreeMap<PathBuf, ManualSkillMetadata>,
    /// 最近一次提交错误。
    pub error: Option<String>,
}

impl SkillsCeoApp {
    /// 打开手动导入页面。`document` 指定要选中的异常入口。
    pub fn open_manual_import(&mut self, document: Option<PathBuf>) {
        if let Some(document) = document {
            self.manual_import.selected = Some(document);
        }
        self.manual_import.error = None;
        self.page = Page::ManualImport;
        self.dialog = None;
    }

    /// 登记手填信息并刷新技能库。`skill` 为异常文档，`metadata` 为用户输入，`context` 为窗口上下文。
    pub fn import_manual_skill(
        &mut self,
        skill: &MalformedSkill,
        metadata: &ManualSkillMetadata,
        context: &egui::Context,
    ) -> Result<(), String> {
        if self.is_scanning() || self.is_file_operation_running() {
            return Err(self.text(Text::Loading).into());
        }
        paths::data_directory()
            .and_then(|directory| {
                ManualSkillStore::new(&directory).register(&skill.path, &skill.hash, metadata)
            })
            .map_err(|error| {
                if error.kind() == io::ErrorKind::WouldBlock {
                    self.text(Text::ManualSkillChanged).into()
                } else {
                    format!("{} · {error}", self.text(Text::SaveError))
                }
            })?;
        let handled: BTreeSet<_> = self
            .malformed_skills
            .iter()
            .filter(|entry| entry.hash == skill.hash)
            .map(MalformedSkill::warning)
            .collect();
        let paths: Vec<_> = self
            .malformed_skills
            .iter()
            .filter(|entry| entry.hash == skill.hash)
            .map(|entry| entry.path.clone())
            .collect();
        self.malformed_skills
            .retain(|entry| entry.hash != skill.hash);
        self.warnings.retain(|warning| !handled.contains(warning));
        for path in paths {
            self.manual_import.drafts.remove(&path);
        }
        self.manual_import.selected = None;
        self.manual_import.error = None;
        self.refresh(context);
        self.notify(self.text(Text::ManualSkillImported).into(), false);
        Ok(())
    }
}
