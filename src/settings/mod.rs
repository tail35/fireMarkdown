//! 设置存储：8 分类、schema_version、缺项补默认、draft 隔离、导入导出。
//! 对应 TEST_CASES.md 的 UT-SET 系列，其中 draft 隔离是重点准入线。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const SCHEMA_VERSION: u32 = 1;

/// 生效级别
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Immediate,
    Restart,
}

/// ① 常规
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct General {
    pub language: String,
    pub startup_behavior: String,
    pub autosave: bool,
    pub autosave_interval_sec: u32,
    pub backup_count: u32,
    pub update_check: bool,
}
impl Default for General {
    fn default() -> Self {
        Self {
            language: "system".into(),
            startup_behavior: "continue".into(),
            autosave: true,
            autosave_interval_sec: 60,
            backup_count: 3,
            update_check: true,
        }
    }
}

/// ② 外观
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    pub theme: String,
    pub font_ui: String,
    pub font_body: String,
    pub font_mono: String,
    pub font_size: u32,
    pub line_height: f32,
    pub doc_width: String,
    pub zoom: u32,
    pub show_outline: bool,
    pub show_statusbar: bool,
    pub cjk_spacing: bool,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            font_ui: "system-ui".into(),
            font_body: "system-ui".into(),
            font_mono: "Consolas".into(),
            font_size: 15,
            line_height: 1.7,
            doc_width: "standard".into(),
            zoom: 100,
            show_outline: true,
            show_statusbar: true,
            cjk_spacing: true,
        }
    }
}

/// ③ 编辑器
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Editor {
    pub default_mode: String,
    pub input_rules: bool,
    pub tab_width: u32,
    pub spaces_for_tab: bool,
    pub soft_wrap: bool,
    pub auto_pairs: bool,
    pub spellcheck: bool,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            default_mode: "wysiwyg".into(),
            input_rules: true,
            tab_width: 4,
            spaces_for_tab: true,
            soft_wrap: true,
            auto_pairs: true,
            spellcheck: false,
        }
    }
}

/// ④ Markdown 与渲染
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Markdown {
    pub dialect: String,
    pub footnote: bool,
    pub tasklist: bool,
    pub tables: bool,
    pub frontmatter: bool,
    pub math: bool,
    pub code_wrap: bool,
    pub code_copy_button: bool,
    pub mermaid_engine: String,
    pub mermaid_theme: String,
    pub mermaid_scale: f32,
    pub custom_css: Option<String>,
}
impl Default for Markdown {
    fn default() -> Self {
        Self {
            dialect: "gfm".into(),
            footnote: true,
            tasklist: true,
            tables: true,
            frontmatter: true,
            math: true,
            code_wrap: false,
            code_copy_button: true,
            mermaid_engine: "merman".into(),
            mermaid_theme: "neutral".into(),
            mermaid_scale: 1.0,
            custom_css: None,
        }
    }
}

/// ⑤ 文件与导出
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Files {
    pub encoding: String,
    pub eol: String,
    pub assoc_md: bool,
    pub explorer_menu: bool,
    pub assets_dir: String,
    pub export_html_selfcontained: bool,
}
impl Default for Files {
    fn default() -> Self {
        Self {
            encoding: "utf8".into(),
            eol: "crlf".into(),
            assoc_md: true,
            explorer_menu: true,
            assets_dir: "assets".into(),
            export_html_selfcontained: true,
        }
    }
}

/// ⑥ 快捷键（简化：自定义映射）
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hotkeys {
    pub global_hotkey: String,
    pub overrides: std::collections::BTreeMap<String, String>,
}
impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            global_hotkey: "ctrl-alt-m".into(),
            overrides: std::collections::BTreeMap::new(),
        }
    }
}

/// ⑦ 高级
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Advanced {
    pub mermaid_cache_limit: u32,
    pub virtualization_threshold: u32,
    pub log_level: String,
    pub log_max_files: u32,
    pub crash_recovery: bool,
    pub developer_mode: bool,
}
impl Default for Advanced {
    fn default() -> Self {
        Self {
            mermaid_cache_limit: 64,
            virtualization_threshold: 1000,
            log_level: "info".into(),
            log_max_files: 10,
            crash_recovery: true,
            developer_mode: false,
        }
    }
}

/// 完整设置（8 分类中的 7 个可配置；关于页为只读信息）
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub schema_version: u32,
    pub general: General,
    pub appearance: Appearance,
    pub editor: Editor,
    pub markdown: Markdown,
    pub files: Files,
    pub hotkeys: Hotkeys,
    pub advanced: Advanced,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            general: General::default(),
            appearance: Appearance::default(),
            editor: Editor::default(),
            markdown: Markdown::default(),
            files: Files::default(),
            hotkeys: Hotkeys::default(),
            advanced: Advanced::default(),
        }
    }
}

/// 反序列化：缺项补默认、schema 版本迁移。
/// 用 serde_json::Value 逐字段合并，保证旧配置向前兼容。
pub fn merge_with_defaults(json: &str) -> Settings {
    let base = Settings::default();
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return base;
    };
    let merged = merge_value(serde_json::to_value(&base).unwrap(), &value);
    serde_json::from_value(merged).unwrap_or(base)
}

fn merge_value(mut base: serde_json::Value, incoming: &serde_json::Value) -> serde_json::Value {
    match (base.as_object_mut(), incoming.as_object()) {
        (Some(b), Some(i)) => {
            for (k, v) in i {
                if k == "schema_version" {
                    continue; // 始终用当前 schema
                }
                if let Some(bv) = b.get_mut(k) {
                    *bv = merge_value(bv.clone(), v);
                } else {
                    b.insert(k.clone(), v.clone());
                }
            }
            serde_json::Value::Object(b.clone())
        }
        _ => incoming.clone(),
    }
}

/// 配置目录：%APPDATA%\FireMarkdown\
pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("FireMarkdown");
        }
    }
    directories::BaseDirs::new()
        .map(|d| d.config_dir().join("FireMarkdown"))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

/// 加载：文件不存在或损坏则返回默认
pub fn load() -> Settings {
    let path = settings_path();
    match std::fs::read_to_string(path) {
        Ok(s) => merge_with_defaults(&s),
        Err(_) => Settings::default(),
    }
}

/// 保存（原子写）
pub fn save(settings: &Settings) -> std::io::Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::document::io::atomic_write(&path, &json, crate::document::io::Encoding::Utf8)
}

/// 导出为 JSON 字符串
pub fn export_json(settings: &Settings) -> String {
    serde_json::to_string_pretty(settings).unwrap_or_default()
}

/// 从 JSON 导入
pub fn import_json(json: &str) -> Result<Settings, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("invalid JSON: {e}"))?;
    if !value.is_object() {
        return Err("root must be object".into());
    }
    Ok(merge_with_defaults(json))
}

/// 设置对话框 draft：所有改动先进 draft，apply 才落到 committed。
/// UT-SET-05 重点准入线：draft 修改不污染 committed。
#[derive(Debug)]
pub struct Draft {
    pub committed: Settings,
    pub working: Settings,
}

impl Draft {
    pub fn new(committed: Settings) -> Self {
        Self { working: committed.clone(), committed }
    }

    pub fn is_dirty(&self) -> bool {
        self.committed != self.working
    }

    /// 应用：draft -> committed，返回是否发生变化
    pub fn apply(&mut self) -> bool {
        if self.is_dirty() {
            self.committed = self.working.clone();
            true
        } else {
            false
        }
    }

    /// 取消：丢弃 draft
    pub fn cancel(&mut self) {
        self.working = self.committed.clone();
    }

    /// 恢复某项为默认值（按分类 key）
    pub fn reset_section(&mut self, section: &str) {
        let d = Settings::default();
        match section {
            "general" => self.working.general = d.general,
            "appearance" => self.working.appearance = d.appearance,
            "editor" => self.working.editor = d.editor,
            "markdown" => self.working.markdown = d.markdown,
            "files" => self.working.files = d.files,
            "hotkeys" => self.working.hotkeys = d.hotkeys,
            "advanced" => self.working.advanced = d.advanced,
            _ => {}
        }
    }

    /// 恢复全部默认
    pub fn reset_all(&mut self) {
        self.working = Settings::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_schema_version() {
        assert_eq!(Settings::default().schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn missing_fields_filled_from_default() {
        let json = r#"{"general":{"language":"zh-CN"}}"#;
        let s = merge_with_defaults(json);
        assert_eq!(s.general.language, "zh-CN");
        assert_eq!(s.general.autosave_interval_sec, 60);
        assert_eq!(s.appearance.font_size, 15);
    }

    #[test]
    fn schema_version_ignored_from_file() {
        let json = r#"{"schema_version":999,"advanced":{"mermaid_cache_limit":128}}"#;
        let s = merge_with_defaults(json);
        assert_eq!(s.schema_version, SCHEMA_VERSION);
        assert_eq!(s.advanced.mermaid_cache_limit, 128);
    }

    #[test]
    fn draft_isolation_ut_set_05() {
        let mut d = Draft::new(Settings::default());
        d.working.appearance.font_size = 24;
        assert!(d.is_dirty());
        assert_eq!(d.committed.appearance.font_size, 15, "draft must not pollute committed");
        d.cancel();
        assert!(!d.is_dirty());
        assert_eq!(d.working.appearance.font_size, 15);
    }

    #[test]
    fn draft_apply_commits() {
        let mut d = Draft::new(Settings::default());
        d.working.general.language = "ja".into();
        assert!(d.apply());
        assert!(!d.is_dirty());
        assert_eq!(d.committed.general.language, "ja");
    }

    #[test]
    fn reset_section_only_one() {
        let mut d = Draft::new(Settings::default());
        d.working.appearance.font_size = 30;
        d.working.editor.tab_width = 8;
        d.reset_section("appearance");
        assert_eq!(d.working.appearance.font_size, 15);
        assert_eq!(d.working.editor.tab_width, 8, "other section untouched");
    }

    #[test]
    fn export_import_roundtrip() {
        let mut s = Settings::default();
        s.markdown.mermaid_theme = "dark".into();
        let json = export_json(&s);
        let back = import_json(&json).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn import_rejects_non_object() {
        assert!(import_json("[1,2,3]").is_err());
        assert!(import_json("not json").is_err());
    }
}
