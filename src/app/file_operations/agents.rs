use super::{Outcome, SkillsCeoApp};
use crate::{
    app::{AgentAction, AgentAddState},
    domain::{catalog::Skill, directory::DirectoryEntry, locale::Text},
    infrastructure::{
        installation::{
            DestinationStatus, FileSkillInstaller, InstallError, InstallOutcome, agent_slot,
        },
        removal::RemovalError,
    },
};
use eframe::egui;
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

/// 一次 Agent 切换中已完成的操作及失败原因。
#[derive(Default)]
pub(super) struct AgentReport {
    name: String,
    added: usize,
    removed: usize,
    present: usize,
    errors: Vec<(PathBuf, AgentError)>,
}

enum AgentError {
    Add(InstallError),
    Remove(RemovalError),
    Target(Text),
}

impl SkillsCeoApp {
    /// 按目标的已安装状态添加或移除。`documents` 为所选入口，`agent` 为目标，`state` 为按钮状态，`action` 为提交的操作，`context` 用于刷新。
    pub fn add_skill_documents(
        &mut self,
        documents: Vec<PathBuf>,
        agent: &DirectoryEntry,
        state: AgentAddState,
        action: AgentAction,
        context: &egui::Context,
    ) {
        if let AgentAddState::Busy(reason) = state {
            self.remind_agent(format!(
                "{}\n{} {}",
                agent.name,
                self.text(reason),
                self.text(Text::RetryAfterOperation)
            ));
            return;
        }
        if documents.is_empty()
            || self.is_busy()
            || (action == AgentAction::Toggle && matches!(state, AgentAddState::Mixed))
        {
            return;
        }
        let selected: HashSet<_> = documents.iter().collect();
        let mut slots: BTreeMap<_, Vec<&Skill>> = BTreeMap::new();
        for skill in self
            .skills
            .iter()
            .filter(|skill| selected.contains(&skill.path))
        {
            if let Some(name) = agent_slot(&skill.path) {
                slots.entry(name).or_default().push(skill);
            }
        }
        let mut report = AgentReport {
            name: agent.name.clone(),
            ..Default::default()
        };
        let mut installs = Vec::new();
        let mut removals = Vec::new();
        for (name, skills) in slots {
            let target = PathBuf::from(&agent.path).join(name);
            match self.agent_add_state(&skills, agent) {
                AgentAddState::Ready if action != AgentAction::Remove => {
                    for skill in skills {
                        installs.push((
                            skill.path.clone(),
                            skill
                                .source
                                .operation(self.preferences.agent_skill_operation),
                        ));
                    }
                }
                AgentAddState::Added if action != AgentAction::Add => {
                    if let Some(DestinationStatus::Added(plan)) =
                        self.agent_destinations.status(agent, skills[0])
                    {
                        let peers: Vec<_> = self
                            .skill_index
                            .by_sha256
                            .get(&plan.hash)
                            .into_iter()
                            .flat_map(|record| record.locations.keys().cloned())
                            .collect();
                        removals.push((target, Arc::clone(plan), peers));
                    }
                }
                AgentAddState::Ready | AgentAddState::Added => {}
                AgentAddState::Occupied if action == AgentAction::Remove => {}
                AgentAddState::Occupied => report
                    .errors
                    .push((target, AgentError::Target(Text::DestinationExists))),
                _ => report
                    .errors
                    .push((target, AgentError::Target(Text::CheckAgentTarget))),
            }
        }
        if installs.is_empty() && removals.is_empty() && report.errors.is_empty() {
            return;
        }
        let center = self.skills_center.clone();
        let agent = agent.clone();
        self.start_operation(Text::ToggleAgentSkills, context, move || {
            for (document, mode) in installs {
                match FileSkillInstaller.install(&document, &agent, mode, &center) {
                    Ok(InstallOutcome::Added(_)) => report.added += 1,
                    Ok(InstallOutcome::AlreadyPresent(_)) => report.present += 1,
                    Err(error) => report.errors.push((document, AgentError::Add(error))),
                }
            }
            for (target, plan, peers) in removals {
                match plan.remove(&agent, &peers) {
                    Ok(()) => report.removed += 1,
                    Err(error) => report.errors.push((target, AgentError::Remove(error))),
                }
            }
            Outcome::AgentToggle(report)
        });
    }

    /// 展示切换结果并重新核对实际目录。`report` 为计数和错误，`context` 用于刷新。
    pub(super) fn finish_agent_toggle(&mut self, report: AgentReport, context: &egui::Context) {
        let mut message = self
            .text(Text::AgentToggleResult)
            .replace("{added}", &report.added.to_string())
            .replace("{removed}", &report.removed.to_string())
            .replace("{present}", &report.present.to_string())
            .replace("{failed}", &report.errors.len().to_string());
        log::info!(
            "Agent {}: added={}, removed={}, present={}, failed={}",
            report.name,
            report.added,
            report.removed,
            report.present,
            report.errors.len()
        );
        for (path, error) in &report.errors {
            let reason = match error {
                AgentError::Add(error) => self.install_error(error),
                AgentError::Remove(error) => self.removal_error_message(error),
                AgentError::Target(reason) => self.text(*reason).into(),
            };
            log::warn!("Agent {} at {}: {reason}", report.name, path.display());
            message.push_str(&format!("\n{} · {reason}", path.display()));
        }
        self.notify(
            format!("{} · {message}", report.name),
            !report.errors.is_empty(),
        );
        self.refresh(context);
    }
}
