<p align="center">
  <img src="assets/brand/logo.png" width="96" alt="SkillsCEO logo">
</p>

<h1 align="center">SkillsCEO</h1>

<p align="center">本地管理 AI Skills、提示词与项目指令的桌面工具</p>

<p align="center">
  简体中文 ·
  <a href="README.en.md">English</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <a href="#主要功能">主要功能</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="#使用方式">使用方式</a> ·
  <a href="docs/README.md">详细文档</a>
</p>

---

SkillsCEO 基于 Rust 和 eframe / egui，集中浏览各个 Agent 的 `SKILL.md`，通过收藏、标签和技能组整理技能，并将技能添加到 Agent 或项目。提示词以本地 TXT 文件保存，支持编辑、搜索和模板复用。

## 主要功能

| 功能 | 说明 |
| --- | --- |
| 技能库 | 扫描本地技能目录，按名称、描述和路径搜索，组合筛选来源、技能组、标签与收藏 |
| 技能整理 | 收藏、标签、技能组、全选与反选，以及多技能批量操作 |
| Agent 管理 | 配置目标目录，添加或移除技能，选择复制或创建快捷链接 |
| 技能中心 | 将选定来源的完整技能目录移入 SkillsCenter，集中管理脚本与资源 |
| 查重与清理 | 按技能文档内容哈希识别重复位置，查看副本和链接并确认删除 |
| 技能导入 | 拖入技能文件夹或 ZIP，预览后导入技能中心，并按来源自动分组 |
| 手动识别 | 为格式异常的技能文档登记名称与描述，查看原始内容 |
| 项目管理 | 登记或创建项目目录，添加技能，读取、创建和编辑项目 `AGENTS.md` |
| 提示词与模板 | 浏览和编辑 TXT，搜索、排序、复制正文，将常用提示词保存为模板 |
| 外观与语言 | 日间、夜间、跟随系统主题，简体中文与 English 即时切换 |

顶部导航采用项目配套图标，窄窗口自动使用紧凑布局。自定义窗口栏提供拖动、双击最大化，以及最小化、最大化／还原和关闭操作。

## 快速开始

### 从源码运行

Windows 开发环境需要 Rust stable、MSVC C++ 工具链和 Windows SDK。

```powershell
git clone https://github.com/vhoom/skillsCEO.git
cd skillsCEO
cargo run --locked
```

### 构建 Debug 程序

```powershell
cargo build --locked
```

Windows 可执行文件生成在 `target/debug/skillsceo.exe`。

| Windows 架构 | Rust 目标 | 构建命令 |
| --- | --- | --- |
| x64 | `x86_64-pc-windows-msvc` | `cargo win64` |
| x86 | `i686-pc-windows-msvc` | `cargo win32` |
| ARM64 | `aarch64-pc-windows-msvc` | `cargo winarm64` |

指定架构需要安装对应的 Rust target 和 MSVC 构建组件。其他平台需要在对应系统配置原生构建环境。 [构建与平台说明](docs/10-packaging-platforms.md)

### 生成 Windows 免安装包

```powershell
./scripts/package-windows.ps1
```

保存到 `dist/`。解压后运行 `skillsceo.exe`。GitHub Actions 提供手动构建入口，可生成 x64、x86 和 ARM64 构建产物。 [Windows 构建工作流](.github/workflows/windows-build.yml)

## 使用方式

### 1. 配置目录

打开“设置”，在“skills 目录设置”中添加技能来源，在“可管理的 agents”中配置目标目录。首次启动会加载常见应用的默认目录，`~/` 自动展开为当前用户主目录。

典型技能目录如下。

```text
<Agent 应用目录>/
└── skills/
    └── example-skill/
        ├── SKILL.md
        ├── scripts/
        └── assets/
```

技能文档使用 YAML frontmatter 提供名称与描述。

```markdown
---
name: example-skill
description: 技能的用途说明
---

# Example Skill

技能指令正文。
```

### 2. 浏览与整理技能

在技能库中搜索技能，通过来源、技能组、标签和收藏组合筛选。统计栏提供“全选”“反选”，选择多个技能后可批量设置标签、加入技能组或添加到项目、Agent。

点击技能名称可查看原文和路径。技能组标题栏可编辑组、向 Agent 应用或取消应用、复制到文件夹和移除组。 [技能库与整理说明](docs/02-library-collections.md)

### 3. 添加到 Agent 或项目

Agent 操作默认选择“创建快捷链接”。技能中心内的技能按此设置创建链接，普通来源目录中的技能使用完整目录复制。Windows 快捷链接采用目录联接，macOS / Linux 使用目录符号链接。

“加入项目”会将完整技能目录复制到 `<项目>/skills/`，包含脚本和资源。项目详情区可管理项目技能以及根目录中的 `AGENTS.md`。 [Agent 与项目操作说明](docs/03-installation-projects.md)

### 4. 导入与集中管理

将技能文件夹或 ZIP 拖入窗口，或在“导入 skills”页面选择 ZIP，检查预览后导入技能中心。

在设置中将来源目录“纳入自动管理”或点击“收纳至仓库一次”，技能目录会先复制进仓库，再删除原目录或替换为目录联接；自动管理默认创建联接，手动收纳会询问。技能中心位于应用数据目录下的 `skills-center/skills/`。 [导入说明](docs/07-skill-import.md) · [自动管理说明](docs/04-managed-directories.md)

### 5. 管理提示词

在提示词页新建或编辑 TXT，按文件名、描述或正文搜索，按名称、修改时间或文件大小排序。常用内容可设为模板，载入后生成独立草稿。

普通提示词保存在数据目录的 `prompts/`，模板保存在 `prompt-templates/`。 [提示词与模板说明](docs/06-prompts-templates.md)

## 快捷键

| 快捷键 | 操作 |
| --- | --- |
| `Ctrl+F` | 在技能库或提示词浏览页聚焦搜索框 |
| `Esc` | 搜索框聚焦时清空查询，或关闭当前弹窗 |
| `Ctrl+S` | 在提示词编辑器直接保存文件名、描述与正文 |
| `Enter` | 确认支持默认操作的弹窗，或添加标签 |

macOS 使用对应的 `Command` 快捷键。

## 本地数据

| 构建模式 | 数据目录 |
| --- | --- |
| Debug | 编译时项目根目录下的 `.skillceo/` |
| Release | 当前用户主目录下的 `.skillceo/` |

目录由构建模式决定，关于页显示实际设置文件路径。

```text
.skillceo/
├── preferences.json       设置、收藏、标签、技能组与项目
├── skill-index.json       技能名称与位置索引
├── skills-center/skills/  集中管理的技能
├── prompts/               提示词 TXT
└── prompt-templates/      提示词模板
```

收藏、标签和技能组通过 `SKILL.md` 原始内容的 SHA-256 关联技能，相同文档的不同副本共享整理信息。 [数据与设置说明](docs/01-startup-settings-data.md)

## 开发

```powershell
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked -- -D warnings
```

导出开发预览可使用以下命令。

```powershell
cargo run --locked --features ui-preview -- --capture-ui
```

预览覆盖中英文、浅色与深色、窄窗口及主要页面，截图和窗口属性报告保存在数据目录的 `previews/`，完成后自动退出。

```text
assets/
├── brand/                 品牌 logo
└── icons/                 导航与操作 PNG 图标
src/
├── main.rs                窗口入口
├── app.rs / app/          页面状态、后台任务与操作编排
├── domain/                技能、集合、偏好模型与地区词条
├── defaults/              技能来源与 Agent 默认目录
├── infrastructure/        文件操作、链接、导入与持久化
└── ui/                    页面、控件、主题和自定义窗口栏
```

中文字体优先使用系统微软雅黑、PingFang 或 Noto Sans CJK。Linux 需要可用的 CJK 字体和桌面图形环境。 [开发说明](docs/08-development-boundaries.md)

## 详细文档

| 文档 | 内容 |
| --- | --- |
| [启动、设置与数据](docs/01-startup-settings-data.md) | 默认目录、配置、语言、主题与数据保存 |
| [技能库、筛选与整理](docs/02-library-collections.md) | 扫描、搜索、收藏、标签、技能组与批量选择 |
| [安装与项目](docs/03-installation-projects.md) | Agent 安装、复制、链接、项目与 AGENTS.md |
| [自动管理与收纳](docs/04-managed-directories.md) | 自动管理、复制收纳与目录联接 |
| [查重与删除](docs/05-duplicates-removal.md) | 重复位置、单项删除与目录联接清理 |
| [提示词与模板](docs/06-prompts-templates.md) | TXT 编辑、模板、草稿与文件保存 |
| [技能导入](docs/07-skill-import.md) | 文件夹、ZIP、预览与导入结果 |
| [手动识别异常技能](docs/09-manual-skill-import.md) | 异常文档预览及名称、描述登记 |
| [构建与打包](docs/10-packaging-platforms.md) | Windows 打包与其他平台构建方案 |
