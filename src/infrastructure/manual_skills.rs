use crate::domain::manual_skill::{ManualSkillCatalog, ManualSkillMetadata};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// 手动技能元数据的本地持久化适配器。
pub struct ManualSkillStore {
    /// 元数据文件路径。
    path: PathBuf,
}

impl ManualSkillStore {
    /// 绑定数据目录。`directory` 为应用数据根目录。
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join("manual-skills.json"),
        }
    }

    /// 读取已登记的手动信息，首次使用返回空表。
    pub fn load(&self) -> io::Result<ManualSkillCatalog> {
        self.read()?
            .map_or_else(|| Ok(Default::default()), |bytes| decode(&bytes))
    }

    /// 核对原文后登记手动信息。`document` 为入口，`hash` 为扫描摘要，`metadata` 为用户填写内容。
    pub fn register(
        &self,
        document: &Path,
        hash: &str,
        metadata: &ManualSkillMetadata,
    ) -> io::Result<()> {
        if !metadata.is_complete() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if super::files::document_hash(&fs::read(document)?) != hash {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let before = self.read()?;
        let mut catalog = match &before {
            Some(bytes) => decode(bytes)?,
            None => ManualSkillCatalog::default(),
        };
        catalog.insert(
            hash.into(),
            ManualSkillMetadata {
                name: metadata.name.trim().into(),
                description: metadata.description.trim().into(),
            },
        );
        let directory = self.path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(directory)?;
        let mut file = NamedTempFile::new_in(directory)?;
        file.write_all(&serde_json::to_vec_pretty(&catalog)?)?;
        file.as_file().sync_all()?;
        if self.read()? != before || super::files::document_hash(&fs::read(document)?) != hash {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        file.persist(&self.path)?;
        Ok(())
    }

    /// 读取文件原始字节，区分尚未创建的存储文件。
    fn read(&self) -> io::Result<Option<Vec<u8>>> {
        match fs::read(&self.path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// 解析并校验手动技能信息。`bytes` 为 JSON 原始内容。
fn decode(bytes: &[u8]) -> io::Result<ManualSkillCatalog> {
    let catalog: ManualSkillCatalog = serde_json::from_slice(bytes)?;
    if catalog.values().any(|metadata| !metadata.is_complete()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Incomplete manual skill metadata",
        ));
    }
    Ok(catalog)
}
