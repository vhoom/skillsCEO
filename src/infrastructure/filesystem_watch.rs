use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc,
};

/// 监听目录内容变化，忽略只读访问。
pub struct FilesystemWatch {
    watcher: RecommendedWatcher,
    receiver: mpsc::Receiver<notify::Result<notify::Event>>,
    /// 已监听的真实目录及是否递归。
    watched: HashMap<PathBuf, bool>,
    /// 尚未创建的目录，按已存在上级的真实路径拼接。
    missing: Vec<PathBuf>,
    /// 所有已存在目录是否都监听成功。
    complete: bool,
}

impl FilesystemWatch {
    /// 创建监听器。`wake` 在收到事件时调用。
    pub fn new(wake: impl Fn() + Send + 'static) -> notify::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let watcher = notify::recommended_watcher(move |event| {
            if sender.send(event).is_ok() {
                wake();
            }
        })?;
        Ok(Self {
            watcher,
            receiver,
            watched: HashMap::new(),
            missing: Vec::new(),
            complete: false,
        })
    }

    /// 更新监听目录。`paths` 为绝对目录；不存在的目录只监听最近的已存在上级，用于发现创建。
    pub fn sync(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        let mut wanted: HashMap<PathBuf, bool> = HashMap::new();
        let mut missing = Vec::new();
        for path in paths {
            match locate(&path) {
                Some((root, None)) => {
                    wanted.insert(root, true);
                }
                Some((root, Some(expected))) => {
                    wanted.entry(root).or_insert(false);
                    missing.push(expected);
                }
                None => {}
            }
        }
        let recursive: Vec<_> = wanted
            .iter()
            .filter(|(_, recursive)| **recursive)
            .map(|(path, _)| path.clone())
            .collect();
        wanted.retain(|path, _| {
            !recursive
                .iter()
                .any(|root| root != path && path.starts_with(root))
        });
        let watcher = &mut self.watcher;
        self.watched.retain(|path, recursive| {
            let keep = wanted.get(path) == Some(recursive);
            if !keep && let Err(error) = watcher.unwatch(path) {
                log::debug!("Could not unwatch {}: {error}", path.display());
            }
            keep
        });
        self.complete = true;
        for (path, recursive) in wanted {
            if self.watched.contains_key(&path) {
                continue;
            }
            let mode = if recursive {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            match self.watcher.watch(&path, mode) {
                Ok(()) => {
                    self.watched.insert(path, recursive);
                }
                Err(error) => {
                    log::warn!("Could not watch {}: {error}", path.display());
                    self.complete = false;
                }
            }
        }
        self.missing = missing;
    }

    /// 取走积压事件，返回是否有监听目录内容变化或监听出错。
    pub fn changed(&self) -> bool {
        let mut changed = false;
        while let Ok(event) = self.receiver.try_recv() {
            changed |= match event {
                Ok(event) => {
                    !matches!(event.kind, EventKind::Access(_))
                        && (event.need_rescan()
                            || event.paths.iter().any(|path| self.relevant(path)))
                }
                Err(error) => {
                    log::warn!("Filesystem watcher error: {error}");
                    true
                }
            };
        }
        changed
    }

    /// 返回所有已存在目录是否都在监听。
    pub fn complete(&self) -> bool {
        self.complete
    }

    /// 判断事件路径是否属于监听目录或待创建目录的路径。`path` 为事件路径。
    fn relevant(&self, path: &Path) -> bool {
        self.watched
            .iter()
            .any(|(root, recursive)| *recursive && path.starts_with(root))
            || self
                .missing
                .iter()
                .any(|expected| expected.starts_with(path))
    }
}

/// 取得目录的真实路径；不存在时返回最近的已存在上级及拼接后的预期路径。`path` 为绝对目录。
fn locate(path: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    if path.is_dir() {
        return path.canonicalize().ok().map(|root| (root, None));
    }
    let mut remainder = Vec::new();
    let mut ancestor = path;
    loop {
        remainder.push(ancestor.file_name()?);
        ancestor = ancestor.parent()?;
        if ancestor.is_dir() {
            let root = ancestor.canonicalize().ok()?;
            let expected = remainder
                .iter()
                .rev()
                .fold(root.clone(), |path, name| path.join(name));
            return Some((root, Some(expected)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Duration};

    /// 等待监听事件，最多一秒。`watch` 为监听器。
    fn wait_changed(watch: &FilesystemWatch) -> bool {
        (0..20).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            watch.changed()
        })
    }

    #[test]
    fn missing_directory_watches_parent_without_unrelated_files() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("agents").join("skills");
        let mut watch = FilesystemWatch::new(|| {}).unwrap();
        watch.sync([target.clone()]);
        assert!(watch.complete());
        fs::write(root.path().join("unrelated.log"), "x").unwrap();
        assert!(!wait_changed(&watch));
        fs::create_dir(root.path().join("agents")).unwrap();
        assert!(wait_changed(&watch));
        watch.sync([target.clone()]);
        fs::create_dir(&target).unwrap();
        assert!(wait_changed(&watch));
        watch.sync([target.clone()]);
        fs::write(target.join("SKILL.md"), "x").unwrap();
        assert!(wait_changed(&watch));
    }

    #[test]
    fn reading_files_is_ignored() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("SKILL.md"), "x").unwrap();
        let mut watch = FilesystemWatch::new(|| {}).unwrap();
        watch.sync([root.path().to_path_buf()]);
        wait_changed(&watch);
        fs::read_to_string(root.path().join("SKILL.md")).unwrap();
        assert!(!wait_changed(&watch));
    }
}
