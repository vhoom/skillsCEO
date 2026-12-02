use super::{ImportAnalysis, PreparedSkill, snapshot};
use crate::infrastructure::{
    atomic::rename_directory,
    files::validate_import_document,
    installation::{InstallError, InstallOutcome, copy_directory},
    paths::resolve_directory,
};
use std::{fs, io, path::Path};

/// 重新核对快照并通过同盘暂存目录安装技能。`skill` 为已识别技能，`center` 为仓库根目录。
pub(super) fn install(
    skill: &PreparedSkill,
    center: &Path,
) -> Result<InstallOutcome, InstallError> {
    let source = skill
        .document
        .parent()
        .ok_or_else(|| io::Error::other("Invalid skill source"))?;
    let name = source
        .file_name()
        .ok_or_else(|| io::Error::other("Invalid skill folder name"))?;
    let destination = center.join(name);
    match &skill.analysis {
        ImportAnalysis::Conflict { .. } => {
            return Err(InstallError::DestinationExists(destination));
        }
        ImportAnalysis::Failed { reason, .. } => {
            return Err(io::Error::other(reason.clone()).into());
        }
        _ => {}
    }
    let real_source = fs::canonicalize(source)?;
    let real_center = resolve_directory(center)?;
    if real_center != skill.repository {
        return Err(
            io::Error::other("Repository changed since import analysis; scan again").into(),
        );
    }
    if real_source.starts_with(&real_center) || real_center.starts_with(&real_source) {
        return Err(io::Error::other("Import source and repository must not overlap").into());
    }
    if validate_import_document(&skill.document).map_err(io::Error::other)? != skill.hash
        || snapshot::capture(source)? != skill.source_snapshot
    {
        return Err(io::Error::other("Source changed since import analysis; scan again").into());
    }
    let current = target_snapshot(&destination)?;
    if current.as_ref() == Some(&skill.source_snapshot) {
        return Ok(InstallOutcome::AlreadyPresent(destination));
    }
    if current != skill.target_snapshot {
        return Err(
            io::Error::other("Destination changed since import analysis; scan again").into(),
        );
    }
    fs::create_dir_all(center)?;
    if fs::canonicalize(center)? != real_center {
        return Err(io::Error::other("Repository path changed during import").into());
    }
    let temporary = tempfile::Builder::new()
        .prefix(".skillsceo-moving-import-")
        .tempdir_in(center)?;
    let staged = temporary.path().join("incoming");
    copy_directory(source, &staged)?;
    if snapshot::capture(&staged)? != skill.source_snapshot
        || snapshot::capture(source)? != skill.source_snapshot
        || validate_import_document(&staged.join(skill.document.file_name().unwrap_or_default()))
            .map_err(io::Error::other)?
            != skill.hash
    {
        return Err(io::Error::other("Source changed while copying; import cancelled").into());
    }
    for (relative, digest) in &skill.source_snapshot {
        if digest.is_some() {
            fs::OpenOptions::new()
                .write(true)
                .open(staged.join(relative))?
                .sync_all()?;
        }
    }
    if target_snapshot(&destination)? != current || fs::canonicalize(center)? != real_center {
        return Err(io::Error::other("Destination changed while copying; import cancelled").into());
    }
    if let Some(expected) = &current {
        replace(temporary, &destination, expected)?;
    } else {
        rename_directory(&staged, &destination)?;
    }
    Ok(InstallOutcome::Added(destination))
}

/// 备份并替换已核对目录，失败时恢复原目录。`temporary` 为同盘暂存目录，`destination` 为仓库目标，`expected` 为允许替换的旧内容。
fn replace(
    temporary: tempfile::TempDir,
    destination: &Path,
    expected: &snapshot::Tree,
) -> io::Result<()> {
    let staged = temporary.path().join("incoming");
    // 备份开始后保留事务目录，异常退出时原目录不会被自动清理。
    let transaction = temporary.keep();
    let backup = transaction.join("previous");
    log::info!("Import replacement backup: {}", backup.display());
    rename_directory(destination, &backup)?;
    let replacement = (|| -> io::Result<snapshot::Tree> {
        if snapshot::capture(&backup)? != *expected {
            return Err(io::Error::other("Destination changed before replacement"));
        }
        let incoming = snapshot::capture(&staged)?;
        rename_directory(&staged, destination)?;
        Ok(incoming)
    })();
    let installed = match replacement {
        Ok(snapshot) => snapshot,
        Err(error) => {
            return match rename_directory(&backup, destination) {
                Ok(()) => Err(io::Error::other(format!(
                    "{error}; original restored; staging retained at {}",
                    transaction.display()
                ))),
                Err(rollback) => Err(io::Error::other(format!(
                    "{error}; rollback failed: {rollback}; original retained at {}",
                    backup.display()
                ))),
            };
        }
    };
    if snapshot::capture(destination)? != installed || snapshot::capture(&backup)? != *expected {
        return Err(io::Error::other(format!(
            "Replacement installed; backup changed and retained at {}",
            backup.display()
        )));
    }
    fs::remove_dir_all(&backup).map_err(|error| {
        io::Error::other(format!(
            "Replacement installed; backup retained at {}: {error}",
            backup.display()
        ))
    })?;
    fs::remove_dir(&transaction)?;
    Ok(())
}

/// 读取目标目录快照，未占用时返回空值。`target` 为仓库中的同名目录。
fn target_snapshot(target: &Path) -> io::Result<Option<snapshot::Tree>> {
    match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.is_dir() => snapshot::capture(target).map(Some),
        Ok(_) => Err(io::Error::other(format!(
            "Destination is not an independent directory: {}",
            target.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
