use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, ffi::OsString, fs, io, path::Path};

/// 比较源文件树与独立副本的名称、类型和内容。`source` 为来源，`target` 为已存在的目标条目。
pub(in crate::infrastructure) fn same_contents(source: &Path, target: &Path) -> io::Result<bool> {
    let original = fs::metadata(source)?;
    let copy = fs::symlink_metadata(target)?;
    if copy.file_type().is_symlink() {
        return Ok(false);
    }
    if original.is_file() && copy.is_file() {
        return Ok(original.len() == copy.len() && file_digest(source)? == file_digest(target)?);
    }
    if !original.is_dir() || !copy.is_dir() {
        return Ok(false);
    }
    let entries = entry_names(source)?;
    if entries != entry_names(target)? {
        return Ok(false);
    }
    for entry in entries {
        if !same_contents(&source.join(&entry), &target.join(entry))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 读取一级目录的条目名称。`directory` 为要比较的目录。
fn entry_names(directory: &Path) -> io::Result<BTreeSet<OsString>> {
    fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect()
}

/// 分块计算文件内容摘要。`path` 为普通文件路径。
fn file_digest(path: &Path) -> io::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(hash.finalize().into())
}
