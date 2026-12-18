//! FireMarkdown（烈火Markdown）
//! 所见即所得 Markdown 编辑器 —— WYSIWYG 内核 + 原生 GPUI UI。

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
    Styled, Window, WindowBounds, WindowOptions,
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
        CopyFullPath, CopyName,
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
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active_editor = self.active_editor();
        let bg = if self.dark { gpui_kit::rgb(0x1e1e1e) } else { gpui_kit::rgb(0xffffff) };
        let fg = if self.dark { gpui_kit::rgb(0xd4d4d4) } else { gpui_kit::rgb(0x24292f) };
        let border = if self.dark { gpui_kit::rgb(0x333333) } else { gpui_kit::rgb(0xe1e4e8) };

        div()
            .size_full()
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
            .on_action(cx.listener(|view: &mut Self, _: &CopyFullPath, _, cx| {
                view.copy_full_path(cx);
            }))
            .on_action(cx.listener(|view: &mut Self, _: &CopyName, _, cx| {
                view.copy_name(cx);
            }))
            .child(self.render_title_bar(cx))
            .child(self.render_menu_bar(cx, border))
            .child(self.render_tab_bar(cx, border))
            .child(self.render_toolbar(cx, border))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_outline(cx, border))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .bg(bg)
                            .when(!self.source_mode, |this| {
                                this.child(BlockEditor::new(&active_editor).min_h_full().p_6())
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
                    ),
            )
            .child(self.render_status(cx))
            .when(self.show_settings, |this| this.child(self.render_settings(cx)))
            .when(self.show_language, |this| this.child(self.render_language(cx)))
            .when(self.show_about, |this| this.child(self.render_about(cx)))
    }
}

impl AppView {
    fn render_title_bar(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .flex()
            .items_center()
            .h(px(30.))
            .px_3()
            .bg(if self.dark { gpui_kit::rgb(0x323233) } else { gpui_kit::rgb(0xf3f4f6) })
            .border_b_1()
            .border_color(if self.dark { gpui_kit::rgb(0x404040) } else { gpui_kit::rgb(0xe5e7eb) })
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_sm()
                    .child("🔥 烈火Markdown / FireMarkdown"),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .child(i18n::current_language().native),
            )
            .into_any()
    }

    fn render_menu_bar(&self, cx: &mut Context<Self>, border: Rgba) -> gpui_kit::AnyElement {
        let menus: &[(MenuKind, &str)] = &[
            (MenuKind::File, "File"),
            (MenuKind::Edit, "Edit"),
            (MenuKind::View, "View"),
            (MenuKind::Insert, "Insert"),
            (MenuKind::Format, "Format"),
            (MenuKind::Help, "Help"),
        ];
        div()
            .flex()
            .items_center()
            .h(px(30.))
            .px_2()
            .gap_1()
            .border_b_1()
            .border_color(border)
            .children(menus.iter().map(|(kind, label)| {
                let k = *kind;
                Button::new(format!("menu-{label}"))
                    .label(*label)
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.open_menu = if view.open_menu == Some(k) { None } else { Some(k) };
                        cx.notify();
                    }))
            }))
            .when_some(self.open_menu, |this, kind| this.child(self.render_menu_items(kind, cx)))
            .child(div().flex_1())
            .into_any()
    }

    fn render_menu_items(&self, kind: MenuKind, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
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
            .top(px(60.))
            .left(px(16.))
            .w(px(200.))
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

    fn render_tab_bar(&self, cx: &mut Context<Self>, border: Rgba) -> gpui_kit::AnyElement {
        div()
            .flex()
            .items_center()
            .h(px(32.))
            .bg(if self.dark { gpui_kit::rgb(0x252526) } else { gpui_kit::rgb(0xf6f8fa) })
            .border_b_1()
            .border_color(border)
            .children(self.tabs.iter().enumerate().map(|(i, tab)| {
                let active = i == self.active;
                let name = tab.meta.name.clone();
                let idx = i;
                let dirty = tab.meta.dirty;
                let can_copy = tab.meta.can_copy_path();
                // 右键标签：弹出「复制完整路径 / 复制文件名」菜单（PLAN.md §5.7）
                // 无磁盘路径的未保存标签两项置灰。
                Button::new(format!("tab-{i}"))
                    .label(format!("{}{}", if dirty { "● " } else { "" }, name))
                    .xsmall()
                    .when(active, |b| b.primary())
                    .when(!active, |b| b.ghost())
                    .on_mouse_down(gpui_kit::MouseButton::Right, cx.listener(move |view, _, _, cx| {
                        // 右键时先切换到目标标签，确保菜单作用于它
                        view.active = idx;
                        view.open_menu = None;
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.active = idx;
                        view.open_menu = None;
                        cx.notify();
                    }))
                    .context_menu(move |menu, _, _| {
                        menu.menu_with_enable("复制完整路径", Box::new(CopyFullPath), can_copy)
                            .menu_with_enable("复制文件名", Box::new(CopyName), can_copy)
                    })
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
                Button::new("tb-source")
                    .label(if self.source_mode { "所见即所得" } else { "源码" })
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|view, _, window, cx| {
                        if view.source_mode { view.exit_source_mode(window, cx); }
                        else { view.enter_source_mode(window, cx); }
                    })),
            )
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

    fn render_outline(&self, cx: &mut Context<Self>, border: Rgba) -> gpui_kit::AnyElement {
        let items = self.active_tab().outline.clone();
        div()
            .w(px(210.))
            .flex_shrink_0()
            .p_3()
            .border_r_1()
            .border_color(border)
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_sm()
                    .mb_2()
                    .child("大纲 / Outline"),
            )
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
            .child(t("toolbar.wysiwyg"))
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
            .bg(gpui_kit::rgb(0x000000).alpha(0.4))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(760.))
                    .h(px(520.))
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
            .bg(gpui_kit::rgb(0x000000).alpha(0.4))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(420.))
                    .h(px(460.))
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
            .bg(gpui_kit::rgb(0x000000).alpha(0.4))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(420.))
                    .p_6()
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
            cx.bind_keys([
                KeyBinding::new("cmd-s", Save, None),
                KeyBinding::new("cmd-o", Open, None),
                KeyBinding::new("cmd-n", New, None),
                KeyBinding::new("cmd-shift-s", SaveAs, None),
                KeyBinding::new("cmd-comma", ShowSettings, None),
                KeyBinding::new("cmd-/", ToolSourceMode, None),
            ]);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(80.), px(60.)),
                        size: size(px(1280.), px(800.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(move |cx| AppView::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}
