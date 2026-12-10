<p align="center">
  <img src="assets/brand/logo.png" width="96" alt="SkillsCEO logo">
</p>

<h1 align="center">SkillsCEO</h1>

<p align="center">A desktop tool for managing AI skills and prompts locally</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  English ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#usage">Usage</a> ·
  <a href="docs/README.md">Documentation (Chinese)</a>
</p>

---

SkillsCEO is built with Rust and eframe / egui. It brings every agent's `SKILL.md` files into one view, lets you organize skills with favorites, tags, and skill groups, and lets you apply skills to agents or copy them to a folder. Prompts are stored as local TXT files that you can edit, search, and reuse as templates.

## Features

| Feature | Description |
| --- | --- |
| Skill library | Scans local skill directories, searches by name, description, and path, and combines filters for source, group, tag, and favorites |
| Organization | Favorites, tags, skill groups, select all / invert selection, and batch actions on multiple skills |
| Agent management | Configures destination directories, adds or removes skills, and copies or links them |
| Skill center | Moves complete skill directories from chosen sources into SkillsCenter so scripts and resources are managed in one place |
| Duplicates and cleanup | Finds duplicate locations by document content hash, shows copies and links, and deletes after confirmation |
| Skill import | Drop skill folders or ZIP files, preview, import into the skill center, and group automatically by source |
| Manual recognition | Registers a name and description for malformed skill documents and shows the original content |
| Quick copy | Copies one or more complete skill directories to a folder you choose |
| Prompts and templates | Browses and edits TXT files, searches, sorts, copies text, and saves frequent prompts as templates |
| Appearance and language | Light, dark, or system theme; switch instantly between 简体中文 and English |

The top navigation uses the project's own icons and switches to a compact layout in narrow windows. The custom title bar supports dragging, double-click to maximize, and minimize, maximize / restore, and close.

## Getting started

### Run from source

On Windows you need Rust stable, the MSVC C++ toolchain, and the Windows SDK.

```powershell
git clone https://github.com/vhoom/skillsCEO.git
cd skillsCEO
cargo run --locked
```

### Build a debug binary

```powershell
cargo build --locked
```

The Windows executable is written to `target/debug/skillsceo.exe`.

| Windows architecture | Rust target | Command |
| --- | --- | --- |
| x64 | `x86_64-pc-windows-msvc` | `cargo win64` |
| x86 | `i686-pc-windows-msvc` | `cargo win32` |
| ARM64 | `aarch64-pc-windows-msvc` | `cargo winarm64` |

Each architecture needs its Rust target and MSVC build components installed. Other platforms need a native build environment on that system. [Build and platform notes](docs/10-packaging-platforms.md)

### Create a portable Windows package

```powershell
./scripts/package-windows.ps1
```

The package is saved to `dist/`. Unzip it and run `skillsceo.exe`. GitHub Actions also has a manual build that produces x64, x86, and ARM64 artifacts. [Windows build workflow](.github/workflows/windows-build.yml)

## Usage

### 1. Configure directories

Open Settings. Add skill sources under "Skill directories" and destination directories under "Managed agents". The first launch loads the default directories of common apps, and `~/` expands to the current user's home directory.

A typical skill directory looks like this:

```text
<agent app directory>/
└── skills/
    └── example-skill/
        ├── SKILL.md
        ├── scripts/
        └── assets/
```

A skill document provides its name and description in YAML frontmatter.

```markdown
---
name: example-skill
description: What this skill is for
---

# Example Skill

Skill instructions.
```

### 2. Browse and organize skills

Search the skill library and combine filters for source, group, tag, and favorites. Use Select all or Invert selection in the status bar. With several skills selected, you can set tags, add them to groups, manage their agent installations, or copy them to a folder in one step.

Click a skill name to view its document and path. The group header lets you edit the group, apply or unapply its skills for an agent, copy them to a folder, or remove the group. [Library and organization](docs/02-library-collections.md)

### 3. Apply to an agent or copy to a folder

Agent actions default to "Create directory link". Skills inside the skill center are linked; skills in ordinary source directories are copied as complete directories. On Windows links are directory junctions; on macOS / Linux they are directory symlinks.

Click **Quick copy** on a skill card or in the batch toolbar and choose a destination folder. Each skill is copied into its own directory under that folder, including scripts and resources. [Agent installation and quick copy](docs/03-installation-copy.md)

### 4. Import and central management

Drop skill folders or ZIP files onto the window, or choose ZIP files on the Import skills page, check the preview, and import into the skill center.

In Settings, choose "Auto-manage" for a source directory or click "Collect once". Skill directories are first copied into the repository, then the originals are deleted or replaced with directory junctions. Auto-management creates junctions by default; manual collection asks first. The skill center is `skills-center/skills/` under the app data directory. [Import](docs/07-skill-import.md) · [Automatic management](docs/04-managed-directories.md)

### 5. Manage prompts

On the Prompts page, create or edit TXT files, search by filename, description, or text, and sort by name, modified time, or size. Frequent content can be saved as a template; loading a template creates an independent draft.

Prompts are stored in `prompts/` in the data directory and templates in `prompt-templates/`. [Prompts and templates](docs/06-prompts-templates.md)

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+F` | Focus the search box in the skill library or prompt browser |
| `Esc` | Clear the query when the search box is focused, or close the open dialog |
| `Ctrl+S` | Save the filename, description and prompt text from the editor |
| `Enter` | Confirm dialogs that have a default action, or add a tag |

On macOS use the matching `Command` shortcuts.

## Local data

| Build mode | Data directory |
| --- | --- |
| Debug | `.skillceo/` in the project root at compile time |
| Release | `.skillceo/` in the current user's home directory |

The build mode decides the directory. The About page shows the actual settings file path.

```text
.skillceo/
├── preferences.json       settings, favorites, tags, and groups
├── skill-index.json       skill name and location index
├── skills-center/skills/  centrally managed skills
├── prompts/               prompt TXT files
└── prompt-templates/      prompt templates
```

Favorites, tags, and groups are tied to skills by the SHA-256 of the original `SKILL.md`, so copies of the same document share their organization data. [Data and settings](docs/01-startup-settings-data.md)

## Development

```powershell
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked -- -D warnings
```

To export development previews:

```powershell
cargo run --locked --features ui-preview -- --capture-ui
```

The preview covers Chinese and English, light and dark themes, narrow windows, and the main pages. Screenshots and a window property report are saved to `previews/` in the data directory, and the app exits when done.

```text
assets/
├── brand/                 brand logo
└── icons/                 navigation and action PNG icons
src/
├── main.rs                window entry point
├── app.rs / app/          page state, background tasks, and operations
├── domain/                skill, collection, and preference models; locale strings
├── defaults/              default skill source and agent directories
├── infrastructure/        file operations, links, import, and persistence
└── ui/                    pages, widgets, theme, and custom title bar
```

Chinese text uses Microsoft YaHei, PingFang, or Noto Sans CJK. Linux needs an installed CJK font and a desktop graphics environment. [Development notes](docs/08-development-boundaries.md)

## Documentation

The detailed documentation is in Chinese.

| Document | Content |
| --- | --- |
| [Startup, settings, and data](docs/01-startup-settings-data.md) | Default directories, configuration, language, theme, and data storage |
| [Library, filters, and organization](docs/02-library-collections.md) | Scanning, search, favorites, tags, groups, and batch selection |
| [Agent installation and quick copy](docs/03-installation-copy.md) | Agent installations, directory links, folder copies, and name conflicts |
| [Automatic management](docs/04-managed-directories.md) | Auto-management, copy collection, and directory junctions |
| [Duplicates and deletion](docs/05-duplicates-removal.md) | Duplicate locations, single deletion, and junction cleanup |
| [Prompts and templates](docs/06-prompts-templates.md) | TXT editing, templates, drafts, and saving |
| [Skill import](docs/07-skill-import.md) | Folders, ZIP files, preview, and results |
| [Manual recognition](docs/09-manual-skill-import.md) | Previewing malformed documents and registering name and description |
| [Build and packaging](docs/10-packaging-platforms.md) | Windows packaging and builds for other platforms |
