use super::SkillsCeoApp;
use crate::{
    domain::locale::Text,
    infrastructure::installation::{InstallError, InstallOutcome},
};
use eframe::egui;
use std::path::{Path, PathBuf};

/// 一份源文档的安装结果。
pub(super) type InstallResult = (PathBuf, Result<InstallOutcome, InstallError>);

impl SkillsCeoApp {
    /// 汇总文件夹复制结果。`root` 为所选目录，`results` 为逐项结果，`context` 为刷新上下文。
    pub(super) fn finish_folder_copy(
        &mut self,
        root: &Path,
        results: &[InstallResult],
        context: &egui::Context,
    ) {
        let added = results
            .iter()
            .filter(|(_, result)| matches!(result, Ok(InstallOutcome::Added(_))))
            .count();
        if added > 0 {
            self.refresh(context);
        }
        let failed = results.iter().filter(|(_, result)| result.is_err()).count();
        log::info!(
            "Skill copy: requested={}, copied={added}, failed={failed}",
            results.len()
        );
        let message = if let [(_, result)] = results {
            match result {
                Ok(InstallOutcome::Added(path)) => {
                    format!("{} · {}", self.text(Text::SkillCopied), path.display())
                }
                Ok(InstallOutcome::AlreadyPresent(path)) => format!(
                    "{} · {}",
                    self.text(Text::CopyAlreadyPresent),
                    path.display()
                ),
                Err(error) => format!(
                    "{} · {}",
                    root.display(),
                    self.install_error(error, Text::CopyFailed)
                ),
            }
        } else {
            let counts = self
                .text(Text::BatchCopyResult)
                .replace("{copied}", &added.to_string())
                .replace("{present}", &(results.len() - added - failed).to_string())
                .replace("{failed}", &failed.to_string());
            let mut message = format!("{} · {counts}", root.display());
            for (document, error) in results
                .iter()
                .filter_map(|(path, result)| result.as_ref().err().map(|error| (path, error)))
            {
                message.push_str(&format!(
                    "\n{} · {}",
                    document.display(),
                    self.install_error(error, Text::CopyFailed)
                ));
            }
            message
        };
        self.notify(message, failed > 0);
    }

    /// 格式化操作失败原因。`error` 为文件操作错误，`failure` 为读写失败时的操作名称。
    pub(super) fn install_error(&self, error: &InstallError, failure: Text) -> String {
        match error {
            InstallError::LinkRequiresManaged => self.text(Text::LinkRequiresManaged).into(),
            InstallError::InsideSource => self.text(Text::ChooseOutsideSource).into(),
            InstallError::DestinationExists(path) => format!(
                "{} · {}",
                self.text(Text::DestinationExists),
                path.display()
            ),
            InstallError::FileSystem(error) => {
                format!("{} · {error}", self.text(failure))
            }
        }
    }
}
