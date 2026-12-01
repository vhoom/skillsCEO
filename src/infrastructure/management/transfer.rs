use crate::infrastructure::{
    installation::{copy_directory, same_contents},
    links,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// 取得仓库中未被占用的目录名。`destination` 为按原名计算的目标。
pub(super) fn vacant(destination: &Path) -> io::Result<PathBuf> {
    let name = destination
        .file_name()
        .ok_or_else(|| io::Error::other("Invalid destination"))?
        .to_string_lossy()
        .into_owned();
    for number in 2.. {
        let candidate = destination.with_file_name(format!("{name}-{number}"));
        match fs::symlink_metadata(&candidate) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(candidate),
            Err(error) => return Err(error),
            Ok(_) => {}
        }
    }
    unreachable!()
}

/// 移入仓库并在原位置创建链接，链接失败时移回。`source` 为真实源目录，`target` 为仓库中的空位置；返回需要手动处理的提示。
pub(super) fn move_and_link(source: &Path, target: &Path) -> io::Result<Option<String>> {
    let warning = move_directory(source, target)?;
    if let Err(error) = links::create(target, source) {
        return Err(match move_directory(target, source) {
            Ok(_) => error,
            Err(rollback) => io::Error::other(format!(
                "{error}; skill retained at {}: {rollback}",
                target.display()
            )),
        });
    }
    Ok(warning)
}

/// 核对与仓库副本一致后，用指向副本的链接替换来源目录。`source` 为真实源目录，`target` 为仓库中的相同副本；返回需要手动清理的提示。
pub(super) fn replace_with_link(source: &Path, target: &Path) -> io::Result<Option<String>> {
    if !same_contents(source, target)? {
        return Err(io::Error::other(format!(
            "Contents differ from {}",
            target.display()
        )));
    }
    let backup = backup_path(source)?;
    rename_directory(source, &backup)?;
    if let Err(error) = links::create(target, source) {
        rename_directory(&backup, source).map_err(|rollback| {
            io::Error::other(format!(
                "{error}; original retained at {}: {rollback}",
                backup.display()
            ))
        })?;
        return Err(error);
    }
    Ok(fs::remove_dir_all(&backup)
        .err()
        .map(|error| format!("Original retained at {}: {error}", backup.display())))
}

/// 生成与来源同级的临时备份名。`source` 为真实源目录。
fn backup_path(source: &Path) -> io::Result<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    Ok(source.with_file_name(format!(".skillsceo-moving-{}-{stamp}", std::process::id())))
}

/// 将技能目录移至中心。`source` 为真实源目录，`destination` 为目标；返回需要手动清理的备份提示。
fn move_directory(source: &Path, destination: &Path) -> io::Result<Option<String>> {
    if destination.starts_with(source) {
        return Err(io::Error::other(
            "Destination is inside the source directory",
        ));
    }
    match rename_directory(source, destination) {
        Ok(()) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_across_devices(source, destination)
        }
        Err(error) => Err(error),
    }
}

/// 暂存来源，跨盘复制完成后清理原件。`source` 为真实来源，`destination` 为最终目标。
fn copy_across_devices(source: &Path, destination: &Path) -> io::Result<Option<String>> {
    let backup = backup_path(source)?;
    rename_directory(source, &backup)?;
    if let Err(error) = copy_directory(&backup, destination) {
        rename_directory(&backup, source).map_err(|rollback| {
            io::Error::other(format!(
                "{error}; original retained at {}: {rollback}",
                backup.display()
            ))
        })?;
        return Err(io::Error::other(error));
    }
    Ok(fs::remove_dir_all(&backup)
        .err()
        .map(|error| format!("Original retained at {}: {error}", backup.display())))
}

/// 移动目录并拒绝覆盖同名项。`source` 为源目录，`destination` 为目标路径。
#[cfg(windows)]
fn rename_directory(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let source: Vec<_> = source.as_os_str().encode_wide().chain([0]).collect();
    let destination: Vec<_> = destination.as_os_str().encode_wide().chain([0]).collect();
    // 两个 UTF-16 缓冲区均以 NUL 结尾，零标志禁止替换目标。
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// 预留空目标后移动目录。`source` 为源目录，`destination` 为目标路径。
#[cfg(unix)]
fn rename_directory(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir(destination)?;
    if let Err(error) = fs::rename(source, destination) {
        fs::remove_dir(destination)?;
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{move_and_link, replace_with_link, vacant};
    use std::fs;

    /// 在 `root` 下创建名为 `name` 的技能目录。
    fn skill(root: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
        let folder = root.join(name);
        fs::create_dir_all(folder.join("scripts")).unwrap();
        fs::write(folder.join("SKILL.md"), body).unwrap();
        fs::write(folder.join("scripts/run.txt"), "run").unwrap();
        folder
    }

    #[test]
    fn moved_skill_leaves_link_to_repository() {
        let temp = tempfile::tempdir().unwrap();
        let source = skill(&temp.path().join("agent"), "demo", "a");
        let target = temp.path().join("center/demo");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        move_and_link(&source, &target).unwrap();
        assert!(
            fs::symlink_metadata(&source)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            source.canonicalize().unwrap(),
            target.canonicalize().unwrap()
        );
        assert_eq!(
            fs::read_to_string(source.join("scripts/run.txt")).unwrap(),
            "run"
        );
    }

    #[test]
    fn duplicate_is_replaced_by_link_and_different_copy_is_kept() {
        let temp = tempfile::tempdir().unwrap();
        let target = skill(&temp.path().join("center"), "demo", "a");
        let same = skill(&temp.path().join("agent"), "demo", "a");
        replace_with_link(&same, &target).unwrap();
        assert_eq!(same.canonicalize().unwrap(), target.canonicalize().unwrap());
        let other = skill(&temp.path().join("other"), "demo", "b");
        assert!(replace_with_link(&other, &target).is_err());
        assert!(
            !fs::symlink_metadata(&other)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        let leftovers = fs::read_dir(temp.path().join("agent")).unwrap().count();
        assert_eq!(leftovers, 1);
    }

    #[test]
    fn occupied_name_gets_numbered_target() {
        let temp = tempfile::tempdir().unwrap();
        let taken = skill(temp.path(), "demo", "a");
        skill(temp.path(), "demo-2", "b");
        assert_eq!(vacant(&taken).unwrap(), temp.path().join("demo-3"));
    }
}
