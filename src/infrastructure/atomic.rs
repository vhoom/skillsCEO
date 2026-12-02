use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use tempfile::NamedTempFile;

/// 写入同目录临时文件并刷盘后替换目标。`path` 为目标文件，`bytes` 为完整内容。
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(directory)?;
    let mut file = NamedTempFile::new_in(directory)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// 改名目录并拒绝覆盖同名项。`source` 为源目录，`destination` 为目标路径。
#[cfg(windows)]
pub(super) fn rename_directory(source: &Path, destination: &Path) -> io::Result<()> {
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
pub(super) fn rename_directory(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir(destination)?;
    if let Err(error) = fs::rename(source, destination) {
        fs::remove_dir(destination)?;
        return Err(error);
    }
    Ok(())
}
