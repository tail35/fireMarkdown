//! 界面多语言：参考 OBS Studio 的 59 种界面语言。
//! 翻译范围仅限界面字符串，不翻译用户文档内容。
//! 采用轻量内嵌词典（无 rust-i18n 依赖，避免宏展开复杂度），
//! 缺失词条自动回退英文，与 PLAN.md §5.5 一致。

use std::sync::OnceLock;

/// 语种定义：code 与 OBS locale code 对齐
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language {
    pub code: &'static str,
    pub english: &'static str,
    pub native: &'static str,
    pub rtl: bool,
}

impl Language {
    pub const fn new(code: &'static str, english: &'static str, native: &'static str) -> Self {
        Self { code, english, native, rtl: false }
    }
    pub const fn rtl(mut self) -> Self {
        self.rtl = true;
        self
    }
}

/// OBS Studio 官方 59 种界面语言（与 PLAN.md §5.5.1 一一对应）
pub static LANGUAGES: &[Language] = &[
    Language::new("af", "Afrikaans", "Afrikaans"),
    Language::new("sq", "Albanian", "Shqip"),
    Language::new("ar", "Arabic (Saudi Arabia)", "العربية").rtl(),
    Language::new("az", "Azerbaijani", "Azərbaycanca"),
    Language::new("ba", "Bashkir", "Башҡортса"),
    Language::new("eu", "Basque", "Euskara"),
    Language::new("bn", "Bengali", "বাংলা"),
    Language::new("bg", "Bulgarian", "Български"),
    Language::new("ca", "Catalan", "Català"),
    Language::new("zh-CN", "Chinese (Simplified)", "简体中文"),
    Language::new("zh-TW", "Chinese (Traditional)", "繁體中文"),
    Language::new("hr", "Croatian", "Hrvatski"),
    Language::new("cs", "Czech", "Čeština"),
    Language::new("da", "Danish", "Dansk"),
    Language::new("nl", "Dutch (Netherlands)", "Nederlands"),
    Language::new("en-GB", "English (UK)", "English (UK)"),
    Language::new("en-US", "English (US)", "English (US)"),
    Language::new("et", "Estonian", "Eesti"),
    Language::new("fa", "Farsi", "فارسی").rtl(),
    Language::new("fil", "Filipino", "Filipino"),
    Language::new("fi", "Finnish", "Suomi"),
    Language::new("fr", "French", "Français"),
    Language::new("gd", "Gaelic (Scotland)", "Gàidhlig"),
    Language::new("gl", "Galician", "Galego"),
    Language::new("ka", "Georgian", "ქართული"),
    Language::new("de", "German", "Deutsch"),
    Language::new("el", "Greek", "Ελληνικά"),
    Language::new("he", "Hebrew", "עברית").rtl(),
    Language::new("hi", "Hindi", "हिन्दी"),
    Language::new("hu", "Hungarian", "Magyar"),
    Language::new("id", "Indonesian", "Indonesia"),
    Language::new("it", "Italian", "Italiano"),
    Language::new("ja", "Japanese", "日本語"),
    Language::new("ko", "Korean", "한국어"),
    Language::new("ku", "Kurdish", "Kurdî"),
    Language::new("lt", "Lithuanian", "Lietuvių"),
    Language::new("ms", "Malay", "Melayu"),
    Language::new("mn", "Mongolian", "Монгол"),
    Language::new("nb", "Norwegian (Bokmål)", "Norsk bokmål"),
    Language::new("nn", "Norwegian (Nynorsk)", "Norsk nynorsk"),
    Language::new("pl", "Polish", "Polski"),
    Language::new("pt-BR", "Portuguese (Brazil)", "Português (Brasil)"),
    Language::new("pt-PT", "Portuguese", "Português"),
    Language::new("pa", "Punjabi", "ਪੰਜਾਬੀ"),
    Language::new("ro", "Romanian", "Română"),
    Language::new("ru", "Russian", "Русский"),
    Language::new("sr-Cyrl", "Serbian (Cyrillic)", "Српски"),
    Language::new("sr-Latn", "Serbian (Latin)", "Srpski"),
    Language::new("sk", "Slovak", "Slovenčina"),
    Language::new("sl", "Slovene", "Slovenščina"),
    Language::new("es", "Spanish", "Español"),
    Language::new("sv", "Swedish", "Svenska"),
    Language::new("tl", "Tagalog", "Tagalog"),
    Language::new("ta", "Tamil", "தமிழ்"),
    Language::new("th", "Thai", "ไทย"),
    Language::new("tr", "Turkish", "Türkçe"),
    Language::new("uk", "Ukrainian", "Українська"),
    Language::new("ur", "Urdu", "اردو").rtl(),
    Language::new("vi", "Vietnamese", "Tiếng Việt"),
];

/// 当前界面语言（进程全局）
static CURRENT: OnceLock<std::sync::RwLock<&'static str>> = OnceLock::new();

fn current_code() -> &'static str {
    *CURRENT
        .get_or_init(|| std::sync::RwLock::new(detect_system_language()))
        .read()
        .unwrap()
}

pub fn set_language(code: &str) -> bool {
    if find(code).is_none() {
        return false;
    }
    let lang: &'static Language = find(code).unwrap();
    let lock = CURRENT.get_or_init(|| std::sync::RwLock::new("en-US"));
    if let Ok(mut g) = lock.write() {
        *g = lang.code;
        true
    } else {
        false
    }
}

pub fn current_language() -> &'static Language {
    find(current_code()).unwrap_or_else(|| find("en-US").unwrap())
}

pub fn find(code: &str) -> Option<&'static Language> {
    let c = code.replace('_', "-");
    let lower = c.to_ascii_lowercase();
    // 精确匹配（大小写不敏感）
    if let Some(l) = LANGUAGES.iter().find(|l| l.code.to_ascii_lowercase() == lower) {
        return Some(l);
    }
    // 前缀匹配：zh-CN -> zh, en-GB -> en
    let base = lower.split('-').next().unwrap_or("");
    LANGUAGES.iter().find(|l| {
        let lb = l.code.to_ascii_lowercase();
        lb == base || lb.starts_with(&format!("{base}-"))
    })
}

/// 探测 Windows 系统 UI 语言，匹配不到回退 English (US)
pub fn detect_system_language() -> &'static str {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::GetUserDefaultUILanguage;
        let lcid = unsafe { GetUserDefaultUILanguage() };
        let code = match lcid {
            0x0804 => "zh-CN",
            0x0404 | 0x0C04 | 0x1404 => "zh-TW",
            0x0411 => "ja",
            0x0412 => "ko",
            0x0407 => "de",
            0x040C => "fr",
            0x0C0A => "es",
            0x0410 => "it",
            0x0419 => "ru",
            0x0809 => "en-GB",
            0x0409 => "en-US",
            _ => "en-US",
        };
        return find(code).map(|l| l.code).unwrap_or("en-US");
    }
    #[allow(unreachable_code)]
    "en-US"
}

/// 词条表：key -> (zh-CN, en-US)。其它语言缺失时回退英文。
/// 只列界面高频字符串；完整 59 种可按同一模板增量补全（PLAN.md §5.5）。
const ENTRIES: &[(&str, &str, &str)] = &[
    // 菜单
    ("menu.file", "文件", "File"),
    ("menu.edit", "编辑", "Edit"),
    ("menu.view", "视图", "View"),
    ("menu.insert", "插入", "Insert"),
    ("menu.format", "格式", "Format"),
    ("menu.help", "帮助", "Help"),
    ("menu.new", "新建", "New"),
    ("menu.open", "打开…", "Open…"),
    ("menu.save", "保存", "Save"),
    ("menu.saveas", "另存为…", "Save As…"),
    ("menu.settings", "设置…", "Settings…"),
    ("menu.exit", "退出", "Exit"),
    ("menu.undo", "撤销", "Undo"),
    ("menu.redo", "重做", "Redo"),
    ("menu.cut", "剪切", "Cut"),
    ("menu.copy", "复制", "Copy"),
    ("menu.paste", "粘贴", "Paste"),
    ("menu.selectall", "全选", "Select All"),
    ("menu.theme", "主题", "Theme"),
    ("menu.language", "界面语言", "Language"),
    ("menu.light", "浅色", "Light"),
    ("menu.dark", "深色", "Dark"),
    ("menu.system", "跟随系统", "Follow system"),
    ("menu.about", "关于", "About"),
    // 工具栏
    ("toolbar.bold", "粗体", "Bold"),
    ("toolbar.italic", "斜体", "Italic"),
    ("toolbar.strike", "删除线", "Strikethrough"),
    ("toolbar.code", "行内代码", "Inline code"),
    ("toolbar.link", "链接", "Link"),
    ("toolbar.heading", "标题", "Heading"),
    ("toolbar.source", "源码模式", "Source mode"),
    ("toolbar.wysiwyg", "所见即所得", "WYSIWYG"),
    ("toolbar.settings", "设置", "Settings"),
    ("toolbar.language", "界面语言", "Language"),
    // 状态栏
    ("status.words", "字", "words"),
    ("status.chars", "字符", "chars"),
    ("status.saved", "已保存", "Saved"),
    ("status.unsaved", "未保存", "Unsaved"),
    ("status.lncol", "行 {0}, 列 {1}", "Ln {0}, Col {1}"),
    // 标签右键菜单（PLAN.md §5.7）
    ("tab.copyFullPath", "复制完整路径", "Copy Full Path"),
    ("tab.copyName", "复制文件名", "Copy Name"),
    ("tab.unsaved", "（未保存）", "(unsaved)"),
    // 设置对话框
    ("settings.title", "设置", "Settings"),
    ("settings.general", "常规", "General"),
    ("settings.appearance", "外观", "Appearance"),
    ("settings.editor", "编辑器", "Editor"),
    ("settings.markdown", "Markdown 与渲染", "Markdown & Rendering"),
    ("settings.files", "文件与导出", "Files & Export"),
    ("settings.hotkeys", "快捷键", "Hotkeys"),
    ("settings.advanced", "高级", "Advanced"),
    ("settings.about", "关于", "About"),
    ("settings.ok", "确定", "OK"),
    ("settings.cancel", "取消", "Cancel"),
    ("settings.apply", "应用", "Apply"),
    ("settings.restart", "重启后生效", "Takes effect after restart"),
    ("settings.search", "搜索设置", "Search settings"),
    // 提示
    ("toast.copied", "已复制到剪贴板", "Copied to clipboard"),
    ("toast.saved", "文件已保存", "File saved"),
    ("error.open", "无法打开文件", "Cannot open file"),
    ("error.save", "无法保存文件", "Cannot save file"),
];

/// 取词条：当前语言 -> 中文（仅 zh 系）-> 英文
pub fn t(key: &str) -> &'static str {
    let code = current_code();
    let zh = code.to_ascii_lowercase().starts_with("zh");
    for (k, cn, en) in ENTRIES {
        if *k == key {
            if zh {
                return cn;
            }
            // 主流语种若将来补全词条，可在此扩展；当前统一回退英文
            return en;
        }
    }
    // 未知 key 返回空串（保持 &'static str，避免生命周期问题）
    ""
}

/// 带参数替换：t_args("status.lncol", &["1", "2"])
pub fn t_args(key: &str, args: &[&str]) -> String {
    let mut s = t(key).to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_count_is_59() {
        assert_eq!(LANGUAGES.len(), 59);
    }

    #[test]
    fn rtl_languages_marked() {
        let rtl: Vec<_> = LANGUAGES.iter().filter(|l| l.rtl).map(|l| l.code).collect();
        assert_eq!(rtl, vec!["ar", "fa", "he", "ur"]);
    }

    #[test]
    fn find_language_by_code() {
        assert_eq!(find("zh_CN").unwrap().code, "zh-CN");
        assert_eq!(find("en-US").unwrap().code, "en-US");
        assert_eq!(find("pt_BR").unwrap().code, "pt-BR");
        assert!(find("xx-YY").is_none());
    }

    // 注意：语言是进程全局状态。以下三个断言合并到一个测试中顺序执行，
    // 避免 cargo test 并行运行时互相干扰（全局状态测试须串行）。
    #[test]
    fn language_switching_and_strings() {
        let old = current_code();

        // 中文界面
        set_language("zh-CN");
        assert_eq!(t("menu.file"), "文件");
        assert_eq!(t("tab.copyFullPath"), "复制完整路径");

        // 非中文语种回退英文
        set_language("ja");
        assert_eq!(t("menu.file"), "File");

        // 参数替换
        set_language("en-US");
        assert_eq!(t_args("status.lncol", &["3", "7"]), "Ln 3, Col 7");

        set_language(old);
    }
}
