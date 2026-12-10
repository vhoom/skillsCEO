use crate::domain::prompt::Prompt;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use tempfile::NamedTempFile;
mod descriptions;

/// 从磁盘读取的提示词及其原始路径。
#[derive(Clone)]
pub struct PromptFile {
    pub path: PathBuf,
    pub prompt: Prompt,
    pub bytes: u64,
    pub modified: Option<SystemTime>,
    sha256: [u8; 32],
}

/// 每个提示词使用单独的 UTF-8 文本文件。
pub struct PromptStore {
    pub directory: PathBuf,
}

impl PromptStore {
    /// 加载文本文件并收集逐文件读取错误。
    pub fn load(&self) -> io::Result<(Vec<PromptFile>, Vec<String>)> {
        let entries = match fs::read_dir(&self.directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Default::default()),
            Err(error) => return Err(error),
        };
        let mut files = Vec::new();
        let mut warnings = Vec::new();
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
                || !entry.file_type()?.is_file()
            {
                continue;
            }
            let title = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            match entry
                .metadata()
                .and_then(|metadata| Ok((read_source(&path)?, metadata)))
            {
                Ok(((body, sha256), metadata)) => {
                    let description = descriptions::read(&path).unwrap_or_else(|error| {
                        warnings.push(format!("{} · {error}", path.display()));
                        String::new()
                    });
                    files.push(PromptFile {
                        path,
                        prompt: Prompt {
                            title,
                            body,
                            description,
                        },
                        bytes: metadata.len(),
                        modified: metadata.modified().ok(),
                        sha256,
                    });
                }
                Err(error) => warnings.push(format!("{} · {error}", path.display())),
            }
        }
        files.sort_by_cached_key(|file| {
            (file.prompt.title.to_lowercase(), file.prompt.title.clone())
        });
        Ok((files, warnings))
    }

    /// 写入完整稿件。`original` 为编辑前的文件，`prompt` 为标题和正文。
    pub fn save(&self, original: Option<&PromptFile>, prompt: &Prompt) -> io::Result<PromptFile> {
        let title = prompt.title.trim();
        if !valid_title(title) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        fs::create_dir_all(&self.directory)?;
        let target = match original {
            Some(file) if file.prompt.title == title => self
                .directory
                .join(file.path.file_name().ok_or(io::ErrorKind::InvalidInput)?),
            _ => self.directory.join(format!("{title}.txt")),
        };
        if let Some(file) = original {
            check_original(file)?;
        }
        let same = original
            .is_some_and(|file| file.path == target || same_file_spelling(&file.path, &target));
        if !same && fs::symlink_metadata(&target).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let previous = original
            .filter(|_| same)
            .map_or("", |file| file.prompt.description.as_str());
        let mut temp = NamedTempFile::new_in(&self.directory)?;
        let sha256 = if let Some(file) = original.filter(|file| file.prompt.body == prompt.body) {
            io::copy(&mut fs::File::open(&file.path)?, &mut temp)?;
            file.sha256
        } else {
            temp.write_all(prompt.body.as_bytes())?;
            Sha256::digest(prompt.body.as_bytes()).into()
        };
        temp.flush()?;
        let metadata = temp.as_file().metadata()?;
        descriptions::with_change(&target, previous, &prompt.description, || {
            if same {
                temp.persist(&target)?;
                return Ok(());
            }
            temp.persist_noclobber(&target)?;
            if let Some(file) = original
                && let Err(error) = Self::remove(file)
            {
                if let Err(cleanup) = fs::remove_file(&target) {
                    return Err(io::Error::other(format!(
                        "{error} · {} · {cleanup}",
                        target.display()
                    )));
                }
                return Err(error);
            }
            Ok(())
        })?;
        Ok(PromptFile {
            path: target,
            prompt: Prompt {
                title: title.to_owned(),
                body: prompt.body.clone(),
                description: prompt.description.clone(),
            },
            bytes: metadata.len(),
            modified: metadata.modified().ok(),
            sha256,
        })
    }

    /// 删除仍与已读版本一致的文件。`file` 为已打开的提示词。
    pub fn remove(file: &PromptFile) -> io::Result<()> {
        check_original(file)?;
        descriptions::with_change(&file.path, &file.prompt.description, "", || {
            fs::remove_file(&file.path)
        })
    }

    /// 将设置中的原稿转存为文本文件。`prompt` 为待转存的提示词。
    pub fn import(&self, prompt: &Prompt) -> io::Result<()> {
        let mut copy = prompt.clone();
        let title = copy.title.trim().replace(
            |ch: char| ch.is_control() || r#"<>:"/\|?*"#.contains(ch),
            "_",
        );
        let title = title.trim_end_matches(['.', ' ']);
        let base = if valid_title(title) {
            title.to_owned()
        } else {
            format!("_{title}")
        };
        for number in 1.. {
            copy.title = if number == 1 {
                base.clone()
            } else {
                format!("{base} ({number})")
            };
            match self.save(None, &copy) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    let path = self.directory.join(format!("{}.txt", copy.title));
                    if fs::symlink_metadata(&path)?.is_file()
                        && read_body(&path).is_ok_and(|body| body == copy.body)
                        && descriptions::read(&path)
                            .is_ok_and(|description| description == copy.description)
                    {
                        return Ok(());
                    }
                }
                result => return result.map(|_| ()),
            }
        }
        unreachable!()
    }
}

/// 读取 UTF-8 正文并识别字节序标记。`path` 为文本路径。
fn read_body(path: &Path) -> io::Result<String> {
    read_source(path).map(|(body, _)| body)
}

/// 读取正文及原始字节摘要。`path` 为文本文件路径。
fn read_source(path: &Path) -> io::Result<(String, [u8; 32])> {
    let mut body = fs::read_to_string(path)?;
    let hash = Sha256::digest(body.as_bytes()).into();
    if body.starts_with('\u{feff}') {
        body.drain(..'\u{feff}'.len_utf8());
    }
    Ok((body, hash))
}

/// 检查文件是否仍是编辑前的版本。`file` 为读取时的快照。
fn check_original(file: &PromptFile) -> io::Result<()> {
    if !fs::symlink_metadata(&file.path)?.is_file() || read_source(&file.path)?.1 != file.sha256 {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    Ok(())
}

/// 判断不同拼写是否对应同一个普通文件路径。`original` 为原路径，`target` 为新路径。
fn same_file_spelling(original: &Path, target: &Path) -> bool {
    fs::symlink_metadata(target).is_ok_and(|m| m.is_file())
        && fs::canonicalize(original)
            .is_ok_and(|path| fs::canonicalize(target).is_ok_and(|other| path == other))
}

/// 校验可用作文本文件名的标题。`title` 为已修整的标题。
pub fn valid_title(title: &str) -> bool {
    if title.is_empty()
        || title.ends_with('.')
        || title
            .chars()
            .any(|ch| ch.is_control() || r#"<>:"/\|?*"#.contains(ch))
    {
        return false;
    }
    let stem = title
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|n| {
            matches!(
                n,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}
