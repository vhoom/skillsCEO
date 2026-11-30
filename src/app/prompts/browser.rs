use crate::infrastructure::prompts::PromptFile;

/// 浏览列表的排列依据。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum PromptSort {
    #[default]
    Name,
    Modified,
    Size,
}

/// 浏览模式的查询条件。
#[derive(Default)]
pub struct PromptBrowser {
    pub query: String,
    pub sort: PromptSort,
    pub descending: bool,
}

impl PromptBrowser {
    /// 筛选文件名、描述或正文并排列文件下标。`files` 为提示词文件快照。
    pub fn matches(&self, files: &[PromptFile]) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        let mut indices: Vec<_> = files
            .iter()
            .enumerate()
            .filter(|(_, file)| {
                query.is_empty()
                    || file
                        .path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().to_lowercase().contains(&query))
                    || file.prompt.description.to_lowercase().contains(&query)
                    || file.prompt.body.to_lowercase().contains(&query)
            })
            .map(|(index, _)| index)
            .collect();
        indices.sort_by_cached_key(|&index| files[index].prompt.title.to_lowercase());
        let direction = |order: std::cmp::Ordering| {
            if self.descending {
                order.reverse()
            } else {
                order
            }
        };
        match self.sort {
            PromptSort::Name => {
                if self.descending {
                    indices.reverse();
                }
            }
            PromptSort::Modified => {
                indices.sort_by(|&a, &b| direction(files[a].modified.cmp(&files[b].modified)))
            }
            PromptSort::Size => {
                indices.sort_by(|&a, &b| direction(files[a].bytes.cmp(&files[b].bytes)))
            }
        }
        indices
    }
}
