use super::{Dialog, SkillsCeoApp};
use crate::domain::{catalog::Skill, directory::DirectoryEntry, locale::Text};
use crate::infrastructure::installation::DestinationStatus;

/// 向 agent 添加当前选择时的操作状态。
#[derive(Clone, Copy)]
pub enum AgentAddState {
    Ready,
    Mixed,
    Added,
    Occupied,
    CheckTarget,
    Busy(Text),
    Restricted(Text),
}

/// Agent 按钮提交的操作。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AgentAction {
    /// 单个按钮：未添加则添加，已添加则移除。
    Toggle,
    /// 只添加尚未添加的技能。
    Add,
    /// 只移除已添加的技能。
    Remove,
}

impl AgentAddState {
    /// 返回需要在按钮旁解释的状态。
    pub fn reason(self) -> Option<Text> {
        match self {
            Self::Ready => None,
            Self::Mixed => Some(Text::AgentMixed),
            Self::Added => Some(Text::SkillAlreadyAdded),
            Self::Occupied => Some(Text::DestinationExists),
            Self::CheckTarget => Some(Text::CheckAgentTarget),
            Self::Busy(reason) | Self::Restricted(reason) => Some(reason),
        }
    }
}

impl SkillsCeoApp {
    /// 从最近一次扫描计算按钮状态。`skills` 为单项或批量选择，`agent` 为目标。
    pub fn agent_add_state(&self, skills: &[&Skill], agent: &DirectoryEntry) -> AgentAddState {
        if let Some(progress) = self.file_operation_status() {
            return AgentAddState::Busy(progress);
        }
        if self.is_scanning() {
            return AgentAddState::Busy(Text::Loading);
        }
        if skills.is_empty() {
            return AgentAddState::Restricted(Text::SkillUnavailable);
        }
        let mut added = false;
        let mut vacant = false;
        let mut unavailable = AgentAddState::CheckTarget;
        for skill in skills {
            match self.agent_destinations.status(agent, skill) {
                Some(DestinationStatus::Added(_)) => added = true,
                Some(DestinationStatus::Vacant) => vacant = true,
                Some(DestinationStatus::Conflict) => unavailable = AgentAddState::Occupied,
                None => {}
            }
        }
        match (added, vacant) {
            (true, true) => AgentAddState::Mixed,
            (true, false) => AgentAddState::Added,
            (false, true) => AgentAddState::Ready,
            (false, false) => unavailable,
        }
    }

    /// 弹出 agent 操作提醒。`message` 为目标与原因；其他表单打开时延后显示。
    pub(super) fn remind_agent(&mut self, message: String) {
        if self.dialog.is_none() {
            self.dialog = Some(Dialog::AgentReminder(message));
        } else {
            self.pending_agent_reminder = Some(message);
        }
    }
}
