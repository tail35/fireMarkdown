//! FireMarkdown（烈火Markdown）
//! 所见即所得 Markdown 编辑器 —— WYSIWYG 内核 + 原生 GPUI UI。

// Windows GUI 应用：走 windows 子系统，避免启动 conhost 控制台黑框
#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(unused_imports)]
#![allow(dead_code)]

mod document;
mod i18n;
mod mermaid;
mod outline;
mod settings;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable, IconName, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{
    actions, div, point, px, size, Bounds, ClipboardItem, Context, Entity, Focusable,
    IntoElement, KeyBinding, ParentElement, PathPromptOptions, Render, Rgba, SharedString,
    Styled, TitlebarOptions, Window, WindowBounds, WindowControlArea, WindowOptions,
};

use markdown_editor::{
    BlockEditor, BlockEditorState, BlockKind, EditorCommand, MarkKind,
};

use std::path::PathBuf;

use document::DocMeta;
use i18n::t;
use outline::OutlineItem;
use settings::Settings;

actions!(
    firemarkdown,
    [
        New, Open, Save, SaveAs, Quit,
        ToggleBold, ToggleItalic, ToggleStrike, ToggleCode,
        Heading1, Heading2, Heading3, HeadingPlain,
        ToggleTask, ToggleQuote, InsertTable, InsertCodeBlock, InsertRule,
        ToggleTheme, ShowSettings, ShowLanguage, ShowAbout, ToolSourceMode,
        CopyFullPath, CopyName, Dismiss,
    ]
);

struct Tab {
    meta: DocMeta,
    editor: Entity<BlockEditorState>,
    source: Entity<TextareaState>,
    outline: Vec<OutlineItem>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    File,
    Edit,
    View,
    Insert,
    Format,
    Help,
}

struct AppView {
    tabs: Vec<Tab>,
    active: usize,
    open_menu: Option<MenuKind>,
    ham_open: bool,
    side_tab_project: bool,
    ctx_menu: Option<(usize, f32, f32)>,
    show_settings: bool,
    show_language: bool,
    show_about: bool,
    source_mode: bool,
    dark: bool,
    settings_page: usize,
    settings: Settings,
    status: SharedString,
    settings_draft: settings::Draft,
    focused: gpui_kit::FocusHandle,
}

impl Focusable for AppView {
    fn focus_handle(&self, _: &gpui_kit::App) -> gpui_kit::FocusHandle {
        self.focused.clone()
    }
}

impl AppView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = settings::load();
        let dark = saved.appearance.theme == "dark";
        let welcome = "# 欢迎使用烈火Markdown\n\n这是一个**所见即所得**的 Markdown 编辑器。直接在下方输入即可编辑，无需可见的 `#` 或 `**` 符号。\n\n## 试试这些\n\n- 输入 `# ` 变成标题\n- 输入 `- ` 变成列表\n- 输入 `[] ` 变成任务项\n\n### Mermaid 图\n\n```mermaid\ngraph TD\n  A[开始] --> B[编辑]\n  B --> C[保存]\n```\n\n祝使用愉快！\n";
        let first = Self::make_tab(welcome, None, window, cx);
        Self {
            tabs: vec![first],
            active: 0,
            open_menu: None,
            ham_open: false,
            side_tab_project: true,
            ctx_menu: None,
            show_settings: false,
            show_language: false,
            show_about: false,
            source_mode: false,
            dark,
            settings_page: 0,
            status: t("status.saved").into(),
            settings_draft: settings::Draft::new(saved.clone()),
            settings: saved,
            focused: cx.focus_handle(),
        }
    }

    fn make_tab(text: &str, path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Tab {
        let outline = outline::parse_outline(text);
        let meta = match path {
            Some(p) => DocMeta::from_path(p),
            None => DocMeta::unsaved("未命名.md"),
        };
        let editor = cx.new(|ecx| {
            // 默认已启用 Markdown 输入规则（# / - / 1. 等）
            BlockEditorState::new(window, ecx).with_source(text)
        });
        let source = cx.new(|ecx| {
            let mut state = TextareaState::new(window, ecx);
            state.set_value(text.to_string(), window, ecx);
            state
        });
        Tab { meta, editor, source, outline }
    }

    fn active_tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn active_editor(&self) -> Entity<BlockEditorState> {
        self.active_tab().editor.clone()
    }

    fn cmd(&mut self, command: EditorCommand, cx: &mut Context<Self>) {
        let editor = self.active_editor();
        editor.update(cx, |state, ecx| {
            let _ = state.run(command, ecx);
        });
        self.refresh_active(cx);
    }

    fn refresh_active(&mut self, cx: &mut Context<Self>) {
        let editor = self.active_editor();
        let src = editor.read(cx).source();
        self.tabs[self.active].outline = outline::parse_outline(&src);
        self.tabs[self.active].meta.dirty = true;
        self.status = t("status.unsaved").into();
        cx.notify();
    }

    /// 切换到源码模式：把 WYSIWYG 内容同步到 textarea
    fn enter_source_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let md = self.active_editor().read(cx).source();
        let source = self.active_tab().source.clone();
        source.update(cx, |state, ecx| state.set_value(md, window, ecx));
        self.source_mode = true;
        self.status = t("toolbar.source").into();
        cx.notify();
    }

    /// 切回 WYSIWYG：把 textarea 的源码写回内核
    fn exit_source_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let md = self.active_tab().source.read(cx).value().to_string();
        let editor = self.active_editor();
        editor.update(cx, |state, ecx| {
            let _ = state.set_source(&md, ecx);
        });
        self.tabs[self.active].outline = outline::parse_outline(&md);
        self.tabs[self.active].meta.dirty = true;
        self.source_mode = false;
        self.status = t("toolbar.wysiwyg").into();
        cx.notify();
    }

    /// 源码模式下保存：先从 textarea 取内容
    fn current_markdown(&self, cx: &Context<Self>) -> String {
        if self.source_mode {
            self.active_tab().source.read(cx).value().to_string()
        } else {
            self.active_editor().read(cx).source()
        }
    }

    fn open_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match document::io::read_file(&path) {
            Ok(decoded) => {
                let tab = Self::make_tab(&decoded.text, Some(path.clone()), window, cx);
                self.tabs.push(tab);
                self.active = self.tabs.len() - 1;
                self.status = format!("{} — {}", t("status.saved"), document::io::file_name(&path)).into();
                cx.notify();
            }
            Err(e) => {
                self.status = format!("{}: {}", t("error.open"), e).into();
                cx.notify();
            }
        }
    }

    /// 打开系统「打开文件」对话框，选择后加载（支持多选，逐个开标签）
    fn open_file_dialog(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("打开 Markdown 文件".into()),
        });
        cx.spawn(async move |this, cx| {
            // receiver.await: 外层是 oneshot RecvError，内层是平台 Result<Option<..>>
            match receiver.await {
                Ok(Ok(Some(paths))) => {
                    for path in paths {
                        let decoded = document::io::read_file(&path);
                        this.update_in(cx, |view, window, cx| {
                            match decoded {
                                Ok(d) => view.open_file(path, window, cx),
                                Err(e) => {
                                    view.status = format!("{}: {}", t("error.open"), e).into();
                                    cx.notify();
                                }
                            }
                        }).ok();
                    }
                }
                Ok(Ok(None)) => {} // 用户取消
                Ok(Err(e)) => {
                    this.update(cx, |view, cx| {
                        view.status = format!("{}: {}", t("error.open"), e).into();
                        cx.notify();
                    }).ok();
                }
                Err(_) => {} // 接收端取消（应用退出）
            }
        }).detach();
    }

    /// 打开系统「保存为」对话框
    fn save_as_dialog(&mut self, cx: &mut Context<Self>) {
        let dir = self.active_tab().meta.path.clone()
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let suggested = self.active_tab().meta.name.clone();
        let receiver = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn(async move |this, cx| {
            match receiver.await {
                Ok(Ok(Some(path))) => {
                    this.update(cx, |view, cx| {
                        view.save_as(path, cx);
                    }).ok();
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => {
                    this.update(cx, |view, cx| {
                        view.status = format!("{}: {}", t("error.save"), e).into();
                        cx.notify();
                    }).ok();
                }
                Err(_) => {} // 接收端取消（应用退出）
            }
        }).detach();
    }

    fn save_active(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.active_tab().meta.path.clone() else {
            // 未保存过：转「另存为」
            self.save_as_dialog(cx);
            return;
        };
        let src = self.current_markdown(cx);
        let enc = match self.settings.files.encoding.as_str() {
            "gbk" => document::io::Encoding::Gbk,
            "utf8bom" => document::io::Encoding::Utf8Bom,
            _ => document::io::Encoding::Utf8,
        };
        match document::io::atomic_write(&path, &src, enc) {
            Ok(()) => {
                self.tabs[self.active].meta.dirty = false;
                self.status = t("toast.saved").into();
            }
            Err(e) => self.status = format!("{}: {}", t("error.save"), e).into(),
        }
        cx.notify();
    }

    /// 另存为指定路径（对话框回调调用）
    fn save_as(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let src = self.current_markdown(cx);
        let enc = match self.settings.files.encoding.as_str() {
            "gbk" => document::io::Encoding::Gbk,
            "utf8bom" => document::io::Encoding::Utf8Bom,
            _ => document::io::Encoding::Utf8,
        };
        if let Err(e) = document::io::atomic_write(&path, &src, enc) {
            self.status = format!("{}: {}", t("error.save"), e).into();
            cx.notify();
            return;
        }
        self.tabs[self.active].meta = DocMeta::from_path(path);
        self.status = t("toast.saved").into();
        cx.notify();
    }

    fn copy_text(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status = t("toast.copied").into();
        cx.notify();
    }

    fn copy_full_path(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.active_tab().meta.full_path() {
            self.copy_text(p, cx);
        }
    }

    fn copy_name(&mut self, cx: &mut Context<Self>) {
        let name = self.active_tab().meta.name.clone();
        self.copy_text(name, cx);
    }

    /// 标签 × 直接关闭，不弹保存确认
    fn close_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.tabs.len() == 1 {
            self.status = "至少保留一个标签".into();
            cx.notify();
            return;
        }
        self.tabs.remove(idx);
        self.active = closed_active_index(self.active, idx, self.tabs.len());
        cx.notify();
    }
}

/// 当前活动标签的复制信息：供全局 action listener 读取（右键菜单 action 从此分发）
#[derive(Clone, Debug)]
struct ActiveDocInfo {
    name: String,
    path: Option<String>,
}
impl gpui_kit::Global for ActiveDocInfo {}

/// 关闭标签后新的活动索引（纯函数，便于单测）
fn closed_active_index(active: usize, removed: usize, remaining: usize) -> usize {
    if active >= remaining {
        remaining.saturating_sub(1)
    } else if removed < active {
        active - 1
    } else {
        active
    }
}

/// 项目文件树数据：当前工作目录下一层目录与 .md 文件
fn project_entries() -> Vec<(String, Option<PathBuf>, u32)> {
    project_entries_in(&std::env::current_dir().unwrap_or_default())
}

/// 可测版本：指定根目录下的文件树
fn project_entries_in(root: &std::path::Path) -> Vec<(String, Option<PathBuf>, u32)> {
    let root_name = root.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut out = vec![(format!("{}/", root_name), None, 0u32)];
    if let Ok(rd) = std::fs::read_dir(root) {
        let mut dirs = Vec::new();
        let mut files = Vec::new();
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || matches!(name.as_str(), "target" | "tmp") {
                continue;
            }
            if path.is_dir() {
                dirs.push((format!("{}/", name), None, 1u32));
            } else if path.extension().map(|x| x == "md").unwrap_or(false) {
                files.push((name, Some(path), 1u32));
            }
        }
        dirs.sort_by(|a, b| a.0.cmp(&b.0));
        files.sort_by(|a, b| a.0.cmp(&b.0));
        out.extend(dirs);
        out.extend(files);
    }
    out
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active_editor = self.active_editor();
        // 右键菜单的 action 走全局分发，这里同步当前标签数据
        cx.set_global(ActiveDocInfo {
            name: self.active_tab().meta.name.clone(),
            path: self.active_tab().meta.full_path(),
        });
        let bg = if self.dark { gpui_kit::rgb(0x1e1e1e) } else { gpui_kit::rgb(0xffffff) };
        let fg = if self.dark { gpui_kit::rgb(0xd4d4d4) } else { gpui_kit::rgb(0x24292f) };
        let border = if self.dark { gpui_kit::rgb(0x333333) } else { gpui_kit::rgb(0xe1e4e8) };

        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(bg)
            .text_color(fg)
            .on_action(cx.listener(|view: &mut Self, _: &Save, _, cx| view.save_active(cx)))
            .on_action(cx.listener(|view: &mut Self, _: &Open, _, cx| view.open_file_dialog(cx)))
            .on_action(cx.listener(|view: &mut Self, _: &SaveAs, _, cx| view.save_as_dialog(cx)))
            .on_action(cx.listener(|view: &mut Self, _: &New, window, cx| {
                let tab = AppView::make_tab("", None, window, cx);
                view.tabs.push(tab);
                view.active = view.tabs.len() - 1;
                cx.notify();
            }))
            .on_action(cx.listener(|view: &mut Self, _: &ShowSettings, _, cx| {
                view.show_settings = true; cx.notify();
            }))
            .on_action(cx.listener(|view: &mut Self, _: &ShowLanguage, _, cx| {
                view.show_language = true; cx.notify();
            }))
            .on_action(cx.listener(|view: &mut Self, _: &ShowAbout, _, cx| {
                view.show_about = true; cx.notify();
            }))
            .on_action(cx.listener(|view: &mut Self, _: &ToggleTheme, _, cx| {
                view.dark = !view.dark;
                view.settings.appearance.theme = if view.dark { "dark" } else { "light" }.into();
                let _ = settings::save(&view.settings);
                cx.notify();
            }))
            .on_action(cx.listener(|view: &mut Self, _: &ToolSourceMode, window, cx| {
                if view.source_mode { view.exit_source_mode(window, cx); }
                else { view.enter_source_mode(window, cx); }
            }))
            .on_action(cx.listener(|view: &mut Self, _: &Dismiss, _, cx| {
                // Esc 关闭所有浮层（与 ui.html 的 keydown 行为一致）
                view.ham_open = false;
                view.open_menu = None;
                view.show_settings = false;
                view.show_language = false;
                view.show_about = false;
                view.ctx_menu = None;
                cx.notify();
            }))
            .child(self.render_title_bar(cx))
            .child(
                // 顶栏下即为左右布局：左侧面板与右侧文档编辑框架并排同高
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx, border))
                    .child(self.render_editor_frame(cx, border, &active_editor, bg)),
            )
            .child(self.render_status(cx))
            .when(self.show_settings, |this| this.child(self.overlay_backdrop("settings", cx)))
            .when(self.show_language, |this| this.child(self.overlay_backdrop("language", cx)))
            .when(self.show_about, |this| this.child(self.overlay_backdrop("about", cx)))
            .when(self.show_settings, |this| this.child(self.render_settings(cx)))
            .when(self.show_language, |this| this.child(self.render_language(cx)))
            .when(self.show_about, |this| this.child(self.render_about(cx)))
            // 菜单打开时：透明遮罩接住外部点击，菜单浮层最后绘制在最上层
            .when(self.ham_open, |this| this.child(
                div()
                    .id("menu-backdrop")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.ham_open = false;
                        view.open_menu = None;
                        cx.notify();
                    })),
            ))
            .when(self.ham_open, |this| this.child(self.render_hamburger_menu(cx)))
            .when(self.ctx_menu.is_some(), |this| this.child(
                div()
                    .id("ctx-backdrop")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.ctx_menu = None;
                        cx.notify();
                    })),
            ))
            .when_some(self.ctx_menu, |this, m| this.child(self.render_tab_context_menu(m, cx)))
    }
}

impl AppView {
    /// 第 1 层：自绘标题栏（无系统标题栏），中间完全留白做拖动区
    fn render_title_bar(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .flex()
            .items_center()
            .h(px(38.))
            .flex_shrink_0()
            .bg(if self.dark { gpui_kit::rgb(0x323233) } else { gpui_kit::rgb(0xf3f4f6) })
            .border_b_1()
            .border_color(if self.dark { gpui_kit::rgb(0x404040) } else { gpui_kit::rgb(0xe5e7eb) })
            .child(
                Button::new("hamburger")
                    .icon(IconName::Menu)
                    .xsmall()
                    .ghost()
                    .tooltip("点击打开菜单")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.ham_open = !view.ham_open;
                        if !view.ham_open { view.open_menu = None; }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(|_, _, window, _| {
                        window.start_window_move();
                    })),
            )
            .child(self.win_button("win-min", IconName::Minus, WindowControlArea::Min, cx))
            .child(self.win_button("win-max", IconName::Maximize, WindowControlArea::Max, cx))
            .child(self.win_button("win-close", IconName::Close, WindowControlArea::Close, cx))
            .into_any()
    }

    /// 窗口控制按钮：声明平台原生命中区，点击时也主动调窗口 API
    fn win_button(&self, id: &str, icon: IconName, area: WindowControlArea, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .window_control_area(area)
            .child(
                Button::new(id.to_string())
                    .icon(icon)
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(move |_, _, window, cx| {
                        match area {
                            WindowControlArea::Min => window.minimize_window(),
                            WindowControlArea::Max => window.zoom_window(),
                            WindowControlArea::Close => window.remove_window(),
                            WindowControlArea::Drag => {}
                        }
                        cx.notify();
                    })),
            )
            .into_any()
    }

    /// 汉堡菜单：一级 6 组；悬停只给提示，必须点击才展开二级子菜单
    fn render_hamburger_menu(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let groups: &[(MenuKind, &str)] = &[
            (MenuKind::File, "File"), (MenuKind::Edit, "Edit"),
            (MenuKind::View, "View"), (MenuKind::Insert, "Insert"),
            (MenuKind::Format, "Format"), (MenuKind::Help, "Help"),
        ];
        div()
            .absolute()
            .top(px(38.))
            .left(px(0.))
            .w(px(176.))
            .bg(if self.dark { gpui_kit::rgb(0x2b2b2b) } else { gpui_kit::rgb(0xffffff) })
            .border_1()
            .border_color(if self.dark { gpui_kit::rgb(0x454545) } else { gpui_kit::rgb(0xd0d7de) })
            .rounded_md()
            .shadow_lg()
            .p_1()
            .children(groups.iter().map(|(kind, label)| {
                let k = *kind;
                let active = self.open_menu == Some(k);
                Button::new(format!("ham-{label}"))
                    .label(*label)
                    .xsmall()
                    .ghost()
                    .tooltip("点击打开菜单")
                    .when(active, |b| b.primary())
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.open_menu = if view.open_menu == Some(k) { None } else { Some(k) };
                        cx.notify();
                    }))
            }))
            .when_some(self.open_menu, |this, kind| this.child(self.render_submenu(kind, cx)))
            .into_any()
    }

    fn render_submenu(&self, kind: MenuKind, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let items: Vec<(String, String)> = match kind {
            MenuKind::File => vec![
                ("新建".into(), "Ctrl+N".into()), ("打开…".into(), "Ctrl+O".into()), ("保存".into(), "Ctrl+S".into()),
                ("另存为…".into(), "Ctrl+Shift+S".into()), ("—".into(), "".into()), ("设置…".into(), "Ctrl+,".into()), ("退出".into(), "Alt+F4".into()),
            ],
            MenuKind::Edit => vec![
                ("撤销".into(), "Ctrl+Z".into()), ("重做".into(), "Ctrl+Y".into()), ("—".into(), "".into()),
                ("复制完整路径".into(), "".into()), ("复制文件名".into(), "".into()),
            ],
            MenuKind::View => vec![
                ("浅色/深色主题".into(), "".into()), ("界面语言…".into(), "".into()), ("—".into(), "".into()), ("源码模式".into(), "Ctrl+/".into()),
            ],
            MenuKind::Insert => vec![
                ("表格".into(), "".into()), ("代码块".into(), "".into()), ("分割线".into(), "".into()), ("任务项".into(), "".into()),
            ],
            MenuKind::Format => vec![
                ("粗体".into(), "Ctrl+B".into()), ("斜体".into(), "Ctrl+I".into()), ("删除线".into(), "".into()),
                ("行内代码".into(), "Ctrl+E".into()), ("标题 1/2/3".into(), "Ctrl+Alt+1/2/3".into()),
            ],
            MenuKind::Help => vec![("快捷键速查".into(), "F1".into()), ("关于烈火Markdown".into(), "".into())],
        };
        div()
            .absolute()
            .top(px(0.))
            .left(px(176.))
            .w(px(250.))
            .bg(if self.dark { gpui_kit::rgb(0x2b2b2b) } else { gpui_kit::rgb(0xffffff) })
            .border_1()
            .border_color(if self.dark { gpui_kit::rgb(0x454545) } else { gpui_kit::rgb(0xd0d7de) })
            .rounded_md()
            .shadow_lg()
            .p_1()
            .children(items.into_iter().map(|(label, key)| {
                let label_s = label.clone();
                let enabled = !label.starts_with("—")
                    && !((label == "复制完整路径" || label == "复制文件名") && !self.active_tab().meta.can_copy_path());
                if label.starts_with("—") {
                    return div().h(px(1.)).my_1().bg(if self.dark { gpui_kit::rgb(0x454545) } else { gpui_kit::rgb(0xe1e4e8) }).into_any();
                }
                Button::new(format!("mi-{label}"))
                    .label(format!("{label}    {key}"))
                    .xsmall()
                    .ghost()
                    .disabled(!enabled)
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.open_menu = None;
                        view.ham_open = false;
                        match label_s.as_str() {
                            "新建" => {
                                let tab = AppView::make_tab("", None, window, cx);
                                view.tabs.push(tab);
                                view.active = view.tabs.len() - 1;
                            }
                            "打开…" => view.open_file_dialog(cx),
                            "保存" => view.save_active(cx),
                            "另存为…" => view.save_as_dialog(cx),
                            "设置…" => view.show_settings = true,
                            "界面语言…" => view.show_language = true,
                            "关于烈火Markdown" => view.show_about = true,
                            "复制完整路径" => view.copy_full_path(cx),
                            "复制文件名" => view.copy_name(cx),
                            "浅色/深色主题" => {
                                view.dark = !view.dark;
                                view.settings.appearance.theme = if view.dark { "dark" } else { "light" }.into();
                                let _ = settings::save(&view.settings);
                            }
                            "源码模式" => {
                                if view.source_mode { view.exit_source_mode(window, cx); }
                                else { view.enter_source_mode(window, cx); }
                            }
                            _ => {}
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            }))
            .into_any_element()
    }

    /// 弹层遮罩层：点击遮罩关闭对应弹层（与 ui.html 一致）
    fn overlay_backdrop(&self, kind: &'static str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .id(format!("backdrop-{kind}"))
            .absolute()
            .inset_0()
            .bg(gpui_kit::rgb(0x000000).alpha(0.4))
            .on_click(cx.listener(move |view, _, _, cx| {
                match kind {
                    "settings" => view.show_settings = false,
                    "language" => view.show_language = false,
                    "about" => view.show_about = false,
                    _ => {}
                }
                cx.notify();
            }))
            .into_any()
    }

    /// 右侧文档编辑框架：文件标签栏 / 工具栏 / 编辑画布都在框架内部
    fn render_editor_frame(
        &self,
        cx: &mut Context<Self>,
        border: Rgba,
        active_editor: &Entity<BlockEditorState>,
        bg: Rgba,
    ) -> gpui_kit::AnyElement {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(bg)
            .child(self.render_tab_bar(cx, border))
            .child(self.render_toolbar(cx, border))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(!self.source_mode, |this| {
                        this.child(BlockEditor::new(active_editor).min_h_full().p_6())
                    })
                    .when(self.source_mode, |this| {
                        let source = self.active_tab().source.clone();
                        this.child(
                            div()
                                .size_full()
                                .p_6()
                                .font_family("Consolas")
                                .child(Textarea::new(&source).size_full().h_full()),
                        )
                    }),
            )
            .into_any()
    }

    fn render_tab_bar(&self, cx: &mut Context<Self>, border: Rgba) -> gpui_kit::AnyElement {
        div()
            .flex()
            .items_center()
            .h(px(32.))
            .flex_shrink_0()
            .bg(if self.dark { gpui_kit::rgb(0x252526) } else { gpui_kit::rgb(0xf6f8fa) })
            .border_b_1()
            .border_color(border)
            .children(self.tabs.iter().enumerate().map(|(i, tab)| {
                let active = i == self.active;
                let name = tab.meta.name.clone();
                let idx = i;
                let dirty = tab.meta.dirty;
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .child(
                        Button::new(format!("tab-{i}"))
                            .label(format!("{}{}", if dirty { "● " } else { "" }, name))
                            .xsmall()
                            .when(active, |b| b.primary())
                            .when(!active, |b| b.ghost())
                            .on_mouse_down(gpui_kit::MouseButton::Right, cx.listener(move |view, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                view.active = idx;
                                view.ham_open = false;
                                view.open_menu = None;
                                view.ctx_menu = Some((idx, ev.position.x.as_f32(), ev.position.y.as_f32()));
                                cx.notify();
                            }))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.active = idx;
                                view.ham_open = false;
                                view.open_menu = None;
                                cx.notify();
                            }))
                    )
                    .child(
                        div()
                            .id(format!("tab-close-{i}"))
                            .w(px(20.))
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .child("×")
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.close_tab(idx, cx);
                            })),
                    )
            }))
            .child(
                Button::new("tab-add")
                    .icon(IconName::Plus)
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|view, _, window, cx| {
                        let tab = AppView::make_tab("", None, window, cx);
                        view.tabs.push(tab);
                        view.active = view.tabs.len() - 1;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(self.render_view_tabs(cx))
            .into_any()
    }

    /// 标签右键菜单：只放两项，无路径标签置灰（PLAN.md §5.7）
    fn render_tab_context_menu(&self, (idx, x, y): (usize, f32, f32), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(tab) = self.tabs.get(idx) else { return div().into_any() };
        let can_copy = tab.meta.can_copy_path();
        let name = tab.meta.name.clone();
        let path = tab.meta.full_path();
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(180.))
            .bg(if self.dark { gpui_kit::rgb(0x2b2b2b) } else { gpui_kit::rgb(0xffffff) })
            .border_1()
            .border_color(if self.dark { gpui_kit::rgb(0x454545) } else { gpui_kit::rgb(0xd0d7de) })
            .rounded_md()
            .shadow_lg()
            .p_1()
            .child(
                Button::new("ctx-fullpath")
                    .label("复制完整路径")
                    .xsmall()
                    .ghost()
                    .disabled(!can_copy)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if let Some(ref p) = path { view.copy_text(p.clone(), cx); }
                        view.ctx_menu = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("ctx-name")
                    .label("复制文件名")
                    .xsmall()
                    .ghost()
                    .disabled(!can_copy)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.copy_text(name.clone(), cx);
                        view.ctx_menu = None;
                        cx.notify();
                    })),
            )
            .into_any()
    }

    /// 编辑框视图标签：位于标签栏右端，与文件标签（多文档）不同层次
    fn render_view_tabs(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .child(
                Button::new("view-wysiwyg")
                    .label("所见即所得")
                    .xsmall()
                    .when(!self.source_mode, |b| b.primary())
                    .when(self.source_mode, |b| b.ghost())
                    .on_click(cx.listener(|view, _, window, cx| {
                        if view.source_mode { view.exit_source_mode(window, cx); }
                        cx.notify();
                    })),
            )
            .child(
                Button::new("view-source")
                    .label("源码")
                    .xsmall()
                    .when(self.source_mode, |b| b.primary())
                    .when(!self.source_mode, |b| b.ghost())
                    .on_click(cx.listener(|view, _, window, cx| {
                        if !view.source_mode { view.enter_source_mode(window, cx); }
                        cx.notify();
                    })),
            )
            .into_any()
    }

    fn render_toolbar(&self, cx: &mut Context<Self>, border: Rgba) -> gpui_kit::AnyElement {
        let btn = |id: String, label: &str, command: EditorCommand, cx: &mut Context<Self>| {
            let c = command.clone();
            Button::new(id)
                .label(label)
                .xsmall()
                .ghost()
                .on_click(cx.listener(move |view, _, _, cx| view.cmd(c.clone(), cx)))
        };
        div()
            .flex()
            .items_center()
            .h(px(36.))
            .px_3()
            .gap_1()
            .border_b_1()
            .border_color(border)
            .child(btn("tb-bold".to_string(), "B", EditorCommand::ToggleMark(MarkKind::Bold), cx))
            .child(btn("tb-italic".to_string(), "I", EditorCommand::ToggleMark(MarkKind::Italic), cx))
            .child(btn("tb-strike".to_string(), "S", EditorCommand::ToggleMark(MarkKind::Strikethrough), cx))
            .child(btn("tb-code".to_string(), "</>", EditorCommand::ToggleMark(MarkKind::Code), cx))
            .child(div().w(px(8.)))
            .child(btn("tb-h1".to_string(), "H1", EditorCommand::SetBlockKind(BlockKind::Heading { level: 1 }), cx))
            .child(btn("tb-h2".to_string(), "H2", EditorCommand::SetBlockKind(BlockKind::Heading { level: 2 }), cx))
            .child(btn("tb-h3".to_string(), "H3", EditorCommand::SetBlockKind(BlockKind::Heading { level: 3 }), cx))
            .child(btn("tb-p".to_string(), "¶", EditorCommand::SetBlockKind(BlockKind::Paragraph), cx))
            .child(div().w(px(8.)))
            .child(btn("tb-task".to_string(), "☑", EditorCommand::ToggleTask, cx))
            .child(btn("tb-quote".to_string(), "❝", EditorCommand::ToggleBlockquote, cx))
            .child(btn("tb-table".to_string(), "▦", EditorCommand::InsertTable { rows: 3, cols: 3 }, cx))
            .child(btn("tb-codeblock".to_string(), "{ }", EditorCommand::InsertBlock(BlockKind::CodeBlock), cx))
            .child(btn("tb-rule".to_string(), "―", EditorCommand::InsertBlock(BlockKind::HorizontalRule), cx))
            .child(div().flex_1())
            .child(
                Button::new("tb-theme")
                    .icon(if self.dark { IconName::Sun } else { IconName::Moon })
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.dark = !view.dark;
                        view.settings.appearance.theme = if view.dark { "dark" } else { "light" }.into();
                        let _ = settings::save(&view.settings);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("tb-lang")
                    .icon(IconName::Globe)
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|view, _, _, cx| { view.show_language = true; cx.notify(); })),
            )
            .child(
                Button::new("tb-settings")
                    .icon(IconName::Settings)
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|view, _, _, cx| { view.show_settings = true; cx.notify(); })),
            )
            .into_any()
    }

    /// 左侧面板：Project / Outline 双 tab 共用一列
    fn render_sidebar(&self, cx: &mut Context<Self>, border: Rgba) -> gpui_kit::AnyElement {
        div()
            .w(px(210.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(if self.dark { gpui_kit::rgb(0x252526) } else { gpui_kit::rgb(0xf6f8fa) })
            .border_r_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .h(px(32.))
                    .border_b_1()
                    .border_color(border)
                    .child(
                        Button::new("side-project")
                            .label("Project")
                            .xsmall()
                            .when(self.side_tab_project, |b| b.primary())
                            .when(!self.side_tab_project, |b| b.ghost())
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.side_tab_project = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("side-outline")
                            .label("Outline")
                            .xsmall()
                            .when(!self.side_tab_project, |b| b.primary())
                            .when(self.side_tab_project, |b| b.ghost())
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.side_tab_project = false;
                                cx.notify();
                            })),
                    ),
            )
            .when(self.side_tab_project, |this| this.child(self.render_project_tree(cx)))
            .when(!self.side_tab_project, |this| this.child(self.render_outline_list()))
            .into_any()
    }

    /// Project 页：项目文件树，点击 .md 打开标签
    fn render_project_tree(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .p_2()
            .children(project_entries().into_iter().enumerate().map(|(i, (label, path, depth))| {
                let p = path.clone();
                div()
                    .id(format!("ptree-{i}"))
                    .pl(px(depth as f32 * 14.0))
                    .py_1()
                    .text_xs()
                    .child(label)
                    .when(p.is_some(), |this| {
                        this.on_click(cx.listener(move |view, _, window, cx| {
                            if let Some(ref path) = p {
                                view.open_file(path.clone(), window, cx);
                            }
                        }))
                    })
            }))
            .into_any()
    }

    /// Outline 页：标题大纲
    fn render_outline_list(&self) -> gpui_kit::AnyElement {
        let items = self.active_tab().outline.clone();
        div()
            .flex_1()
            .min_h_0()
            .p_3()
            .children(items.into_iter().map(|item| {
                let indent = (item.level.saturating_sub(1) as f32) * 12.0;
                div()
                    .pl(px(indent))
                    .py_1()
                    .text_sm()
                    .child(item.title)
            }))
            .into_any()
    }

    fn render_status(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let editor = self.active_editor();
        let src = editor.read(cx).source();
        let chars = src.chars().count();
        div()
            .flex()
            .items_center()
            .h(px(24.))
            .px_3()
            .gap_3()
            .bg(if self.dark { gpui_kit::rgb(0x007acc) } else { gpui_kit::rgb(0x2c7fb8) })
            .text_color(gpui_kit::rgb(0xffffff))
            .text_xs()
            .child(self.status.clone())
            .child(div().flex_1())
            .child(format!("{chars} {}", t("status.chars")))
            .child("UTF-8")
            .child(
                div()
                    .id("mode-status")
                    .text_xs()
                    .child(if self.source_mode { t("toolbar.source") } else { t("toolbar.wysiwyg") })
                    .on_click(cx.listener(|view, _, window, cx| {
                        if view.source_mode { view.exit_source_mode(window, cx); }
                        else { view.enter_source_mode(window, cx); }
                    })),
            )
            .into_any()
    }

    /// 通用设置行：左侧标题+说明，右侧控件
    fn setting_row(&self, id: String, title: &str, desc: &str, control: gpui_kit::AnyElement) -> gpui_kit::AnyElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .py_2()
            .px_1()
            .border_b_1()
            .border_color(if self.dark { gpui_kit::rgb(0x333333) } else { gpui_kit::rgb(0xeeeeee) })
            .child(
                div()
                    .child(div().text_sm().child(title.to_string()))
                    .child(div().text_xs().text_color(if self.dark { gpui_kit::rgb(0x9a9a9a) } else { gpui_kit::rgb(0x6e7781) }).child(desc.to_string())),
            )
            .child(control)
            .id(id)
            .into_any()
    }

    /// 布尔开关控件
    fn bool_control(&self, id: String, value: bool, cx: &mut Context<Self>, apply: fn(&mut Self, bool, &mut Context<Self>)) -> gpui_kit::AnyElement {
        Switch::new(id)
            .checked(value)
            .on_click(cx.listener(move |view, checked: &bool, _, cx| apply(view, *checked, cx)))
            .into_any_element()
    }

    /// 枚举循环按钮控件（点击在候选值间循环）
    fn cycle_control(&self, id: &str, display: String, cx: &mut Context<Self>, apply: fn(&mut Self, &mut Context<Self>)) -> gpui_kit::AnyElement {
        Button::new(id.to_string())
            .label(display)
            .xsmall()
            .on_click(cx.listener(move |view, _, _, cx| apply(view, cx)))
            .into_any_element()
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        const PAGES: &[&str] = &["常规", "外观", "编辑器", "Markdown", "文件与导出", "快捷键", "高级", "关于"];
        let page = self.settings_page.min(PAGES.len() - 1);
        let w = &self.settings_draft.working;

        // 右侧内容：按分类渲染可编辑项
        let content = match page {
            0 => div()
                .child(self.setting_row("set-lang".to_string(), "界面语言", "共 59 种，重启生效", self.cycle_control("set-lang-btn", format!("{} 🔄", i18n::current_language().native), cx, |view, cx| { view.show_language = true; cx.notify(); })))
                .child(self.setting_row("set-startup".to_string(), "启动行为", "继续上次会话 / 新建空白", self.cycle_control("set-startup-btn", w.general.startup_behavior.clone(), cx, |view, cx| {
                    view.settings_draft.working.general.startup_behavior = if view.settings_draft.working.general.startup_behavior == "continue" { "blank".into() } else { "continue".into() };
                    cx.notify();
                })))
                .child(self.setting_row("set-autosave".to_string(), "自动保存", "按间隔自动保存文档", self.bool_control("set-autosave-sw".to_string(), w.general.autosave, cx, |view, v, cx| { view.settings_draft.working.general.autosave = v; cx.notify(); })))
                .child(self.setting_row("set-autosave-int".to_string(), "自动保存间隔", "秒", self.cycle_control("set-autosave-int-btn", format!("{} 秒", w.general.autosave_interval_sec), cx, |view, cx| {
                    let v = &mut view.settings_draft.working.general.autosave_interval_sec;
                    *v = match *v { 30 => 60, 60 => 120, 120 => 300, _ => 30 }; cx.notify();
                })))
                .child(self.setting_row("set-backup".to_string(), "本地备份份数", "保留历史版本数量", self.cycle_control("set-backup-btn", format!("{} 份", w.general.backup_count), cx, |view, cx| {
                    let v = &mut view.settings_draft.working.general.backup_count;
                    *v = if *v >= 10 { 1 } else { *v + 1 }; cx.notify();
                })))
                .into_any(),
            1 => div()
                .child(self.setting_row("set-theme".to_string(), "主题", "浅色 / 深色 / 跟随系统", self.cycle_control("set-theme-btn", w.appearance.theme.clone(), cx, |view, cx| {
                    view.settings_draft.working.appearance.theme = match view.settings_draft.working.appearance.theme.as_str() { "light" => "dark".into(), "dark" => "system".into(), _ => "light".into() };
                    cx.notify();
                })))
                .child(self.setting_row("set-fontsize".to_string(), "正文字号", "编辑区文字大小", self.cycle_control("set-fontsize-btn", format!("{} px", w.appearance.font_size), cx, |view, cx| {
                    let v = &mut view.settings_draft.working.appearance.font_size;
                    *v = if *v >= 24 { 12 } else { *v + 1 }; cx.notify();
                })))
                .child(self.setting_row("set-lineheight".to_string(), "行高", "正文行距倍数", self.cycle_control("set-lineheight-btn", format!("{:.1}", w.appearance.line_height), cx, |view, cx| {
                    let v = &mut view.settings_draft.working.appearance.line_height;
                    *v = if *v >= 2.0 { 1.4 } else { *v + 0.1 }; cx.notify();
                })))
                .child(self.setting_row("set-docwidth".to_string(), "文档宽度", "窄 / 标准 / 宽 / 全宽", self.cycle_control("set-docwidth-btn", w.appearance.doc_width.clone(), cx, |view, cx| {
                    view.settings_draft.working.appearance.doc_width = match view.settings_draft.working.appearance.doc_width.as_str() { "narrow" => "standard".into(), "standard" => "wide".into(), "wide" => "full".into(), _ => "narrow".into() };
                    cx.notify();
                })))
                .child(self.setting_row("set-outline".to_string(), "显示大纲", "左侧标题大纲栏", self.bool_control("set-outline-sw".to_string(), w.appearance.show_outline, cx, |view, v, cx| { view.settings_draft.working.appearance.show_outline = v; cx.notify(); })))
                .child(self.setting_row("set-status".to_string(), "显示状态栏", "底部状态信息", self.bool_control("set-status-sw".to_string(), w.appearance.show_statusbar, cx, |view, v, cx| { view.settings_draft.working.appearance.show_statusbar = v; cx.notify(); })))
                .child(self.setting_row("set-cjk".to_string(), "中英文自动间距", "中文排版优化", self.bool_control("set-cjk-sw".to_string(), w.appearance.cjk_spacing, cx, |view, v, cx| { view.settings_draft.working.appearance.cjk_spacing = v; cx.notify(); })))
                .into_any(),
            2 => div()
                .child(self.setting_row("set-mode".to_string(), "默认视图", "所见即所得 / 源码", self.cycle_control("set-mode-btn", w.editor.default_mode.clone(), cx, |view, cx| {
                    view.settings_draft.working.editor.default_mode = if view.settings_draft.working.editor.default_mode == "wysiwyg" { "source".into() } else { "wysiwyg".into() };
                    cx.notify();
                })))
                .child(self.setting_row("set-rules".to_string(), "输入规则", "输入 # / - 自动成块", self.bool_control("set-rules-sw".to_string(), w.editor.input_rules, cx, |view, v, cx| { view.settings_draft.working.editor.input_rules = v; cx.notify(); })))
                .child(self.setting_row("set-tab".to_string(), "Tab 宽度", "缩进空格数", self.cycle_control("set-tab-btn", format!("{}", w.editor.tab_width), cx, |view, cx| {
                    let v = &mut view.settings_draft.working.editor.tab_width; *v = if *v >= 8 { 2 } else { *v + 2 }; cx.notify();
                })))
                .child(self.setting_row("set-spacetab".to_string(), "空格代替 Tab", "缩进使用空格", self.bool_control("set-spacetab-sw".to_string(), w.editor.spaces_for_tab, cx, |view, v, cx| { view.settings_draft.working.editor.spaces_for_tab = v; cx.notify(); })))
                .child(self.setting_row("set-wrap".to_string(), "软换行", "长行自动折行", self.bool_control("set-wrap-sw".to_string(), w.editor.soft_wrap, cx, |view, v, cx| { view.settings_draft.working.editor.soft_wrap = v; cx.notify(); })))
                .child(self.setting_row("set-pairs".to_string(), "自动配对", "括号/链接自动配对", self.bool_control("set-pairs-sw".to_string(), w.editor.auto_pairs, cx, |view, v, cx| { view.settings_draft.working.editor.auto_pairs = v; cx.notify(); })))
                .into_any(),
            3 => div()
                .child(self.setting_row("set-dialect".to_string(), "Markdown 方言", "CommonMark / GFM", self.cycle_control("set-dialect-btn", w.markdown.dialect.clone(), cx, |view, cx| {
                    view.settings_draft.working.markdown.dialect = if view.settings_draft.working.markdown.dialect == "gfm" { "commonmark".into() } else { "gfm".into() }; cx.notify();
                })))
                .child(self.setting_row("set-mm-engine".to_string(), "Mermaid 引擎", "纯 Rust 渲染", self.cycle_control("set-mm-engine-btn", w.markdown.mermaid_engine.clone(), cx, |view, cx| {
                    view.settings_draft.working.markdown.mermaid_engine = if view.settings_draft.working.markdown.mermaid_engine == "merman" { "fermaid".into() } else { "merman".into() }; cx.notify();
                })))
                .child(self.setting_row("set-mm-theme".to_string(), "Mermaid 主题", "light / dark / neutral", self.cycle_control("set-mm-theme-btn", w.markdown.mermaid_theme.clone(), cx, |view, cx| {
                    view.settings_draft.working.markdown.mermaid_theme = match view.settings_draft.working.markdown.mermaid_theme.as_str() { "light" => "dark".into(), "dark" => "neutral".into(), _ => "light".into() }; cx.notify();
                })))
                .child(self.setting_row("set-table".to_string(), "表格支持", "GFM 表格语法", self.bool_control("set-table-sw".to_string(), w.markdown.tables, cx, |view, v, cx| { view.settings_draft.working.markdown.tables = v; cx.notify(); })))
                .child(self.setting_row("set-math".to_string(), "公式支持", "LaTeX 数学公式", self.bool_control("set-math-sw".to_string(), w.markdown.math, cx, |view, v, cx| { view.settings_draft.working.markdown.math = v; cx.notify(); })))
                .child(self.setting_row("set-codewrap".to_string(), "代码自动换行", "代码块长行折行", self.bool_control("set-codewrap-sw".to_string(), w.markdown.code_wrap, cx, |view, v, cx| { view.settings_draft.working.markdown.code_wrap = v; cx.notify(); })))
                .into_any(),
            4 => div()
                .child(self.setting_row("set-encoding".to_string(), "默认编码", "UTF-8 / BOM / GBK", self.cycle_control("set-encoding-btn", w.files.encoding.clone(), cx, |view, cx| {
                    view.settings_draft.working.files.encoding = match view.settings_draft.working.files.encoding.as_str() { "utf8" => "utf8bom".into(), "utf8bom" => "gbk".into(), _ => "utf8".into() }; cx.notify();
                })))
                .child(self.setting_row("set-eol".to_string(), "换行符", "CRLF / LF / 跟随系统", self.cycle_control("set-eol-btn", w.files.eol.clone(), cx, |view, cx| {
                    view.settings_draft.working.files.eol = match view.settings_draft.working.files.eol.as_str() { "crlf" => "lf".into(), "lf" => "system".into(), _ => "crlf".into() }; cx.notify();
                })))
                .child(self.setting_row("set-assoc".to_string(), "文件关联", ".md/.markdown/.txt（安装包写入）", self.bool_control("set-assoc-sw".to_string(), w.files.assoc_md, cx, |view, v, cx| { view.settings_draft.working.files.assoc_md = v; cx.notify(); })))
                .child(self.setting_row("set-explorer".to_string(), "资源管理器菜单", "右键「用烈火Markdown打开」", self.bool_control("set-explorer-sw".to_string(), w.files.explorer_menu, cx, |view, v, cx| { view.settings_draft.working.files.explorer_menu = v; cx.notify(); })))
                .into_any(),
            5 => div()
                .child(self.setting_row("set-hotkey".to_string(), "全局热键", "默认 Ctrl+Alt+M，重启生效", self.cycle_control("set-hotkey-btn", w.hotkeys.global_hotkey.clone(), cx, |_view, cx| cx.notify())))
                .child(div().mt_3().text_sm().child("快捷键速查："))
                .child(div().text_xs().child("Ctrl+S 保存 · Ctrl+O 打开 · Ctrl+N 新建 · Ctrl+Shift+S 另存为 · Ctrl+, 设置 · Ctrl+/ 源码模式 · Ctrl+B/I/E 格式"))
                .into_any(),
            6 => div()
                .child(self.setting_row("set-mmcache".to_string(), "Mermaid 缓存上限", "LRU 缓存张数", self.cycle_control("set-mmcache-btn", format!("{} 张", w.advanced.mermaid_cache_limit), cx, |view, cx| {
                    let v = &mut view.settings_draft.working.advanced.mermaid_cache_limit; *v = match *v { 32 => 64, 64 => 128, _ => 32 }; cx.notify();
                })))
                .child(self.setting_row("set-loglevel".to_string(), "日志级别", "error/warn/info/debug", self.cycle_control("set-loglevel-btn", w.advanced.log_level.clone(), cx, |view, cx| {
                    view.settings_draft.working.advanced.log_level = match view.settings_draft.working.advanced.log_level.as_str() { "error" => "warn".into(), "warn" => "info".into(), "info" => "debug".into(), _ => "error".into() }; cx.notify();
                })))
                .child(self.setting_row("set-logfiles".to_string(), "日志保留份数", "单文件 1 MiB 滚动", self.cycle_control("set-logfiles-btn", format!("{} 个", w.advanced.log_max_files), cx, |view, cx| {
                    let v = &mut view.settings_draft.working.advanced.log_max_files; *v = if *v >= 20 { 5 } else { *v + 5 }; cx.notify();
                })))
                .child(self.setting_row("set-crash".to_string(), "崩溃恢复", "异常退出后恢复文档", self.bool_control("set-crash-sw".to_string(), w.advanced.crash_recovery, cx, |view, v, cx| { view.settings_draft.working.advanced.crash_recovery = v; cx.notify(); })))
                .into_any(),
            _ => div()
                .child(div().text_sm().child("🔥 烈火Markdown / FireMarkdown"))
                .child(div().mt_2().text_xs().child("版本 1.0.0"))
                .child(div().mt_1().text_xs().child("WYSIWYG · Mermaid · 59 种界面语言"))
                .child(div().mt_1().text_xs().child("配置目录：%APPDATA%\\FireMarkdown\\settings.json"))
                .into_any(),
        };

        div()
            .absolute()
            .inset_0()
                        .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("settings-card")
                    .w(px(760.))
                    .h(px(520.))
                    .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                    .bg(if self.dark { gpui_kit::rgb(0x252526) } else { gpui_kit::rgb(0xffffff) })
                    .rounded_lg()
                    .border_1()
                    .border_color(if self.dark { gpui_kit::rgb(0x454545) } else { gpui_kit::rgb(0xd0d7de) })
                    .p_4()
                    .child(div().text_lg().font_weight(gpui_kit::FontWeight::SEMIBOLD).mb_3().child(t("settings.title")))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            // 左侧分类导航
                            .child(
                                div()
                                    .w(px(140.))
                                    .flex_shrink_0()
                                    .pr_3()
                                    .border_r_1()
                                    .border_color(if self.dark { gpui_kit::rgb(0x3a3a3a) } else { gpui_kit::rgb(0xe1e4e8) })
                                    .children(PAGES.iter().enumerate().map(|(i, name)| {
                                        let active = i == page;
                                        Button::new(format!("set-page-{i}"))
                                            .label((*name).to_string())
                                            .xsmall()
                                            .when(active, |b| b.primary())
                                            .when(!active, |b| b.ghost())
                                            .on_click(cx.listener(move |view, _, _, cx| {
                                                view.settings_page = i; cx.notify();
                                            }))
                                    }))
                            )
                            // 右侧设置项
                            .child(div().flex_1().min_w_0().pl_4().child(content))
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .mt_3()
                            .when(self.settings_draft.is_dirty(), |this| this.child(div().text_xs().child("• 有未保存改动")))
                            .child(Button::new("settings-cancel").label(t("settings.cancel")).on_click(cx.listener(|view, _, _, cx| {
                                view.settings_draft.cancel();
                                view.show_settings = false;
                                cx.notify();
                            })))
                            .child(Button::new("settings-apply").label(t("settings.apply")).on_click(cx.listener(|view, _, _, cx| {
                                view.settings_draft.apply();
                                view.settings = view.settings_draft.committed.clone();
                                let _ = settings::save(&view.settings);
                                cx.notify();
                            })))
                            .child(Button::new("settings-ok").label(t("settings.ok")).primary().on_click(cx.listener(|view, _, _, cx| {
                                view.settings_draft.apply();
                                view.settings = view.settings_draft.committed.clone();
                                let _ = settings::save(&view.settings);
                                view.show_settings = false;
                                cx.notify();
                            }))),
                    ),
            )
            .into_any()
    }

    fn render_language(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .absolute()
            .inset_0()
                        .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("language-card")
                    .w(px(420.))
                    .h(px(460.))
                    .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                    .bg(if self.dark { gpui_kit::rgb(0x252526) } else { gpui_kit::rgb(0xffffff) })
                    .rounded_lg()
                    .p_4()
                    .child(div().font_weight(gpui_kit::FontWeight::SEMIBOLD).child(format!("{}（重启生效）", t("menu.language"))))
                    .child(
                        div()
                            .mt_2()
                            .h(px(390.))
                            .children(i18n::LANGUAGES.iter().map(|lang| {
                                let code = lang.code;
                                let label = format!("{} — {}", lang.native, lang.english);
                                Button::new({ let s: &'static str = code; format!("lang-{s}") })
                                    .label(label)
                                    .xsmall()
                                    .ghost()
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        i18n::set_language(code);
                                        view.settings.general.language = code.into();
                                        let _ = settings::save(&view.settings);
                                        view.show_language = false;
                                        cx.notify();
                                    }))
                            })),
                    ),
            )
            .into_any()
    }

    fn render_about(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .absolute()
            .inset_0()
                        .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("about-card")
                    .w(px(420.))
                    .p_6()
                    .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                    .bg(if self.dark { gpui_kit::rgb(0x252526) } else { gpui_kit::rgb(0xffffff) })
                    .rounded_lg()
                    .child(div().text_lg().child("🔥 烈火Markdown / FireMarkdown"))
                    .child(div().mt_2().text_sm().child("版本 1.0.0"))
                    .child(div().mt_1().text_sm().child("WYSIWYG Markdown 编辑器 · Mermaid 支持 · 59 种界面语言"))
                    .child(div().mt_1().text_sm().child("内核：gpui-kit-markdown-editor 0.6.0 · UI：gpui-component 0.13"))
                    .child(
                        Button::new("about-close").label(t("settings.ok")).mt_4()
                            .on_click(cx.listener(|view, _, _, cx| { view.show_about = false; cx.notify(); })),
                    ),
            )
            .into_any()
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            markdown_editor::init(cx);
            // 右键菜单项 action 从 PopupMenu 的 dispatch 路径分发，用全局监听器接住
            cx.on_action(|_: &CopyFullPath, cx: &mut gpui_kit::App| {
                if let Some(info) = cx.try_global::<ActiveDocInfo>() {
                    if let Some(ref path) = info.path {
                        cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
                    }
                }
            });
            cx.on_action(|_: &CopyName, cx: &mut gpui_kit::App| {
                if let Some(info) = cx.try_global::<ActiveDocInfo>() {
                    cx.write_to_clipboard(ClipboardItem::new_string(info.name.clone()));
                }
            });
            cx.bind_keys([
                KeyBinding::new("cmd-s", Save, None),
                KeyBinding::new("cmd-o", Open, None),
                KeyBinding::new("cmd-n", New, None),
                KeyBinding::new("cmd-shift-s", SaveAs, None),
                KeyBinding::new("cmd-comma", ShowSettings, None),
                KeyBinding::new("cmd-/", ToolSourceMode, None),
                KeyBinding::new("escape", Dismiss, None),
            ]);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(80.), px(60.)),
                        size: size(px(1280.), px(800.)),
                    })),
                    titlebar: Some(TitlebarOptions {
                        title: Some("烈火Markdown / FireMarkdown".into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(move |cx| AppView::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod ui_tests {
    use super::*;

    #[test]
    fn close_active_tab_before_current_shifts_index() {
        assert_eq!(closed_active_index(3, 1, 4), 2);
    }

    #[test]
    fn close_tab_at_or_after_current_keeps_index() {
        assert_eq!(closed_active_index(3, 3, 4), 3);
        assert_eq!(closed_active_index(3, 4, 4), 3);
    }

    #[test]
    fn close_last_active_tab_clamps() {
        assert_eq!(closed_active_index(4, 4, 4), 3);
        assert_eq!(closed_active_index(2, 2, 2), 1);
        assert_eq!(closed_active_index(0, 0, 0), 0);
    }

    #[test]
    fn project_tree_lists_dirs_then_md_files() {
        let dir = std::env::temp_dir().join(format!("fm_tree_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::create_dir_all(dir.join("tmp")).unwrap();
        std::fs::write(dir.join("README.md"), "# hi").unwrap();
        std::fs::write(dir.join("notes.txt"), "ignored").unwrap();

        let entries = project_entries_in(&dir);
        let names: Vec<&str> = entries.iter().map(|e| e.0.as_str()).collect();
        assert!(names.contains(&"src/"), "目录应列出: {names:?}");
        assert!(names.contains(&"README.md"), "md 文件应列出: {names:?}");
        assert!(!names.contains(&"target/"), "target 应被忽略");
        assert!(!names.contains(&"tmp/"), "tmp 应被忽略");
        assert!(!names.contains(&"notes.txt"), "非 md 文件应被忽略");

        let dirs: Vec<_> = entries.iter().filter(|e| e.1.is_none()).collect();
        let files: Vec<_> = entries.iter().filter(|e| e.1.is_some()).collect();
        assert_eq!(files.len(), 1, "只应有一个 md 文件");
        assert!(dirs.iter().any(|d| d.2 == 0), "根节点层级应为 0");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
