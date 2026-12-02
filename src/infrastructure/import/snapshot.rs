use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

/// 不含链接的目录结构与文件字节摘要。
pub(super) type Tree = BTreeMap<PathBuf, Option<[u8; 32]>>;

/// 核对目录和所有子项类型并计算内容快照。`root` 为独立技能目录。
pub(super) fn capture(root: &Path) -> io::Result<Tree> {
    let mut tree = Tree::new();
    visit(root, root, &mut tree)?;
    Ok(tree)
}

/// 递归登记目录与文件，拒绝链接和重解析点。`root` 为相对路径基准，`path` 为当前条目，`tree` 为输出快照。
fn visit(root: &Path, path: &Path, tree: &mut Tree) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if is_link(&metadata) {
        return Err(io::Error::other(format!(
            "Import links are not supported: {}",
            path.display()
        )));
    }
    let key = path
        .strip_prefix(root)
        .map_err(io::Error::other)?
        .to_owned();
    if metadata.is_dir() {
        tree.insert(key, None);
        for entry in fs::read_dir(path)? {
            visit(root, &entry?.path(), tree)?;
        }
    } else if metadata.is_file() {
        let mut hash = Sha256::new();
        io::copy(&mut fs::File::open(path)?, &mut hash)?;
        tree.insert(key, Some(hash.finalize().into()));
    } else {
        return Err(io::Error::other(format!(
            "Unsupported import entry: {}",
            path.display()
        )));
    }
    Ok(())
}

/// 判断元数据是否属于链接或重解析点。`metadata` 为未跟随链接的元数据。
fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}
