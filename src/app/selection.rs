use super::SkillsCeoApp;
use crate::{domain::catalog::Skill, infrastructure::removal::JunctionRemoval};
use std::collections::HashSet;

impl SkillsCeoApp {
    /// 返回普通技能列表中勾选的文档。
    pub fn selected_skills(&self) -> Vec<&Skill> {
        self.skills
            .iter()
            .filter(|skill| self.selected_paths.contains(&skill.path))
            .collect()
    }

    /// 枚举查重页所选路径中直接位于目录联接入口的文档。
    pub fn selected_junctions(&self) -> impl Iterator<Item = JunctionRemoval> + '_ {
        self.skill_index
            .by_sha256
            .iter()
            .flat_map(move |(hash, record)| {
                record.locations.iter().filter_map(move |(path, location)| {
                    let target = location.junction_target.as_ref()?;
                    self.selected_paths.contains(path).then(|| JunctionRemoval {
                        document: path.clone(),
                        hash: hash.clone(),
                        target: target.clone(),
                    })
                })
            })
    }

    /// 清除刷新后消失的行和不再属于重复分组的位置。
    pub(super) fn retain_available_selection(&mut self) {
        if self.selected_paths.is_empty() {
            return;
        }
        let available: HashSet<_> = if self.duplicate_view.is_some() {
            let visible: HashSet<_> = self.skills.iter().map(|skill| &skill.hash).collect();
            self.skill_index
                .by_sha256
                .iter()
                .filter(|(hash, record)| record.locations.len() > 1 && visible.contains(hash))
                .flat_map(|(_, record)| record.locations.keys())
                .collect()
        } else {
            self.skills.iter().map(|skill| &skill.path).collect()
        };
        self.selected_paths.retain(|path| available.contains(path));
    }
}
