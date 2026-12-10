use super::{CollectionKind, SkillsCeoApp};
use crate::domain::{
    catalog::{Collection, GROUP_NAME_LIMIT},
    locale::Text,
};
use std::collections::BTreeSet;

/// 技能组的名称与描述草稿。
#[derive(Clone, Default)]
pub struct GroupForm {
    /// 编辑目标，新建时为空。
    pub index: Option<usize>,
    pub name: String,
    pub description: String,
}

impl SkillsCeoApp {
    /// 读取集合列表。`kind` 为集合类型。
    pub fn collections(&self, kind: CollectionKind) -> &[Collection] {
        match kind {
            CollectionKind::Group => &self.preferences.groups,
            CollectionKind::Tag => &self.preferences.tags,
        }
    }

    /// 取得可修改的集合列表。`kind` 为集合类型。
    fn collections_mut(&mut self, kind: CollectionKind) -> &mut Vec<Collection> {
        match kind {
            CollectionKind::Group => &mut self.preferences.groups,
            CollectionKind::Tag => &mut self.preferences.tags,
        }
    }

    /// 校验集合名。`kind` 为集合类型，`input` 为原始名称，`editing` 为当前编辑项。
    fn collection_name_error(
        &self,
        kind: CollectionKind,
        input: &str,
        editing: Option<usize>,
    ) -> Option<String> {
        let name = input.trim();
        if name.is_empty() {
            return Some(self.text(Text::RequiredName).into());
        }
        if matches!(kind, CollectionKind::Group) && name.chars().count() > GROUP_NAME_LIMIT {
            return Some(
                self.text(Text::NameTooLong)
                    .replace("{limit}", &GROUP_NAME_LIMIT.to_string()),
            );
        }
        self.collections(kind)
            .iter()
            .enumerate()
            .any(|(index, collection)| Some(index) != editing && collection.name == name)
            .then(|| self.text(Text::Duplicate).into())
    }

    /// 创建标签。`input` 为标签名称。
    pub fn create_tag(&mut self, input: &str) -> bool {
        if let Some(error) = self.collection_name_error(CollectionKind::Tag, input, None) {
            self.notify(error, true);
            return false;
        }
        self.insert_collection(
            CollectionKind::Tag,
            Collection {
                name: input.trim().into(),
                ..Default::default()
            },
        )
    }

    /// 打开技能组表单。`index` 指定编辑目标，为空时创建新组。
    pub fn open_group_form(&mut self, index: Option<usize>) {
        let form = match index {
            Some(index) => {
                let Some(group) = self.preferences.groups.get(index) else {
                    return;
                };
                GroupForm {
                    index: Some(index),
                    name: group.name.clone(),
                    description: group.description.clone(),
                }
            }
            None => GroupForm::default(),
        };
        self.dialog = Some(super::Dialog::Group(form));
    }

    /// 返回首个必填或重名错误。`form` 为技能组草稿。
    pub fn group_error(&self, form: &GroupForm) -> Option<String> {
        self.collection_name_error(CollectionKind::Group, &form.name, form.index)
            .or_else(|| {
                form.description
                    .trim()
                    .is_empty()
                    .then(|| self.text(Text::RequiredDescription).into())
            })
    }

    /// 保存组信息，组名筛选随重命名更新。`form` 为创建或编辑的技能组草稿。
    pub fn save_group(&mut self, form: &GroupForm) -> bool {
        if let Some(error) = self.group_error(form) {
            self.notify(error, true);
            return false;
        }
        let name = form.name.trim();
        let description = form.description.trim();
        let Some(index) = form.index else {
            return self.insert_collection(
                CollectionKind::Group,
                Collection {
                    name: name.into(),
                    description: description.into(),
                    ..Default::default()
                },
            );
        };
        let Some(group) = self.preferences.groups.get_mut(index) else {
            return false;
        };
        if group.name == name && group.description == description {
            return true;
        }
        let old_name = std::mem::replace(&mut group.name, name.into());
        let old_description = std::mem::replace(&mut group.description, description.into());
        if !self.save() {
            let group = &mut self.preferences.groups[index];
            group.name = old_name;
            group.description = old_description;
            return false;
        }
        if self.group_filter.as_ref() == Some(&old_name) {
            self.group_filter = Some(name.into());
        }
        true
    }

    /// 保存新集合。`kind` 为集合类型，`collection` 为待插入数据。
    fn insert_collection(&mut self, kind: CollectionKind, collection: Collection) -> bool {
        self.collections_mut(kind).push(collection);
        if !self.save() {
            self.collections_mut(kind).pop();
            return false;
        }
        true
    }

    /// 移除集合并清理对应的筛选。`kind` 为集合类型，`index` 为集合下标。
    pub(super) fn remove_collection(&mut self, kind: CollectionKind, index: usize) {
        if index >= self.collections(kind).len() {
            return;
        }
        let removed = self.collections_mut(kind).remove(index);
        if !self.save() {
            self.collections_mut(kind).insert(index, removed);
            return;
        }
        match kind {
            CollectionKind::Group if self.group_filter.as_ref() == Some(&removed.name) => {
                self.group_filter = None;
            }
            CollectionKind::Tag if self.tag_filter.as_ref() == Some(&removed.name) => {
                self.tag_filter = None;
            }
            _ => {}
        }
    }

    /// 加入成员或请求确认移出。`kind` 为集合类型，`index` 为集合下标，`hashes` 为技能哈希，`member` 表示加入。
    pub fn set_collection_members(
        &mut self,
        kind: CollectionKind,
        index: usize,
        hashes: &[String],
        member: bool,
    ) {
        if member {
            self.update_collection_members(kind, index, hashes, true);
        } else if let Some(collection) = self.collections(kind).get(index) {
            self.dialog = Some(super::Dialog::RemovePreference(
                super::PreferenceRemoval::Members(kind, collection.name.clone(), hashes.into()),
            ));
        }
    }

    /// 保存成员关系。`kind` 为集合类型，`index` 为集合下标，`hashes` 为技能哈希，`member` 指定加入或移除。
    pub(super) fn update_collection_members(
        &mut self,
        kind: CollectionKind,
        index: usize,
        hashes: &[String],
        member: bool,
    ) {
        let Some(collection) = self.collections_mut(kind).get_mut(index) else {
            return;
        };
        let ids = &mut collection.skill_ids;
        let mut selected: BTreeSet<_> = hashes.iter().collect();
        let previous = ids.clone();
        if member {
            for id in &previous {
                selected.remove(id);
            }
            ids.extend(selected.into_iter().cloned());
        } else {
            ids.retain(|id| !selected.contains(id));
        }
        if *ids != previous && !self.save() {
            self.collections_mut(kind)[index].skill_ids = previous;
        }
    }
}
