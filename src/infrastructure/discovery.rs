use std::{fs, io, path::Path};

/// 返回本层首个技能文档，无法读取的文档也作为扫描终点；无文档时返回子项。`path` 为当前目录。
pub(super) fn skill_entries(path: &Path) -> io::Result<Vec<io::Result<fs::DirEntry>>> {
    let mut children = Vec::new();
    for item in fs::read_dir(path)? {
        if let Ok(entry) = &item
            && entry.file_name().eq_ignore_ascii_case("SKILL.md")
            && entry.path().metadata().map_or(true, |meta| meta.is_file())
        {
            return Ok(vec![item]);
        }
        children.push(item);
    }
    Ok(children)
}
