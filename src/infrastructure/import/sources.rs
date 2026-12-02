use crate::infrastructure::discovery::skill_entries;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// 优先扫描目录和插件兜底目录。
pub(super) struct ImportSources {
    /// 最近一层 skills 或普通技能目录。
    pub primary: Vec<PathBuf>,
    /// 普通来源未识别到技能时扫描的插件目录。
    pub fallback: Vec<PathBuf>,
}

/// 选择最近一层 skills 目录；普通来源无技能时才使用插件来源。`root` 为导入根目录，`warnings` 接收遍历错误。
pub(super) fn select(root: &Path, warnings: &mut Vec<String>) -> ImportSources {
    let mut pending = vec![root.to_owned()];
    let mut visited = HashSet::new();
    let mut standalone = Vec::new();
    let mut plugins = Vec::new();
    while !pending.is_empty() {
        pending.sort();
        let mut next = Vec::new();
        let mut preferred = Vec::new();
        for directory in pending {
            let canonical = match fs::canonicalize(&directory) {
                Ok(path) => path,
                Err(error) => {
                    warnings.push(format!("{}: {error}", directory.display()));
                    continue;
                }
            };
            if !visited.insert(canonical) {
                continue;
            }
            if directory
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("skills"))
            {
                preferred.push(directory);
                continue;
            }
            let entries = match skill_entries(&directory) {
                Ok(entries) => entries,
                Err(error) => {
                    warnings.push(format!("{}: {error}", directory.display()));
                    continue;
                }
            };
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        warnings.push(format!("{}: {error}", directory.display()));
                        continue;
                    }
                };
                let path = entry.path();
                if entry.file_name().eq_ignore_ascii_case("SKILL.md") {
                    standalone.push(directory.clone());
                } else if path.is_dir() {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if name.eq_ignore_ascii_case("plugins") || name.eq_ignore_ascii_case("plugin") {
                        plugins.push(path);
                    } else if !matches!(name.as_ref(), ".git" | "node_modules" | "target")
                        && !name.starts_with(".skillsceo-moving-")
                    {
                        next.push(path);
                    }
                }
            }
        }
        if !preferred.is_empty() {
            return ImportSources {
                primary: preferred,
                fallback: plugins,
            };
        }
        pending = next;
    }
    ImportSources {
        primary: standalone,
        fallback: plugins,
    }
}
