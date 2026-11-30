use super::SkillsCeoApp;
use crate::{
    domain::locale::Text,
    infrastructure::installation::{InstallError, InstallOutcome},
};
use eframe::egui;
use std::path::PathBuf;

/// 一份源文档的安装结果。
pub(super) type InstallResult = (PathBuf, Result<InstallOutcome, InstallError>);

impl SkillsCeoApp {
    /// 汇总添加结果。`target` 为目标名称，`results` 为逐项结果，`context` 为刷新上下文。
    pub(super) fn finish_installations(
        &mut self,
        target: &str,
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
            "Skill installation: requested={}, added={added}, failed={failed}",
            results.len()
        );
        let message = if let [(_, result)] = results {
            match result {
                Ok(InstallOutcome::Added(path)) => format!(
                    "{} · {target}\n{}",
                    self.text(Text::SkillAdded),
                    path.display()
                ),
                Ok(InstallOutcome::AlreadyPresent(path)) => format!(
                    "{} · {target}\n{}",
                    self.text(Text::SkillAlreadyAdded),
                    path.display()
                ),
                Err(InstallError::LinkRequiresManaged) => {
                    self.text(Text::LinkRequiresManaged).into()
                }
                Err(error) => format!("{target} · {}", self.install_error(error)),
            }
        } else {
            let counts = self
                .text(Text::BatchInstallResult)
                .replace("{added}", &added.to_string())
                .replace("{present}", &(results.len() - added - failed).to_string())
                .replace("{failed}", &failed.to_string());
            let mut message = format!("{target} · {counts}");
            if let Some((document, error)) = results
                .iter()
                .find_map(|(path, result)| result.as_ref().err().map(|error| (path, error)))
            {
                message.push_str(&format!(
                    "\n{} · {}",
                    document.display(),
                    self.install_error(error)
                ));
            }
            message
        };
        self.notify(message, failed > 0);
    }

    /// 格式化安装失败原因。`error` 为目标冲突、来源限制或文件错误。
    pub(super) fn install_error(&self, error: &InstallError) -> String {
        match error {
            InstallError::LinkRequiresManaged => self.text(Text::LinkRequiresManaged).into(),
            InstallError::DestinationExists(path) => format!(
                "{} · {}",
                self.text(Text::DestinationExists),
                path.display()
            ),
            InstallError::FileSystem(error) => {
                format!("{} · {error}", self.text(Text::SkillAddFailed))
            }
        }
    }
}
