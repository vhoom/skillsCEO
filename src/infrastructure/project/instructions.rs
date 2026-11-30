use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use tempfile::NamedTempFile;

/// 核对原文后原子保存项目指令。`root` 为项目，`original` 为读取快照，`body` 为编辑后的正文。
pub fn save(root: &Path, original: &str, body: &str) -> io::Result<()> {
    let path = root.join("AGENTS.md");
    let metadata = fs::symlink_metadata(&path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    if metadata.permissions().readonly() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if fs::read_to_string(&path)? != original {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let mut file = NamedTempFile::new_in(root)?;
    if original.starts_with('\u{feff}') {
        file.write_all("\u{feff}".as_bytes())?;
    }
    file.write_all(body.as_bytes())?;
    file.as_file().set_permissions(metadata.permissions())?;
    file.as_file().sync_all()?;
    let current = fs::symlink_metadata(&path)?;
    if !current.is_file()
        || current.file_type().is_symlink()
        || fs::read_to_string(&path)? != original
    {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    file.persist(path)?;
    Ok(())
}
