use super::files::FileSkillRepository;
use crate::domain::catalog::{ScanResult, SkillRepository};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

mod agents;
mod changes;
mod sources;
mod transfer;
pub use agents::AgentOverlap;
pub use changes::SkillChange;
pub use sources::{ManagedDirectory, MoveSources};

/// 应用管理策略后的技能目录快照。
pub struct ManagedScan {
    pub catalog: ScanResult,
    pub directories: Vec<ManagedDirectory>,
    /// 成功移动的技能文档对应的新标识。
    pub relocations: HashMap<String, String>,
    /// 整体迁移的技能目录数。
    pub moved: usize,
    /// 本次移动中需要处理的首个文件错误。
    pub move_warning: Option<String>,
}

/// 组合文件扫描与统一管理的目录迁移。
pub struct ManagedSkillRepository;

/// 本次迁移限定的来源目录或文档清单。
pub enum MoveRequest {
    Source(PathBuf),
    Selected(Vec<PathBuf>),
}

impl ManagedSkillRepository {
    /// 扫描目录并执行迁移。`sources` 为配置来源，`center` 为仓库，`apply_to` 为迁移范围，`stored_ids` 为已有路径关联。
    pub fn scan(
        &self,
        mut sources: MoveSources,
        center: &Path,
        apply_to: Option<&MoveRequest>,
        stored_ids: &[String],
    ) -> ManagedScan {
        let directories = std::mem::take(&mut sources.scan_entries);
        let real_center = center.canonicalize();
        let files = FileSkillRepository {
            center: real_center.as_deref().ok(),
        };
        let mut catalog = files.scan(&directories);
        let mut relocations = HashMap::new();
        let mut moved = 0;
        let mut move_warning = if apply_to.is_some() {
            real_center
                .as_ref()
                .err()
                .map(|error| format!("{}: {error}", center.display()))
        } else {
            None
        };
        sources.detect(&mut catalog, &real_center);
        if let (Some(MoveRequest::Source(source_root)), Ok(center)) = (apply_to, &real_center)
            && let Some(index) = sources.directories.iter().position(|dir| {
                dir.root == *source_root
                    && dir.entry.move_to_center
                    && !dir.changes.pending.is_empty()
            })
        {
            let documents = tracked_documents(&catalog, stored_ids);
            let (moved_roots, warnings) =
                move_pending(&sources.directories[index].changes.pending, center);
            move_warning = warnings.first().cloned();
            moved = moved_roots.len();
            if moved > 0 {
                relocations = relocated_documents(documents, &moved_roots);
                catalog = files.scan(&directories);
                sources.detect(&mut catalog, &real_center);
            }
            sources.directories[index]
                .changes
                .errors
                .extend(warnings.iter().cloned());
            catalog.warnings.extend(warnings);
        }
        if let (Some(MoveRequest::Selected(selected)), Ok(center)) = (apply_to, &real_center) {
            let documents = tracked_documents(&catalog, stored_ids);
            let flags: Vec<_> = sources
                .directories
                .iter()
                .map(|dir| dir.entry.move_to_center)
                .collect();
            for dir in &mut sources.directories {
                dir.entry.move_to_center = true;
            }
            sources.detect(&mut catalog, &real_center);
            let folders: HashSet<_> = catalog
                .skills
                .iter()
                .filter(|skill| selected.contains(&skill.path) && !skill.folder.starts_with(center))
                .map(|skill| skill.folder.clone())
                .collect();
            let pending: Vec<_> = sources
                .directories
                .iter()
                .flat_map(|dir| &dir.changes.pending)
                .filter(|item| folders.contains(&item.folder))
                .cloned()
                .collect();
            let allowed: HashSet<_> = pending.iter().map(|item| &item.folder).collect();
            let mut warnings: Vec<_> = folders
                .iter()
                .filter(|folder| !allowed.contains(folder))
                .map(|folder| {
                    format!(
                        "{}: move unavailable or destination exists",
                        folder.display()
                    )
                })
                .collect();
            warnings.extend(
                selected
                    .iter()
                    .filter(|path| !catalog.skills.iter().any(|skill| &skill.path == *path))
                    .map(|path| format!("{}: skill no longer available", path.display())),
            );
            let (moved_roots, errors) = move_pending(&pending, center);
            warnings.extend(errors);
            moved = moved_roots.len();
            move_warning = warnings.first().cloned();
            relocations = relocated_documents(documents, &moved_roots);
            for (dir, flag) in sources.directories.iter_mut().zip(flags) {
                dir.entry.move_to_center = flag;
                dir.changes = Default::default();
            }
            catalog = files.scan(&directories);
            sources.detect(&mut catalog, &real_center);
            catalog.warnings.extend(warnings);
        }
        ManagedScan {
            catalog,
            directories: sources.directories,
            relocations,
            moved,
            move_warning,
        }
    }
}

/// 收集需要随技能移动更新的文档路径。`catalog` 为扫描快照，`stored_ids` 为已保存的位置关联。
fn tracked_documents(catalog: &ScanResult, stored_ids: &[String]) -> HashMap<String, PathBuf> {
    let mut documents = HashMap::new();
    for skill in &catalog.skills {
        if let Some(name) = skill.path.file_name() {
            documents.insert(skill.id.clone(), skill.folder.join(name));
        }
    }
    for id in stored_ids {
        if !documents.contains_key(id)
            && let Ok(path) = Path::new(id).canonicalize()
        {
            let document = documents
                .get(path.to_string_lossy().as_ref())
                .cloned()
                .unwrap_or(path);
            documents.insert(id.clone(), document);
        }
    }
    documents
}

/// 移动一个目录内全部待整理的技能。`pending` 为待移动的真实目录，`center` 为仓库。
fn move_pending(
    pending: &[SkillChange],
    center: &Path,
) -> (HashMap<PathBuf, PathBuf>, Vec<String>) {
    let mut candidates: Vec<_> = pending.iter().map(|item| &item.folder).collect();
    candidates.sort_by_key(|path| (path.components().count(), *path));
    let mut attempted = HashSet::new();
    let mut moved_roots = HashMap::new();
    let mut warnings = Vec::new();
    for source in candidates {
        let Some(name) = source.file_name() else {
            continue;
        };
        let destination = center.join(name);
        // 嵌套技能由最外层技能整体迁移，发生冲突时也保留完整源目录。
        if source.ancestors().any(|path| attempted.contains(path)) {
            continue;
        }
        attempted.insert(source.clone());
        match transfer::move_directory(source, &destination) {
            Ok(warning) => {
                moved_roots.insert(source.clone(), destination);
                warnings.extend(warning);
            }
            Err(error) => warnings.push(format!("{}: {error}", source.display())),
        }
    }
    (moved_roots, warnings)
}

/// 解析已迁移文档的新标识。`documents` 为迁移前的文档位置，`roots` 为成功移动的目录对。
fn relocated_documents(
    documents: HashMap<String, PathBuf>,
    roots: &HashMap<PathBuf, PathBuf>,
) -> HashMap<String, String> {
    documents
        .into_iter()
        .filter_map(|(id, path)| {
            let (source, destination) = path.ancestors().find_map(|p| roots.get_key_value(p))?;
            let target = destination
                .join(path.strip_prefix(source).ok()?)
                .canonicalize()
                .ok()?;
            let new_id = target.to_string_lossy().into_owned();
            (id != new_id).then_some((id, new_id))
        })
        .collect()
}
