use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// 判断技能是否在仓库中。`center`、`folder`、`document` 分别为仓库、技能目录和文档的真实路径。
pub fn contains_skill(center: &Path, folder: &Path, document: &Path) -> bool {
    folder != center && folder.starts_with(center) && document.starts_with(center)
}

/// 解析目录链接，并保留尚未创建的末级目录。`path` 为绝对路径。
pub fn resolve_directory(path: &Path) -> io::Result<PathBuf> {
    if !path.is_absolute() {
        return Err(io::Error::other("Expected an absolute directory path"));
    }
    let mut ancestor = path;
    let mut missing = Vec::new();
    loop {
        match fs::symlink_metadata(ancestor) {
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                missing.push(
                    ancestor
                        .file_name()
                        .ok_or_else(|| io::Error::other("Invalid directory"))?,
                );
                ancestor = ancestor
                    .parent()
                    .ok_or_else(|| io::Error::other("Invalid directory"))?;
            }
            Err(error) => return Err(error),
        }
    }
    let mut resolved = ancestor.canonicalize()?;
    if !resolved.is_dir() {
        return Err(io::Error::other("Expected a directory"));
    }
    resolved.extend(missing.into_iter().rev());
    Ok(resolved)
}

/// 解析唯一的数据根目录：debug 固定到开发项目，release 固定到用户主目录；不读取当前工作目录。
pub fn data_directory() -> io::Result<PathBuf> {
    #[cfg(debug_assertions)]
    {
        Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".skillceo"))
    }
    #[cfg(not(debug_assertions))]
    {
        Ok(user_directory()?.join(".skillceo"))
    }
}

/// 解析统一管理的技能目录，固定为当前数据目录下的 skills-center/skills。
pub fn skills_center_directory() -> io::Result<PathBuf> {
    Ok(data_directory()?.join("skills-center").join("skills"))
}

/// 读取用户主目录。
pub fn user_directory() -> io::Result<PathBuf> {
    let variable = if cfg!(target_os = "windows") {
        "USERPROFILE"
    } else {
        "HOME"
    };
    let home = std::env::var_os(variable).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("User home is unavailable: {variable}"),
        )
    })?;
    let home = PathBuf::from(home);
    if !home.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "User home must be an absolute path",
        ));
    }
    Ok(home)
}
