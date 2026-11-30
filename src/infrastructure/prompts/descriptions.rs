use super::read_body;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// 定位同名的描述文件。`document` 为正文文件。
fn path(document: &Path) -> io::Result<PathBuf> {
    let name = document.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let folder = document.with_file_name(".descriptions");
    match fs::symlink_metadata(&folder) {
        Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    Ok(folder.join(name))
}

/// 读取纯文本描述，缺失时返回空值。`path` 为描述文件路径。
fn read_optional(path: &Path) -> io::Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => read_body(path).map(Some),
        Ok(_) => Err(io::ErrorKind::InvalidData.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// 读取可选描述。`document` 为正文文件。
pub(super) fn read(document: &Path) -> io::Result<String> {
    Ok(read_optional(&path(document)?)?.unwrap_or_default())
}

/// 更新已核对的描述。`path` 为描述文件，`before` 为预期原值，`after` 为新值。
fn replace(path: &Path, before: &str, after: &str) -> io::Result<()> {
    let stored = read_optional(path)?;
    if stored.as_deref().unwrap_or_default() != before {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    if before == after {
        return Ok(());
    }
    if after.is_empty() {
        return fs::remove_file(path);
    }
    let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(folder)?;
    let mut temp = NamedTempFile::new_in(folder)?;
    temp.write_all(after.as_bytes())?;
    temp.flush()?;
    if stored.is_some() {
        temp.persist(path)?;
    } else {
        temp.persist_noclobber(path)?;
    }
    Ok(())
}

/// 正文操作失败时恢复描述。`document` 为正文路径，`before`、`after` 为描述变更前后的值，`operation` 为正文操作。
pub(super) fn with_change(
    document: &Path,
    before: &str,
    after: &str,
    operation: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let path = path(document)?;
    replace(&path, before, after)?;
    if let Err(error) = operation() {
        if before != after
            && let Err(rollback) = replace(&path, after, before)
        {
            return Err(io::Error::other(format!(
                "{error} · {} · {rollback}",
                path.display()
            )));
        }
        return Err(error);
    }
    Ok(())
}
