use super::snapshot;
use crate::infrastructure::installation::{InstallError, agent_slot, same_contents, skill_source};
use std::{
    collections::HashMap,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

/// 确认导入前核对得到的目标状态。
#[derive(Clone)]
pub enum ImportAnalysis {
    /// 目标尚不存在，可新增。
    New(PathBuf),
    /// 仓库或本批次中已有相同目录内容。
    Present(PathBuf),
    /// 目标内容不同，将使用来源目录替换。
    Replace(PathBuf),
    /// 同名目标的目录内容不同。
    Conflict {
        /// 仓库中的冲突目标。
        target: PathBuf,
        /// 本批次已占用同名目标的来源目录。
        previous: Option<PathBuf>,
    },
    /// 无法核对的具体原因。
    Failed {
        /// 分析失败原因。
        reason: String,
        /// 预计写入的目标目录。
        target: PathBuf,
    },
}

/// 按导入顺序核对仓库及本批次的同名目标。
pub(super) struct ImportAnalyzer<'a> {
    center: &'a Path,
    planned: HashMap<OsString, PathBuf>,
    /// 是否允许替换仓库中的独立同名技能目录。
    overwrite: bool,
}

impl<'a> ImportAnalyzer<'a> {
    /// 返回批次使用的仓库目录。
    pub(super) fn center(&self) -> &Path {
        self.center
    }

    /// 初始化目标核对器。`center` 为仓库根目录，`overwrite` 表示允许替换同名技能目录。
    pub(super) fn new(center: &'a Path, overwrite: bool) -> Self {
        Self {
            center,
            planned: HashMap::new(),
            overwrite,
        }
    }

    /// 核对技能并登记预计新增项。`document` 为技能入口文档。
    pub(super) fn analyze(&mut self, document: &Path) -> ImportAnalysis {
        match self.inspect(document) {
            Ok(analysis) => analysis,
            Err(InstallError::DestinationExists(target)) => ImportAnalysis::Conflict {
                target,
                previous: None,
            },
            Err(error) => ImportAnalysis::Failed {
                reason: error.to_string(),
                target: self.center.join(
                    document
                        .parent()
                        .and_then(Path::file_name)
                        .unwrap_or_default(),
                ),
            },
        }
    }

    /// 比较当前目标和先前来源。`document` 为技能入口文档。
    fn inspect(&mut self, document: &Path) -> Result<ImportAnalysis, InstallError> {
        let (folder, source) = skill_source(document)?;
        let target = self.center.join(folder);
        let key =
            agent_slot(document).ok_or_else(|| io::Error::other("Skill folder has no name"))?;
        if let Some(previous) = self.planned.get(&key) {
            return if same_contents(&source, previous)? {
                Ok(ImportAnalysis::Present(target))
            } else {
                Ok(ImportAnalysis::Conflict {
                    target,
                    previous: Some(previous.clone()),
                })
            };
        }
        let analysis = match inspect_destination(document, self.center) {
            Ok((_, target, true)) => ImportAnalysis::Present(target),
            Ok((_, target, false)) => ImportAnalysis::New(target),
            Err(InstallError::DestinationExists(target)) if self.overwrite => {
                snapshot::capture(&target)?;
                let has_document = crate::infrastructure::discovery::skill_entries(&target)?
                    .into_iter()
                    .collect::<io::Result<Vec<_>>>()?
                    .iter()
                    .any(|entry| {
                        entry.file_name().eq_ignore_ascii_case("SKILL.md") && entry.path().is_file()
                    });
                if !has_document {
                    return Err(
                        io::Error::other("Replacement target is not a skill directory").into(),
                    );
                }
                ImportAnalysis::Replace(target)
            }
            Err(error) => return Err(error),
        };
        self.planned.insert(key, source);
        Ok(analysis)
    }
}

/// 核对目标并返回真实来源、目标和内容一致标记。`document` 为入口文档，`center` 为仓库根目录。
pub(super) fn inspect_destination(
    document: &Path,
    center: &Path,
) -> Result<(PathBuf, PathBuf, bool), InstallError> {
    let (folder, source) = skill_source(document)?;
    let target = center.join(folder);
    let real_center = crate::infrastructure::paths::resolve_directory(center)?;
    if real_center.starts_with(&source) || source.starts_with(&real_center) {
        return Err(io::Error::other("Import source and repository must not overlap").into());
    }
    match fs::symlink_metadata(&target) {
        Ok(metadata) => {
            snapshot::capture(&target)?;
            return if metadata.is_dir() && same_contents(&source, &target)? {
                Ok((source, target, true))
            } else {
                Err(InstallError::DestinationExists(target))
            };
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok((source, target, false))
}
