# 开发辅助与实现边界

## 构建和开发导出

| 功能/条件 | 实际效果 |
| --- | --- |
| `cargo build` / `cargo run` | 默认 Debug，构建/运行本机目标；数据位置为编译时项目目录的 `.skillceo/` |
| 应用版本 | 每次构建自动读取构建机器的本地日期，使用 `(年份 - 2025).月份.日期`，例如 `2026-12-01 → 1.12.1`、`2027-01-02 → 2.1.2`；跨天再次构建会更新，无须修改源码；已生成程序的版本不随启动日期变化 |
| 版本使用位置 | 关于页、启动日志、Windows exe 的字符串与数字版本属性共用构建版本；Cargo 包版本仅为内部元数据，不作为应用版本 |
| `scripts/package-windows.ps1` | 默认构建 x64、x86 Release，指定 `-Configuration Debug` 时构建 Debug；从生成 exe 的产品版本属性读取版本，输出 `dist/SkillsCEO-<版本>-windows-<架构>.exe`，不另行计算日期 |
| `cargo win64` | Debug 构建 `x86_64-pc-windows-msvc` |
| `cargo win32` | Debug 构建 `i686-pc-windows-msvc` |
| `cargo winarm64` | Debug 构建 `aarch64-pc-windows-msvc` |
| Windows 程序图标 | `build.rs` 把 `assets/brand/logo.ico` 嵌入 exe，资源管理器和快捷方式显示该图标；窗口和任务栏图标由运行时 `logo.png` 设置 |
| 构建目标依赖缺失 | 需要对应 Rust target、Windows SDK 和 MSVC；别名不负责安装环境 |
| GitHub 多平台 workflow | `.github/workflows/build.yml` 在 main 推送或手动触发时构建；Windows x64/x86/ARM64、Linux x64/ARM64 独立矩阵，默认 Release，可手工选 Debug；上传各目标二进制，文件名与 Cargo 目标名一致：Windows 为 `SkillsCEO.exe`，Linux 为 `SkillsCEO`，路径区分大小写；不创建 Release |
| `ui-preview` 编译 feature | 加入 PNG 和原生窗口检测依赖；仅编译 feature 不自动截图 |
| `cargo run --features ui-preview -- --capture-ui` | 启用 27 个固定场景，等待扫描完成和稳定帧后导出 PNG 到数据目录 `previews/`，完成后关闭窗口 |
| 截图覆盖 | 中英/明暗、窄窗口、技能详情、目录提醒、统一管理、链接模式、目录命名校验、重复视图、标签管理、项目技能、AGENTS.md 编辑、项目技能删除确认、异常提醒手动入口及手动导入页面；不包含提示词或 ZIP 导入页面专项截图 |
| Windows 截图附加报告 | 每场景写原生窗口 JSON，检查标题栏明暗、DPI 换算后的客户区尺寸；首场景还检查居中偏差及完整外框位于工作区内，避免任务栏遮挡，容差 2 像素/逻辑像素（分别对应位置/尺寸） |
| 原生检测失败 | 输出标准错误；不会因此中止下一张截图；PNG 保存失败则请求退出 |
| 非 Windows 预览 | 原生窗口检测函数不执行 Windows 查询；仍可走 PNG 截图流程 |
| 预览的数据保护范围 | 禁止受管移动、不保存位置索引和退出偏好；启动读取配置时的默认目录初始化仍可能保存，不能视为完全只读沙箱 |

## 默认目录

默认技能来源共 25 项，为用户主目录下这些名称的 `skills/`：

`.agents`、`.bailian`、`.cc-switch`、`.cherrystudio`、`.codex`、`.copilot`、`.cursor`、`.dsh`、`.gemini`、`.grok`、`.hermes`、`.junie`、`.kilocode`、`.kimi`、`.kiro`、`.lingma`、`.minimax`、`.openclaw`、`.pi`、`.qoder`、`.qwen`、`.trae`、`.windsurf`、`.workbuddy`、`.zcode`。

| Agent 名称 | 默认目标（相对主目录） |
| --- | --- |
| codex | `.codex/skills` |
| claude-cli | `.claude/skills` |
| gemini-cli | `.gemini/skills` |
| dsh | `.dsh/skills` |
| OpenClaw | `.openclaw/skills` |
| Pi | `.pi/agent/skills` |

默认配置不代表这些应用一定安装或目录一定存在；扫描时按实际磁盘结果处理。来源 `.pi/skills/` 与 Agent `.pi/agent/skills` 是两个不同的预设位置。

## 当前能力边界

- 这是本地文件管理应用；当前业务代码没有远程技能市场、在线搜索、Git 拉取、账号登录、云同步、技能执行、模型调用或提示词执行能力。
- SKILL 原文仅阅读、复制和交给系统程序打开，没有内置技能编辑器。资源参与复制和整目录判重，但不单独浏览或版本管理。
- 项目提供登记、创建、查看、技能删除和 AGENTS.md 编辑；没有项目改名、取消登记或删除整个项目的入口。
- 技能组可改名与说明；标签仅新建和删除，没有标签改名入口。删除组/标签不删技能文件。
- 普通技能库没有任意技能直接删除或任意文件批量删除；重复位置页提供带副本保护的清理，项目详情提供项目内技能删除，均有路径及共享链接保护。
- 无自动覆盖、冲突合并、撤销、回收站或批量操作整体回滚。查重的入口哈希不能证明资源文件也一致。
- 技能库是扫描快照；来源、Agent 和仓库目录变化后自动重扫，存在自动管理目录时同时收纳；项目需重新选择/刷新，提示词编辑中不重载磁盘。
- 语言、主题、Agent 安装策略、收藏保存失败时，内存修改保留；目录及集合变更通常回滚。各模块不能统一假定保存失败会恢复界面。
- 图标和“不可用”外观不必然等于禁用点击：Agent 按钮会解释原因或重新核实目标。
- 当前没有持久化搜索/排序/折叠/选择/草稿恢复机制；重启后恢复的是文件和偏好。

## 代码覆盖索引

| 目录/模块 | 责任 | 对应文档 |
| --- | --- | --- |
| `main.rs`、`app.rs`、`domain/` | 应用启动、状态和持久化模型、翻译、内容身份 | 01、02 |
| `defaults/`、`infrastructure/defaults.rs`、`paths.rs`、`preferences.rs`、`skill_index.rs` | 默认目录、数据路径和配置/索引存储 | 01、08 |
| `infrastructure/files.rs`、`discovery.rs`、`directories.rs` | 文件扫描、入口发现、链接识别、系统目录操作 | 01、02、05 |
| `app/collections.rs`、`selection.rs`、`ui/library.rs`、`groups*`、`tag_manager.rs`、`collection_menu.rs`、`batch_actions.rs`、`skill_selection.rs` | 筛选、组标签、成员和选择 | 02、05 |
| `app/directories.rs`、`ui/directory_name.rs`、`ui/settings.rs` | 配置目录增删改、命名、设置 | 01、04 |
| `app/agent_install.rs`、`file_operations.rs`、`install_report.rs`、`infrastructure/installation*`、`links.rs`、`ui/agent_button.rs`、`skill_actions.rs` | 安装状态、复制、链接、后台结果 | 03 |
| `app/projects.rs`、`infrastructure/project.rs`、`ui/projects*` | 项目登记、读取和指令文件 | 03 |
| `app/management.rs`、`infrastructure/management*`、`ui/managed_sources.rs` | 管理检测、保护和迁移 | 04 |
| `app/file_operations/junctions.rs`、`infrastructure/removal*`、`ui/duplicates.rs` | 位置删除、批量联接删除 | 05 |
| `app/prompts*`、`infrastructure/prompts*`、`ui/prompts*` | 提示词与模板读写 | 06 |
| `app/import.rs`、`infrastructure/import.rs`、`ui/import_skills.rs` | 文件夹/ZIP 导入 | 07 |
| `ui/mod.rs`、`navigation.rs`、`dialogs.rs`、`dialog_buttons.rs`、`chrome.rs`、`widgets.rs`、`icons.rs`、`theme*`、`window.rs` | 页面组织、弹窗、键盘、公共组件、主题和窗口 | 01–07 |
| `preview*`、`.cargo/config.toml`、`.github/workflows/windows-build.yml`、`Cargo.toml`、`build.rs` | 开发截图、平台构建和依赖配置 | 08 |

本目录不把项目 `skills/` 下供开发使用的第三方设计资料当作 SkillsCEO 已实现的运行功能；运行能力以上述 `src/` 代码及构建配置为准。
