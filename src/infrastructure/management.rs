use super::files::FileSkillRepository;
use crate::domain::catalog::{ScanResult, SkillRepository};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

mod agents;
mod changes;
mod sources;
mod transfer;
pub use agents::AgentOverlap;
pub use changes::SkillChange;
pub use sources::{ManagedDirectory, MoveSources};
pub use transfer::{Collected, ReleaseReport, release_all};

/// 扫描及可选收纳后的技能目录快照。
pub struct ManagedScan {
    pub catalog: ScanResult,
    pub directories: Vec<ManagedDirectory>,
    /// 已复制到仓库并核对一致、原目录尚未处理的技能。
    pub collected: Vec<Collected>,
    /// 本次收纳中未处理的技能及原因。
    pub warnings: Vec<String>,
}

/// 组合文件扫描与仓库收纳。
pub struct ManagedSkillRepository;

/// 本次收纳的范围。
#[derive(Clone)]
pub enum MoveRequest {
    /// 所有纳入自动管理的目录。
    Auto,
    /// 指定真实来源根目录。
    Sources(Vec<PathBuf>),
    /// 技能库中所选的技能文档。
    Selected(Vec<PathBuf>),
}

impl ManagedSkillRepository {
    /// 扫描目录，按范围把新增技能复制到仓库并核对一致，不改动来源。`sources` 为配置来源，`center` 为仓库，`apply_to` 为收纳范围。
    pub fn scan(
        &self,
        mut sources: MoveSources,
        center: &Path,
        apply_to: Option<&MoveRequest>,
    ) -> ManagedScan {
        let directories = std::mem::take(&mut sources.scan_entries);
        let real_center = center.canonicalize();
        let files = FileSkillRepository {
            center: real_center.as_deref().ok(),
        };
        let mut catalog = files.scan(&directories);
        sources.detect(&mut catalog, &real_center);
        let mut scan = ManagedScan {
            catalog,
            directories: Vec::new(),
            collected: Vec::new(),
            warnings: Vec::new(),
        };
        if let Some(request) = apply_to {
            match &real_center {
                Ok(_) => {
                    let items = requested(&sources, &scan.catalog, request, &mut scan.warnings);
                    collect_all(&items, &mut scan);
                    if !scan.collected.is_empty() {
                        scan.catalog = files.scan(&directories);
                        sources.detect(&mut scan.catalog, &real_center);
                    }
                }
                Err(error) => scan.warnings.push(format!("{}: {error}", center.display())),
            }
            scan.catalog.warnings.extend(scan.warnings.iter().cloned());
        }
        scan.directories = sources.directories;
        scan
    }
}

/// 列出收纳范围内的新增和重复技能。`sources` 为检测结果，`catalog` 为扫描快照，`request` 为范围，`warnings` 收集无法收纳的所选技能。
fn requested(
    sources: &MoveSources,
    catalog: &ScanResult,
    request: &MoveRequest,
    warnings: &mut Vec<String>,
) -> Vec<SkillChange> {
    fn items(dir: &ManagedDirectory) -> impl Iterator<Item = &SkillChange> {
        dir.changes.pending.iter().chain(&dir.changes.duplicates)
    }
    match request {
        MoveRequest::Auto => sources
            .directories
            .iter()
            .filter(|dir| dir.entry.move_to_center)
            .flat_map(items)
            .cloned()
            .collect(),
        MoveRequest::Sources(roots) => sources
            .directories
            .iter()
            .filter(|dir| roots.contains(&dir.root))
            .flat_map(items)
            .cloned()
            .collect(),
        MoveRequest::Selected(documents) => {
            let folders: HashSet<_> = catalog
                .skills
                .iter()
                .filter(|skill| documents.contains(&skill.path))
                .map(|skill| &skill.folder)
                .collect();
            let chosen: Vec<_> = sources
                .directories
                .iter()
                .flat_map(items)
                .filter(|item| folders.contains(&item.folder))
                .cloned()
                .collect();
            for document in documents {
                match catalog.skills.iter().find(|skill| &skill.path == document) {
                    None => {
                        warnings.push(format!("{}: skill no longer available", document.display()))
                    }
                    Some(skill) if !chosen.iter().any(|item| item.folder == skill.folder) => {
                        warnings.push(format!("{}: cannot be collected", document.display()))
                    }
                    Some(_) => {}
                }
            }
            chosen
        }
    }
}

/// 复制并核对每个技能，嵌套技能随最外层技能一起处理。`items` 为待收纳项，`scan` 记录结果和错误。
fn collect_all(items: &[SkillChange], scan: &mut ManagedScan) {
    let mut candidates: Vec<_> = items.iter().collect();
    candidates.sort_by_key(|item| (item.folder.components().count(), item.folder.clone()));
    let mut attempted = HashSet::new();
    for item in candidates {
        if item.folder.ancestors().any(|path| attempted.contains(path)) {
            continue;
        }
        attempted.insert(item.folder.clone());
        match transfer::collect(&item.folder, &item.target) {
            Ok(()) => scan.collected.push(Collected {
                folder: item.folder.clone(),
                target: item.target.clone(),
            }),
            Err(error) => scan
                .warnings
                .push(format!("{}: {error}", item.folder.display())),
        }
    }
}
