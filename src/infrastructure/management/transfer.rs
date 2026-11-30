use crate::infrastructure::installation::copy_directory;
use std::{
    fs, io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

/// 将技能目录移至中心。`source` 为真实源目录，`destination` 为目标；返回需要手动清理的备份提示。
pub(super) fn move_directory(source: &Path, destination: &Path) -> io::Result<Option<String>> {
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
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let backup = source.with_file_name(format!(".skillsceo-moving-{}-{stamp}", std::process::id()));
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
