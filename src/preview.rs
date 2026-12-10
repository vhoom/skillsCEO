use crate::{
    app::{Dialog, DirectoryNameForm, DirectoryNameTarget, Page, SettingsPage, SkillsCeoApp},
    domain::{
        catalog::Collection,
        directory::{DirectoryNameError, DirectoryRole, SkillOperation},
        locale::Locale,
        preferences::ThemeMode,
    },
    ui::{theme, window},
};
use eframe::egui;
use std::path::{Path, PathBuf};

mod native;

/// 可选的真实窗口渲染导出，不注入 Windows 输入，不依赖桌面控制通道。
pub struct PreviewCapture {
    /// 当前待导出的画面序号。
    scene: usize,
    /// 稳定布局帧数，等待字体、窗口尺寸及扫描结果更新。
    settled_frames: usize,
    /// 是否已向图形后端申请截图。
    requested: bool,
    /// 本地导出目录。
    directory: PathBuf,
    /// 是否为标签管理预览注入了临时标签。
    demo_tags_added: bool,
    /// 手动导入画面使用的异常入口目录。
    malformed_fixture: Option<tempfile::TempDir>,
}

/// 固定画面列表覆盖两种语言、昼夜主题、最小窗口和技能详情。
const SCENES: [&str; 35] = [
    "01-tag-manager-light-zh",
    "02-library-dark-en",
    "03-settings-light-zh",
    "04-settings-dark-en",
    "05-library-narrow-en",
    "06-skill-details-zh",
    "07-settings-system-zh",
    "08-directory-warnings-zh",
    "09-skill-directories-zh",
    "10-managed-agents-zh",
    "11-linked-skill-zh",
    "12-agent-link-operation-zh",
    "13-skills-center-zh",
    "14-skill-directories-dark-en",
    "15-skill-directories-narrow-en",
    "16-add-agent-name-zh",
    "17-rename-skill-name-zh",
    "18-rename-agent-name-en",
    "19-agent-name-required-zh",
    "20-duplicate-skills-zh",
    "21-quick-copy-zh",
    "22-batch-quick-copy-zh",
    "23-batch-quick-copy-narrow-en",
    "24-malformed-warnings-zh",
    "25-manual-import-zh",
    "26-manual-import-dark-en",
    "27-manual-import-narrow-zh",
    "28-groups-light-zh",
    "29-groups-dark-en",
    "30-import-light-zh",
    "31-import-dark-en",
    "32-prompts-light-zh",
    "33-about-light-zh",
    "34-prompt-editor-zh",
    "35-new-prompt-narrow-dark-en",
];

impl PreviewCapture {
    /// `directory` 为应用唯一数据目录；仅显式包含 `--capture-ui` 时启用。
    pub fn from_args(directory: &Path) -> Option<Self> {
        std::env::args()
            .any(|argument| argument == "--capture-ui")
            .then(|| Self {
                scene: 0,
                settled_frames: 0,
                requested: false,
                directory: directory.join("previews"),
                demo_tags_added: false,
                malformed_fixture: None,
            })
    }

    /// `app` 是真实界面状态，`context` 是原生图形上下文；依序导出后关闭窗口，且不保存预览偏好。
    pub fn advance(
        &mut self,
        app: &mut SkillsCeoApp,
        context: &egui::Context,
        frame: &eframe::Frame,
    ) {
        let screenshot = context.input(|input| {
            input.events.iter().find_map(|event| {
                if let egui::Event::Screenshot { image, .. } = event {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if self.requested
            && let Some(image) = screenshot
        {
            if let Err(error) = self.save_image(&image) {
                eprintln!("Preview capture failed: {error}");
                context.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            println!("Captured {}", SCENES[self.scene]);
            self.scene += 1;
            self.settled_frames = 0;
            self.requested = false;
        }
        if self.scene >= SCENES.len() {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let english = matches!(
            self.scene,
            1 | 3 | 4 | 13 | 14 | 17 | 22 | 25 | 28 | 30 | 34
        );
        let dark = if self.scene == 6 {
            context.system_theme().unwrap_or(egui::Theme::Light) == egui::Theme::Dark
        } else {
            matches!(self.scene, 1 | 3 | 13 | 17 | 22 | 25 | 28 | 30 | 34)
        };
        app.preferences.locale = if english { Locale::EnUs } else { Locale::ZhCn };
        app.preferences.theme = if self.scene == 6 {
            ThemeMode::System
        } else if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        theme::set_mode(context, app.preferences.theme);
        app.page = if self.scene == 32 {
            Page::Settings
        } else if matches!(self.scene, 31 | 33 | 34) {
            Page::Prompts
        } else if matches!(self.scene, 29 | 30) {
            Page::Import
        } else if matches!(self.scene, 27 | 28) {
            Page::Groups
        } else if matches!(self.scene, 24..=26) {
            Page::ManualImport
        } else if matches!(
            self.scene,
            2 | 3 | 6 | 8 | 9 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18
        ) {
            Page::Settings
        } else {
            Page::Library
        };
        app.settings_page = match self.scene {
            32 => SettingsPage::About,
            8 | 12 | 13 | 14 | 16 => SettingsPage::Skills,
            9 | 11 | 15 | 17 | 18 => SettingsPage::Agents,
            _ => SettingsPage::General,
        };
        if self.settled_frames == 0 {
            if matches!(self.scene, 20..=22) {
                app.clear_filters();
                if self.scene != 20 {
                    app.selected_paths
                        .extend(app.skills.iter().take(2).map(|skill| skill.path.clone()));
                }
            }
            if matches!(self.scene, 31 | 33 | 34) {
                app.open_prompts();
            }
            if matches!(self.scene, 33 | 34) {
                let route = app
                    .prompts
                    .order
                    .first()
                    .filter(|_| self.scene == 33)
                    .map_or(crate::app::PromptRoute::New, |&i| {
                        crate::app::PromptRoute::Edit(i)
                    });
                app.switch_prompt(route, context);
            }
            app.tag_manager_open = self.scene == 0;
            app.tag_name_input.clear();
            if self.scene == 0 && !app.is_scanning() {
                if app.preferences.tags.is_empty() {
                    app.preferences.tags = ["写作", "研发", "效率工具", "本地工作流", "团队共享"]
                        .into_iter()
                        .map(|name| Collection {
                            name: name.into(),
                            ..Default::default()
                        })
                        .collect();
                    self.demo_tags_added = true;
                }
            } else if self.demo_tags_added {
                app.preferences.tags.clear();
                self.demo_tags_added = false;
            }
            app.preferences.agent_skill_operation = SkillOperation::default();
            if self.scene == 10
                && let Some(skill) = app.skills.iter().find(|skill| {
                    skill.directory_kind != crate::domain::directory::DirectoryKind::Normal
                })
            {
                app.search = skill.name.clone();
            }
            app.duplicate_view = (self.scene == 19).then_some(0);
            app.dialog = if (15..=18).contains(&self.scene) {
                let role = if self.scene == 16 {
                    DirectoryRole::Skills
                } else {
                    DirectoryRole::Agents
                };
                app.preferences.directories(role).first().map(|entry| {
                    Dialog::DirectoryName(DirectoryNameForm {
                        role,
                        target: if matches!(self.scene, 15 | 18) {
                            DirectoryNameTarget::Add(entry.path.clone().into())
                        } else {
                            DirectoryNameTarget::Rename(entry.path.clone())
                        },
                        name: match self.scene {
                            16 => "团队共享的技能与自动化工作流来源目录名称".into(),
                            17 => "团队智能助手共享技能目录管理工具".into(),
                            _ => String::new(),
                        },
                        error: (self.scene == 18).then_some(DirectoryNameError::Required),
                        focus_name: false,
                    })
                })
            } else if self.scene == 7 {
                Some(Dialog::Warnings)
            } else if self.scene == 5 {
                app.skills
                    .first()
                    .map(|skill| Dialog::Details(skill.id.clone()))
            } else {
                None
            };
            context.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                if matches!(self.scene, 4 | 14 | 22 | 26 | 34) {
                    egui::Vec2::from(window::MIN_SIZE)
                } else {
                    egui::Vec2::from(window::DEFAULT_SIZE)
                },
            ));
        }
        if !self.prepare_manual_scene(app, context) {
            context.request_repaint();
            return;
        }
        if !app.is_scanning() {
            self.settled_frames += 1;
        }
        if self.settled_frames >= 8 && !self.requested {
            let size = if matches!(self.scene, 4 | 14 | 22 | 26 | 34) {
                window::MIN_SIZE
            } else {
                window::DEFAULT_SIZE
            };
            if let Err(error) = native::record(
                frame,
                SCENES[self.scene],
                dark,
                size,
                self.scene == 0,
                &self.directory,
            ) {
                eprintln!("Native window inspection failed: {error}");
            }
            context.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            self.requested = true;
        }
        context.request_repaint();
    }

    /// 准备异常入口与手动导入预览。`app` 为应用，`context` 为窗口上下文。
    fn prepare_manual_scene(&mut self, app: &mut SkillsCeoApp, context: &egui::Context) -> bool {
        if !(23..=26).contains(&self.scene) {
            return true;
        }
        if self.malformed_fixture.is_none() {
            let prepared = (|| -> std::io::Result<tempfile::TempDir> {
                let directory = tempfile::tempdir()?;
                for (name, markdown) in [
                    (
                        "web-access",
                        "---\nname web-access\ndescription 从网页读取内容\n---\n# Web access\n\n技能名称：Web access\n技能描述：读取网页并整理正文，保留来源链接。\n\n复制上方名称和描述，填入对应字段。\n",
                    ),
                    (
                        "writing-guide",
                        "# Writing guide\n\n帮助整理文章结构和编辑文字。\n",
                    ),
                ] {
                    let folder = directory.path().join(name);
                    std::fs::create_dir(&folder)?;
                    std::fs::write(folder.join("SKILL.md"), markdown)?;
                }
                Ok(directory)
            })();
            let directory = match prepared {
                Ok(directory) => directory,
                Err(error) => {
                    eprintln!("Manual import preview failed: {error}");
                    context.send_viewport_cmd(egui::ViewportCommand::Close);
                    return false;
                }
            };
            let scan = crate::infrastructure::files::FileSkillRepository { center: None }
                .scan_with_metadata(
                    &[crate::domain::directory::DirectoryEntry::from_path(
                        directory.path(),
                    )],
                    &Default::default(),
                );
            app.malformed_skills = scan.malformed_skills;
            app.warnings = scan.warnings;
            app.manual_import = Default::default();
            self.malformed_fixture = Some(directory);
        }
        if self.settled_frames == 0 {
            if self.scene == 23 {
                app.dialog = Some(Dialog::Warnings);
            } else if self.scene == 25
                && let Some(skill) = app.malformed_skills.first()
            {
                app.manual_import.drafts.insert(
                    skill.path.clone(),
                    crate::domain::manual_skill::ManualSkillMetadata {
                        name: "Web access".into(),
                        description:
                            "Read web pages, summarize their content, and preserve source links."
                                .into(),
                    },
                );
            }
        }
        true
    }

    /// `image` 是后端返回的像素，直接保存为 PNG，避免窗口遮挡影响检查结果。
    fn save_image(&self, image: &egui::ColorImage) -> Result<(), String> {
        std::fs::create_dir_all(&self.directory).map_err(|error| error.to_string())?;
        let pixels: Vec<u8> = image
            .pixels
            .iter()
            .flat_map(|pixel| pixel.to_array())
            .collect();
        image::save_buffer(
            self.directory.join(format!("{}.png", SCENES[self.scene])),
            &pixels,
            image.size[0] as u32,
            image.size[1] as u32,
            image::ColorType::Rgba8,
        )
        .map_err(|error| error.to_string())
    }
}
