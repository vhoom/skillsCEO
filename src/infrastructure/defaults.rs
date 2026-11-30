use super::paths;
use crate::domain::{directory::DirectoryEntry, preferences::Preferences};
use std::path::{Component, Path, PathBuf};

const VERSION: u32 = 3;
const REMOVED_SKILLS: [&str; 3] = [".vscode", ".trae-cn", ".qoder-cn"];
const SKILLS: &str = include_str!("../defaults/skill-directories.json");
const AGENTS: &str = include_str!("../defaults/agent-directories.json");

/// 初始化默认目录并移除弃用项。`preferences` 为当前设置，返回是否发生变更。
pub fn apply(preferences: &mut Preferences) -> Result<bool, String> {
    if preferences.directory_defaults_version >= VERSION {
        return Ok(false);
    }
    let home = paths::user_directory().map_err(|error| error.to_string())?;
    preferences.skill_directories.retain(|entry| {
        !REMOVED_SKILLS.iter().any(|name| {
            let root = home.join(name);
            same_path(&entry.path, &root.to_string_lossy())
                || same_path(&entry.path, &root.join("skills").to_string_lossy())
        })
    });
    let skills = expand(SKILLS, &home)?;
    if preferences.directory_defaults_version == 0 {
        merge(&mut preferences.skill_directories, skills);
        merge(&mut preferences.agent_directories, expand(AGENTS, &home)?);
    }
    preferences.directory_defaults_version = VERSION;
    Ok(true)
}

/// 将中心目录合并为首项并保留显示名称。`entries` 为来源列表，`center` 为中心路径。
pub fn pin_center(entries: &mut Vec<DirectoryEntry>, center: &Path) -> bool {
    let path = center.to_string_lossy();
    let canonical = center.canonicalize().ok();
    let matches: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let same = same_path(&entry.path, &path)
                || canonical.as_ref().is_some_and(|root| {
                    Path::new(&entry.path)
                        .canonicalize()
                        .is_ok_and(|other| other == *root)
                });
            same.then_some(index)
        })
        .collect();
    let first = DirectoryEntry {
        name: matches
            .first()
            .map_or_else(|| "SkillsCenter".into(), |&i| entries[i].name.clone()),
        path: path.into_owned(),
        move_to_center: false,
    };
    if matches == [0] && entries[0] == first {
        return false;
    }
    for index in matches.into_iter().rev() {
        entries.remove(index);
    }
    entries.insert(0, first);
    true
}

/// 展开默认目录。`json` 为默认数据，`home` 为用户主目录。
fn expand(json: &str, home: &Path) -> Result<Vec<DirectoryEntry>, String> {
    let defaults: Vec<DirectoryEntry> =
        serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut expanded = Vec::with_capacity(defaults.len());
    for mut entry in defaults {
        let relative = entry
            .path
            .strip_prefix("~/")
            .ok_or("Default directory must start with ~/")?;
        let relative = Path::new(relative);
        if relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
        {
            return Err("Default directory must stay inside the user home".into());
        }
        entry.path = home
            .join(relative.components().collect::<PathBuf>())
            .to_string_lossy()
            .into_owned();
        expanded.push(entry);
    }
    Ok(expanded)
}

/// 合并默认项。`entries` 为已有目录，`defaults` 为已展开的默认目录。
fn merge(entries: &mut Vec<DirectoryEntry>, defaults: Vec<DirectoryEntry>) {
    for entry in defaults {
        if !entries
            .iter()
            .any(|existing| same_path(&existing.path, &entry.path))
        {
            entries.push(entry);
        }
    }
}

/// 比较逻辑目录路径。`left` 和 `right` 为待比较路径。
fn same_path(left: &str, right: &str) -> bool {
    if cfg!(windows) {
        left.replace('/', "\\")
            .eq_ignore_ascii_case(&right.replace('/', "\\"))
    } else {
        left == right
    }
}
