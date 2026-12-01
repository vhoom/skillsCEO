use std::{
    fs::{self, File, TryLockError},
    io,
    path::Path,
};

/// 独占数据目录的进程锁，句柄释放时解锁。
pub struct InstanceLock(#[allow(dead_code)] File);

impl InstanceLock {
    /// 尝试独占数据目录。`directory` 为数据根目录；已被其他进程占用时返回 None。
    pub fn acquire(directory: &Path) -> io::Result<Option<Self>> {
        fs::create_dir_all(directory)?;
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(directory.join("instance.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self(file))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::InstanceLock;

    #[test]
    fn second_lock_is_refused_until_release() {
        let directory = tempfile::tempdir().unwrap();
        let first = InstanceLock::acquire(directory.path()).unwrap();
        assert!(first.is_some());
        assert!(InstanceLock::acquire(directory.path()).unwrap().is_none());
        drop(first);
        assert!(InstanceLock::acquire(directory.path()).unwrap().is_some());
    }
}
