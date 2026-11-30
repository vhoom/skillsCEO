use serde::{Deserialize, Serialize};

/// 一份普通 TXT 的文件名、原样正文与可选描述。
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prompt {
    pub title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}
