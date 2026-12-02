pub mod catalog;
pub mod directory;
pub mod locale;
pub mod manual_skill;
pub mod preferences;
pub mod prompt;
pub mod skill_index;

/// 程序显示名称，供原生窗口、导航和关于页共用。
pub const APP_NAME: &str = "SkillsCEO";

/// 本地构建日期版本，格式为年份减 2025、月份、日期。
pub const APP_VERSION: &str = env!("SKILLSCEO_VERSION");
