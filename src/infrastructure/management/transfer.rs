use crate::infrastructure::{
    installation::{copy_directory, same_contents},
    links,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// 已在仓库中有一致副本、等待处理原目录的技能。
#[derive(Clone, Debug)]
pub struct Collected {
    /// 来源中的真实技能目录。
    pub folder: PathBuf,
    /// 仓库中的一致副本。
    pub target: PathBuf,
}

/// 处理原目录后的成功数和失败说明。
#[derive(Default)]
pub struct ReleaseReport {
    /// 已删除原目录的数量。
    pub released: usize,
    /// 已创建的目录联接数量。
    pub linked: usize,
    /// 保留原目录未处理的数量。
    pub failed: usize,
    /// 未处理或需手动清理的说明。
    pub warnings: Vec<String>,
}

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

/// 复制技能到仓库并核对一致，不改动来源。`source` 为真实源目录，`target` 为仓库位置；已有一致副本时不复制。
pub(super) fn collect(source: &Path, target: &Path) -> io::Result<()> {
    if target.starts_with(source) {
        return Err(io::Error::other(
            "Repository is inside the source directory",
        ));
    }
    match fs::symlink_metadata(target) {
        Ok(_) if same_contents(source, target)? => return Ok(()),
        Ok(_) => {
            return Err(io::Error::other(format!(
                "Destination already exists: {}",
                target.display()
            )));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    copy_directory(source, target).map_err(io::Error::other)?;
    if same_contents(source, target)? {
        return Ok(());
    }
    fs::remove_dir_all(target)?;
    Err(io::Error::other("Source changed while copying"))
}

/// 核对与仓库副本一致后删除原目录，可在原位置创建指向副本的目录联接。`item` 为收纳结果，`link` 指定是否创建联接；返回需手动清理的提示。
pub(super) fn release(item: &Collected, link: bool) -> io::Result<Option<String>> {
    let (source, target) = (&item.folder, &item.target);
    if fs::symlink_metadata(source)?.file_type().is_symlink() || !same_contents(source, target)? {
        return Err(io::Error::other(format!(
            "Contents differ from {}",
            target.display()
        )));
    }
    let backup = backup_path(source)?;
    // 改名失败表示目录仍被占用，原目录保持不变。
    rename_directory(source, &backup)?;
    if link && let Err(error) = links::create(target, source) {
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

/// 依次处理收纳后的原目录。`items` 为收纳结果，`link` 指定是否创建目录联接。
pub fn release_all(items: &[Collected], link: bool) -> ReleaseReport {
    let mut report = ReleaseReport::default();
    for item in items {
        match release(item, link) {
            Ok(warning) => {
                report.released += 1;
                report.linked += usize::from(link);
                report.warnings.extend(warning);
            }
            Err(error) => {
                report.failed += 1;
                report
                    .warnings
                    .push(format!("{}: {error}", item.folder.display()));
            }
        }
    }
    report
}

/// 生成与来源同级的临时备份名。`source` 为真实源目录。
fn backup_path(source: &Path) -> io::Result<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    Ok(source.with_file_name(format!(".skillsceo-moving-{}-{stamp}", std::process::id())))
}

/// 改名目录并拒绝覆盖同名项。`source` 为源目录，`destination` 为目标路径。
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

/// 预留空目标后改名目录。`source` 为源目录，`destination` 为目标路径。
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
    use super::{Collected, collect, release, vacant};
    use std::fs;

    /// 在 `root` 下创建名为 `name`、入口内容为 `body` 的技能目录。
    fn skill(root: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
        let folder = root.join(name);
        fs::create_dir_all(folder.join("scripts")).unwrap();
        fs::write(folder.join("SKILL.md"), body).unwrap();
        fs::write(folder.join("scripts/run.txt"), "run").unwrap();
        folder
    }

    #[test]
    fn collect_copies_without_touching_source() {
        let temp = tempfile::tempdir().unwrap();
        let source = skill(&temp.path().join("agent"), "demo", "a");
        let target = temp.path().join("center/demo");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        collect(&source, &target).unwrap();
        assert!(source.join("SKILL.md").is_file());
        assert_eq!(
            fs::read_to_string(target.join("scripts/run.txt")).unwrap(),
            "run"
        );
        let other = skill(&temp.path().join("other"), "demo", "b");
        assert!(collect(&other, &target).is_err());
    }

    #[test]
    fn release_links_or_deletes_original() {
        let temp = tempfile::tempdir().unwrap();
        let target = skill(&temp.path().join("center"), "demo", "a");
        let linked = skill(&temp.path().join("agent"), "demo", "a");
        let item = Collected {
            folder: linked.clone(),
            target: target.clone(),
        };
        release(&item, true).unwrap();
        assert_eq!(
            linked.canonicalize().unwrap(),
            target.canonicalize().unwrap()
        );
        let removed = skill(&temp.path().join("plain"), "demo", "a");
        release(
            &Collected {
                folder: removed.clone(),
                target: target.clone(),
            },
            false,
        )
        .unwrap();
        assert!(fs::symlink_metadata(&removed).is_err());
        assert_eq!(fs::read_dir(temp.path().join("plain")).unwrap().count(), 0);
        assert!(target.join("SKILL.md").is_file());
    }

    #[test]
    fn release_keeps_changed_original() {
        let temp = tempfile::tempdir().unwrap();
        let target = skill(&temp.path().join("center"), "demo", "a");
        let changed = skill(&temp.path().join("agent"), "demo", "b");
        let item = Collected {
            folder: changed.clone(),
            target,
        };
        assert!(release(&item, true).is_err());
        assert_eq!(fs::read_to_string(changed.join("SKILL.md")).unwrap(), "b");
    }

    #[test]
    fn occupied_name_gets_numbered_target() {
        let temp = tempfile::tempdir().unwrap();
        let taken = skill(temp.path(), "demo", "a");
        skill(temp.path(), "demo-2", "b");
        assert_eq!(vacant(&taken).unwrap(), temp.path().join("demo-3"));
    }
}
