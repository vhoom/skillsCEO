use serde::{Deserialize, Deserializer, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DirectoryEntry {
    /// 目录显示名称。
    pub name: String,
    /// 目录绝对路径或默认路径模板。
    pub path: String,
    /// 是否将此来源中的技能移入中心目录。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub move_to_center: bool,
}

impl DirectoryEntry {
    /// 生成目录名称。`path` 为目录路径。
    pub fn from_path(path: &Path) -> Self {
        let name = path
            .ancestors()
            .find_map(|parent| {
                let name = parent.file_name()?.to_str()?;
                (name.starts_with('.') && name != "." && name != "..").then(|| name.to_owned())
            })
            .unwrap_or_else(|| {
                let label_path = if path.file_name().is_some_and(|name| name == "skills") {
                    path.parent().unwrap_or(path)
                } else {
                    path
                };
                label_path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_string_lossy().into_owned())
            });
        Self {
            name,
            move_to_center: false,
            path: path
                .components()
                .collect::<PathBuf>()
                .to_string_lossy()
                .into_owned(),
        }
    }
}

impl<'de> Deserialize<'de> for DirectoryEntry {
    /// 读取目录记录或旧版路径字符串。`deserializer` 为数据读取器。
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum StoredEntry {
            Path(String),
            Named {
                name: String,
                path: String,
                #[serde(default)]
                move_to_center: bool,
            },
        }
        Ok(match StoredEntry::deserialize(deserializer)? {
            StoredEntry::Path(path) => Self::from_path(Path::new(&path)),
            StoredEntry::Named {
                name,
                path,
                move_to_center,
            } if !name.trim().is_empty() => {
                let path = if Path::new(&path).is_absolute() {
                    Path::new(&path)
                        .components()
                        .collect::<PathBuf>()
                        .to_string_lossy()
                        .into_owned()
                } else {
                    path
                };
                Self {
                    name,
                    path,
                    move_to_center,
                }
            }
            StoredEntry::Named { path, .. } => Self::from_path(Path::new(&path)),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DirectoryKind {
    #[default]
    Normal,
    SymbolicLink,
    /// Windows 目录联接指向的目录。
    Junction(PathBuf),
    OtherLink,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryRole {
    Skills,
    Agents,
}

/// 目录显示名称校验结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryNameError {
    /// 名称为空或只有空白。
    Required,
    /// 名称超过角色允许的字符数。
    TooLong { limit: usize },
}

impl DirectoryRole {
    /// 返回当前目录用途允许的名称字符数。
    pub fn name_limit(self) -> usize {
        match self {
            Self::Skills => 20,
            Self::Agents => 16,
        }
    }

    /// 校验并修整显示名称。`name` 为用户输入，按 Unicode 字符计数。
    pub fn validate_name(self, name: &str) -> Result<String, DirectoryNameError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DirectoryNameError::Required);
        }
        let limit = self.name_limit();
        if name.chars().count() > limit {
            return Err(DirectoryNameError::TooLong { limit });
        }
        Ok(name.into())
    }

    /// 创建目录项。`path` 为目录路径，`name` 为手动名称；技能可自动命名，agent 必须提供名称。
    pub fn create_entry(
        self,
        path: &Path,
        name: Option<&str>,
    ) -> Result<DirectoryEntry, DirectoryNameError> {
        let mut entry = DirectoryEntry::from_path(path);
        entry.name = match name {
            Some(name) => self.validate_name(name)?,
            None if self == Self::Skills => self.validate_name(
                &entry
                    .name
                    .trim()
                    .chars()
                    .take(self.name_limit())
                    .collect::<String>(),
            )?,
            None => return Err(DirectoryNameError::Required),
        };
        Ok(entry)
    }
}

/// 添加技能时使用的文件操作策略。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillOperation {
    Copy,
    #[default]
    Link,
}
