# AGENTS.md

## 规则

1.git fetch,git branch <> oringin main,然后根据修改命名分支并自己管理git,
2.减少与功能无关的杂字描述
3.不要让当前功能代码与旧的重叠堆积,保持解耦
4.能用几条api解决的就不要堆砌不相关的代码;经常复用的,有独立功能的单独封装,用固定的参数暴露,保持内部与外界没有任何关心.
5.注释不要描述与自己内部功能无关的,不要写与外界关联的话;只为函数写作用,为参数写含义.
6.不要主动release,默认debug.
7.当前产品未进行首次发布,不需要处理新旧兼容问题.
8.开发ui类遇到涉及一些功能统一用空函数占位不实现
9.第三方skills仅可使用项目根目录下的skills/
10.默认每次改完一批执行./script/构建脚本 .并清理旧产物废物

## 项目

SkillsCEO：本地管理 SKILL.md 技能和提示词的桌面程序，支持向 Agent 应用技能和快速复制技能目录。Rust 2024，eframe/egui 0.33。

## 命令

| 用途 | 命令 |
| --- | --- |
| 构建 | `cargo build` |
| 运行 | `cargo run` |
| 检查 | `cargo clippy --all-targets` |
| Windows 架构 | `cargo win64` / `cargo win32` / `cargo winarm64` |
| 界面截图 | `cargo run --features ui-preview -- --capture-ui` |

Debug 数据目录为项目根 `.skillceo/`，Release 为用户主目录 `.skillceo/`。日志在数据目录 `logs/`。

## 分层

| 目录 | 职责 | 约束 |
| --- | --- | --- |
| `src/domain/` | 数据模型、翻译词条、持久化结构 | 不依赖 egui 和文件系统 |
| `src/infrastructure/` | 扫描、复制、链接、删除、迁移、存储 | 不依赖 egui；只返回结果和错误 |
| `src/app/` | 应用状态、业务流程、后台任务调度 | 不绘制界面 |
| `src/ui/` | 页面和组件 | 只读状态并调用 `app` 方法，不直接操作文件 |

## 并发约定

- 后台任务统一用 `app/worker.rs` 的 `run`，传入拥有所有权的快照，通过通道返回结果，每帧 `try_recv`。
- 不在线程间共享可变状态，不引入锁。
- 同一时间只允许一个写文件任务：扫描、`file_operation`、导入复制三者互斥。新增写操作入口须同时检查 `is_scanning()` 和 `is_file_operation_running()`。
- 删除和移除前必须在后台线程内重新核对路径类型与内容哈希，不信任界面快照。
- 用户文件写入使用临时文件加原子替换。

## 文档

功能说明在 `docs/`，入口为 `docs/README.md`。改变行为时同步更新对应文档。

<!-- AUTO-GENERATED-SKILLS-INDEX:START -->
## Available Skills

> 以下内容由脚本自动生成，请勿手动修改此区域。
你将根据用户的需求，选择合适的技能来完成任务，并且在docs/used/下记录关键信息与记忆。
技能总数：1

### ui-ux-pro-max

- Description: UI/UX 设计智能。67 种样式、96 种配色方案、57 组字体搭配、25 种图表、13 种组件栈（React、Next.js、Vue、Svelte、SwiftUI、React Native、Flutter、Tailwind、shadcn/ui）。功能：规划、构建、创建、设计、实现、评审、修复、优化、增强、重构、检查 UI/UX 代码。项目类型：网站、首页、仪表盘、管理后台、电商、SaaS 应用、作品集、博客、移动应用、.html、.tsx、.vue、.svelte。元素：按钮、模态框、导航栏、侧边栏、卡片、表格、表单、图表。样式：玻璃磨砂、黏土磨砂、极简主义、粗犷主义、神经风、Bento 网格、深色模式、响应式设计、拟物风、扁平化设计。主题：配色方案、可访问性、动画、布局、排版、字体搭配、间距、悬停效果、阴影、渐变。集成：shadcn/ui MCP，用于组件搜索和示例。
- Path: `skills/ui-ux-pro-max/SKILL.md`

<!-- AUTO-GENERATED-SKILLS-INDEX:END -->
