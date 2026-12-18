# FireMarkdown（烈火Markdown）技术方案 · v4.2

> 状态：**设计稿 / 待确认**　　生成时间：2026-12-18（v4.2 修订）
> 目标目录：`D:\work\ragingfire-project\markdown-edit`
> 配套 UI 视觉稿：[`ui.html`](./ui.html)（自包含，浏览器直接打开即可体验所见即所得编辑与设置对话框）
> 本阶段**不含任何程序代码**，确认后再进入实施。

> 🔄 **v4 修订说明**（本轮只补一处：完整的「设置」界面；其余设计沿用 v3，未改动）：
> 1. 新增 **File → 设置…（Ctrl+,）** 与工具栏齿轮入口，设置对话框含 8 个分类页：常规 / 外观 / 编辑器 / Markdown 与渲染 / 文件与导出 / 快捷键 / 高级 / 关于。
> - **菜单位置调整**：设置归入 File 菜单（不单设 Tools 菜单）；原检查更新/自定义快捷键移入 Help，清理 Mermaid 缓存移入设置「高级」页。
> 🔄 **v4.2 修订说明**（本轮只补一处）：新增**标签页右键菜单**（Copy Full Path / Copy Name），详见第 15 条与 §5.7。
> 🔄 **v4.3 修订说明**（本轮只做两处，其它一律不动，详见 §5.8）：① 移除标签栏右端的「✎ 当前模式」提示文案；② 把编辑框的「所见即所得 / 源码」双标签移到标签栏右端原提示的位置。
> 2. 主题、语言等已有能力接入设置页；保留 View → 浅色/深色 与 View → Language 快捷入口，二者写同一份配置。
> 3. 配置统一存 `%APPDATA%\FireMarkdown\settings.json`，区分**即时生效**与**重启生效**，支持导入 / 导出 / 恢复默认。
> - v3 的名称、59 种界面语言，v2 的 WYSIWYG 交互均保持不变。

---

## 一、我理解的需求（请确认）

| # | 需求 | 我的理解 |
|---|---|---|
| 1 | 边预览边编辑 | **单视图 WYSIWYG（所见即所得）**：一打开就是排版后的漂亮文档，光标放到哪就在哪编辑，**不显示 Markdown 符号**；输入 `# ` 自动变标题、`- ` 变列表、`[] ` 变任务项等；**不需要左右双栏、不需要滚动同步**。另提供一键切到「源码模式」兜底 |
| 2 | File 菜单 | 完整顶部菜单：File / Edit / View / Insert / Format / Help，带标准快捷键；**File → 设置…（Ctrl+,）** 打开设置对话框 |
| 3 | 编辑通用按钮 | 格式工具栏：标题级别、粗体、斜体、删除线、行内/块代码、链接、图片、列表、任务列表、引用、表格、分割线、Mermaid、公式——直接作用于当前选中内容 |
| 4 | 就地编辑 | 表格单元格可直接点进去改；任务列表可勾选；代码块可改；图片可拖拽缩放；块可拖动排序（Typora 式悬停手柄） |
| 5 | 打包安装包 | Windows **MSI 安装包**（WiX）+ 开始菜单/桌面快捷方式 |
| 6 | 菜单/键打开文件 | ① 资源管理器右键「用烈火Markdown打开 / Open with FireMarkdown」；② `.md/.markdown/.txt` 关联；③ 全局热键唤起；④ Ctrl+O；⑤ 命令行 `firemarkdown.exe xx.md`（**单实例**转发已运行窗口） |
| 7 | Mermaid 兼容 | 纯 Rust 渲染，无 Node/WebView；图中可编辑源码 |
| 8 | Markdown 格式 | CommonMark + GFM 全量：标题/列表/任务/表格/脚注/删除线/自动链接/代码高亮/内联 HTML/front matter/公式；**无损往返**（没改的块原字节写回，未知语法保留为原始块） |
| 9 | 展示漂亮 | Typora/GitHub 风格排版，浅/深主题，块间距讲究，代码块带复制/换行按钮 |
| 10 | UI 技术 | **gpui-component 最新版 = 0.13.0**（已并入 GPUI Kit 生态） |
| 11 | 其他技术最优 | 纯 Rust 原生，**不引 Electron / WebView**，小体积低内存，单 EXE 可绿色运行 |
| 12 | **工具名称** | 中文：**烈火Markdown**　英文：**FireMarkdown**；exe `firemarkdown.exe`；ProgID `FireMarkdown.md`；设置目录 `%APPDATA%\FireMarkdown\` |
| 13 | **界面语言** | **界面语言（UI strings）支持全球主流国家语言**，语种清单参考 OBS Studio；翻译对象是菜单、工具栏、状态栏、对话框与错误提示，**不翻译用户文档内容** |
| 14 | **设置界面** | 提供完整的**设置对话框**（参考 OBS 的 Settings 形态）：分类覆盖主题/外观、语言、编辑器、Markdown 渲染、文件与导出、快捷键、高级、关于；改完即时生效或标注重启生效；支持恢复默认与导入导出配置 |
| 15 | **标签页右键菜单** | 在标签栏的文档标签上**右键**弹出菜单，含两项：**Copy Full Path（复制完整路径）/ Copy Name（复制文件名，含扩展名）**，复制到系统剪贴板；针对被右键的那个标签对应的文件；文案走 i18n；无磁盘路径的未保存标签两项置灰；**只放这两项**，不加关闭/关闭其它等 |

> ⚠️ v4.2 本轮**只新增第 15 条「标签页右键菜单」**；第 1–14 条沿用上一版，未改动。

---

## 二、技术选型（含调研依据）

### 2.1 🔑 WYSIWYG 内核

**`gpui-markdown-editor` v0.3.0**（作者 taulit，GitHub 仓库，尚未上 crates.io）
- 定位：**WYSIWYG Markdown 编辑器组件，专为 gpui-component 构建**，复用其 theme 与 widgets
- 无损往返：未编辑的块**逐字节写回**；未知语法保留为 raw block
- 输入规则：`#`/`-`/`1.`/`[]`/`>`/```` ``` ````/`---`/`**`/`*`/`~~`/`` ` ``/`==highlight==` 自动转成对应块
- 表格：单元格编辑、矩形选择、行列菜单与快捷键、可调列宽
- 图片：异步加载 + 缩放 + 本地附件链接
- 交互组件：格式条、斜杠菜单、链接弹窗、查找栏、wiki link/tag 补全——**均可单独开关**
- 块操作：标题折叠、块拖拽排序（DocMeta 存折叠状态与列宽，不污染 Markdown）
- **IME 支持**（中文输入法关键）、按词分组撤销、AccessKit 无障碍、headless 文档模型

> 对比候选 Velotype（Rust+GPUI 的 Typora 式编辑器）：是完整应用且自定义许可证（NOASSERTION），不适合当依赖，仅作块模型参考。

### 2.2 选型表

| 层 | 选型 | 版本 | 理由 |
|---|---|---|---|
| UI 框架 | `gpui-component`（GPUI Kit） | **=0.13.0** | 你指定最新版；75+ 组件、Dock 布局、主题系统 |
| 统一入口 | `gpui-kit` | 与 component 0.13 配套 | 官方推荐单一依赖，自动 pin GPUI 后端；实际版本以 cargo 解析为准 |
| **WYSIWYG 内核** | **`gpui-markdown-editor`** | **v0.3.0（git tag）** | 省掉自研块模型与滚动同步 |
| 兜底源码模式 | 内核自带 source mode / gpui-component Code Editor | — | tree-sitter-md 高亮 |
| **界面多语言** | **`rust-i18n`** | **^4.2.0（gpui-component 已依赖）** | 复用框架既有依赖，**零额外体积**；宏展开 + YAML 词条，编译期检查 |
| Mermaid | `merman`（主）/ `fermaid`（备）+ `resvg` | 0.12.x / 0.5+ | 纯 Rust SVG 渲染，resvg ^0.49 转图 |
| 文件/编码 | `ropey`、`encoding_rs` | — | 大文件增量编辑、UTF-8/GBK 兼容 |
| 安装包 | `cargo-wix` / WiX Toolset | 最新 | MSI + 注册表文件关联 |
| Release 优化 | `lto="fat"`, `codegen-units=1`, `strip="symbols"`, `panic="abort"`, `opt-level="s"` | — | 预计 EXE **15–30 MB**，内存 **80–150 MB** |

### 2.3 ⚠️ 必须先验证的硬约束（实施第一步做 POC）

1. **版本兼容**：`gpui-markdown-editor` 未写明 pin 的 gpui-component 版本。需确认能否与 0.13.0 共用同一 GPUI（若其 GPUI 与 0.13 的 gpui-pre 0.3.16 快照不同会类型冲突）。不兼容则锁它对应的组件版本，或自研块模型（另跟你确认）。
2. **许可与依赖形态**：git 依赖未上 crates.io，需锁 tag/commit；核实许可证。
3. **Mermaid 块渲染**：内核扩展目前只能加 inline marks，不能注册自定义块渲染器，见 §5.2。

### 2.4 为什么不用 boltz-markdown

它依赖上游 `gpui ^0.2.2`，与 gpui-component 0.13 的 GPUI 快照不互通；且是只读渲染器，做不了 WYSIWYG 就地编辑。

---

## 三、功能清单（沿用 v2，未新增）

### P0 — 第一版必须有

- [x] **WYSIWYG 主编辑视图**：所见即所得，无 Markdown 标记；输入规则自动成块
- [x] 就地编辑：段落/标题/列表直接改；表格单元格编辑；任务列表勾选；代码块编辑；撤销按词分组
- [x] 格式工具栏 + 快捷键作用于选区（标题级别、粗体、斜体、删除线、行内/块代码、链接、图片、列表、任务、引用、表格、分割线、公式）
- [x] 一键切换**源码模式**（兜底，tree-sitter-md 高亮）
- [x] 完整菜单 File/Edit/View/Insert/Format/Help + 快捷键
- [x] 左侧标题大纲（点击跳转）
- [x] 浅/深主题切换（默认跟随系统）
- [x] **设置对话框**（8 个分类页，见 §5.6）：File → 设置… / Ctrl+, 打开
- [x] **标签页右键菜单**（见 §5.7）：Copy Full Path / Copy Name → 系统剪贴板
- [x] 无损往返保存 + 自动保存 + 最近文件 + 多标签
- [x] CommonMark + GFM 全量语法（内核提供）
- [x] Mermaid 图：渲染 + 可编辑源码（见 §5.2）
- [x] 底部状态栏：行列/字数/字符、保存状态、编码、模式
- [x] **界面多语言**：参考 OBS 的语种清单，界面字符串可切换（见 §5.5）
- [x] MSI 安装包 + 右键打开 + `.md` 关联 + 单实例命令行打开

### P1 — 体验增强（沿用 v2）

- [ ] 查找/替换（内核有查找栏，扩展正则）
- [ ] 导出：自包含 HTML（Mermaid 转 PNG）、PDF（打印，主题一致）、PNG 长图
- [ ] YAML front matter 解析
- [ ] LaTeX 公式（ratex 纯 Rust）
- [ ] 图片拖入/粘贴自动落盘 `assets/` 并改相对路径
- [ ] 斜杠命令菜单（`/` 插入块）
- [ ] 标题折叠 + 块拖拽排序（内核已有，做 UI 开关）
- [ ] 崩溃恢复 + 本地版本时间线
- [ ] 全局热键唤起
- [ ] 用户自定义 CSS / 主题 token
- [ ] Emoji / 符号选择器

### P2 — 可选（沿用 v2）

- [ ] **双栏模式**（左源码 + 右 WYSIWYG 联动）
- [ ] 拼写检查、中英文间距优化、写作统计/阅读时间
- [ ] 演示模式（逐块聚焦）
- [ ] 自定义 inline 语法扩展（内核支持 mark 扩展）

---

## 四、架构设计

```
firemarkdown/
├─ src/
│  ├─ main.rs               # gpui-kit 入口 + 单实例守护
│  ├─ app.rs                # 全局状态（主题/语言/设置/最近文件/模式）
│  ├─ i18n/                 # 【新增】界面多语言
│  │  ├─ mod.rs             # rust-i18n 初始化、当前语言、切换与持久化
│  │  └─ languages.rs       # 语种清单（参考 OBS）+ 本地显示名 + RTL 标记
│  ├─ editor/
│  │  ├─ wysiwyg_view.rs    # gpui-markdown-editor 封装（主视图）
│  │  ├─ source_view.rs     # 源码模式兜底（tree-sitter-md）
│  │  ├─ toolbar.rs         # 格式工具栏，作用于选区
│  │  └─ commands.rs        # toggle_bold/set_heading/insert_table 纯函数
│  ├─ mermaid/
│  │  ├─ block.rs           # Mermaid 块：渲染图 + 源码浮层（见 §5.2）
│  │  ├─ render.rs          # merman/fermaid → SVG → resvg PNG，LRU 缓存
│  │  └─ error.rs           # 渲染失败降级：显示源码 + 原因（文案走 i18n）
│  ├─ document/
│  │  ├─ document.rs        # Entity：markdown 文本 + 脏标记 + 磁盘状态
│  │  ├─ io.rs              # 打开/保存/编码探测(UTF-8/GBK)/原子写
│  │  ├─ events.rs          # 订阅 EditorEvent::Changed → 同步状态
│  │  └─ tabs.rs            # Dock 多标签
│  ├─ outline/toc.rs        # 从内核 headless 文档模型取大纲，点击定位块
│  ├─ menu/{menu_bar.rs, actions.rs}   # 6 组菜单（File/Edit/View/Insert/Format/Help）+ Action/快捷键
│  ├─ settings/
│  │  ├─ store.rs           # settings.json 读写、schema 版本、缺省合并、导入导出
│  │  ├─ model.rs           # 8 分类设置项结构 + 默认值 + 即时/重启标记
│  │  └─ dialog.rs          # 设置对话框：分类导航/搜索/draft/应用/恢复默认
│  ├─ export/{html.rs, print.rs}
│  ├─ platform/{win_register.rs, single_instance.rs}
│  └─ theme.rs              # 亮/暗/自定义 token 映射
├─ locales/                 # 【新增】词条文件，一语种一文件
│  ├─ en.yml  zh-CN.yml  zh-TW.yml  ja.yml  ko.yml  de.yml  fr.yml ...
│  └─ (参考 OBS，共 59 种；见 §5.5 清单)
├─ assets/  ├─ wix/  ├─ tests/
├─ Cargo.toml
└─ build.rs                 # ico/manifest/DPI 感知
```

### 数据流（无滚动同步）

```
输入规则 / 工具栏 / 快捷键 ──▶ gpui-markdown-editor 块树
                                   │ EditorEvent::Changed
                        ┌──────────┼───────────┐
                        ▼          ▼           ▼
                    大纲更新    状态栏字数   Mermaid 块重渲染(缓存)
                                   │
                                   ▼
                          无损序列化 → Markdown 文件

界面语言：locale 文件 ──rust-i18n t!("key")──▶ 菜单/工具栏/状态栏/对话框/设置页

设置：设置对话框(draft) ──应用──▶ SettingsStore ──事件广播──▶ 主题/字号/渲染/编辑器 热更新
                                            └─重启项─▶ pending_restart → 下次启动生效
```

---

## 五、关键技术方案

### 5.1 WYSIWYG 内核

- 主视图直接挂载 `MarkdownEditor` Entity；启动时 `gpui_component::init(cx)` + `gpui_markdown_editor::init(cx)`；
- 订阅 `EditorEvent::Changed`，拿 `editor.markdown()` 更新文档状态，`mark_saved` 管理脏标记；
- 工具栏/菜单命令调用内核 Action（Ctrl+B/I/U、Ctrl+Shift+X/E/H、Ctrl+K、Ctrl+Alt+1/2/3/0 等）；
- 源码模式由内核切换；切回 WYSIWYG 时走无损序列化，保证不丢格式。

### 5.2 Mermaid 在 WYSIWYG 下怎么显示（关键难点）

内核扩展目前只能加 inline marks，**不能注册自定义块渲染器**。三条路径，实施时按可行性选：

1. **首选**：` ```mermaid ` 块做成"图块"——默认显示渲染后的 SVG/PNG 图，块角有编辑按钮；点击后临时切成源码文本域，失焦/Ctrl+Enter 重新渲染并写回 fenced code block。需确认内核是否提供块 widget 替换点；若无，做轻量 fork。
2. **备选**：Mermaid 源码块保留，右侧/下方浮动渲染预览窗（不污染文档模型）。
3. **保底**：WYSIWYG 里显示带语法高亮的源码块，提供"打开图窗"按钮查看渲染图。

> 渲染都走纯 Rust：merman/fermaid → SVG → resvg PNG，LRU 缓存（源码hash+主题），失败降级显示源码+错误（文案走 i18n）。

### 5.3 安装包与"打开文件"

MSI 写 `HKCU\Software\Classes`（用户级，免管理员）：

```
HKCU\Software\Classes\FireMarkdown.md\shell\open\command = "[INSTALLFOLDER]firemarkdown.exe" "%1"
HKCU\Software\Classes\.md / .markdown / .txt = FireMarkdown.md
HKCU\Software\Classes\*\shell\FireMarkdown\command = "[INSTALLFOLDER]firemarkdown.exe" "%1"
   （菜单显示名按系统语言：中文「用烈火Markdown打开」/ 英文 "Open with FireMarkdown"，走 i18n）
HKCU\Software\Classes\Applications\firemarkdown.exe\SupportedTypes
```

- 单实例：启动时检测命名管道，已有实例则把 argv 写入并退出；
- 全局热键（P1）：`windows` crate `RegisterHotKey`，默认 Ctrl+Alt+M。

### 5.4 体积/内存控制

- Release profile：LTO/strip/panic=abort/opt-level=s；
- 只启用需要的 tree-sitter 语言（md/json/yaml/rust/python/js/bash/c/cpp/go/toml）；
- 系统字体栈，不打包字体；Lucide 图标走组件内置；
- Mermaid LRU 限 64 张/64MB；单实例避免多开；
- 多语言复用 gpui-component 已依赖的 `rust-i18n`，不引入额外 i18n 运行时。

### 5.5 ★ 界面多语言（i18n）方案

#### 5.5.1 语种清单（严格对应 OBS Studio 官方 59 种界面语言）

> 来源：OBS Studio 官方支持语言（Wikipedia「Available in 59 languages」完整清单；Steam 版列其中 42 种）。
> 目标：FireMarkdown 界面语言覆盖同一批语种，下表 59 种与 OBS 一一对应，不增不减。

| # | 语种（OBS 用词） | 本地名 | # | 语种（OBS 用词） | 本地名 |
|---|---|---|---|---|---|
| 1 | Afrikaans | Afrikaans | 31 | Indonesian | Indonesia |
| 2 | Albanian | Shqip | 32 | Italian | Italiano |
| 3 | Arabic (Saudi Arabia) | العربية | 33 | Japanese | 日本語 |
| 4 | Azerbaijani | Azərbaycanca | 34 | Korean | 한국어 |
| 5 | Bashkir | Башҡортса | 35 | Kurdish | Kurdî |
| 6 | Basque | Euskara | 36 | Lithuanian | Lietuvių |
| 7 | Bengali | বাংলা | 37 | Malay | Melayu |
| 8 | Bulgarian | Български | 38 | Mongolian | Монгол |
| 9 | Catalan | Català | 39 | Norwegian (Bokmål) | Norsk bokmål |
| 10 | Chinese (Simplified) | 简体中文 | 40 | Norwegian (Nynorsk) | Norsk nynorsk |
| 11 | Chinese (Traditional) | 繁體中文 | 41 | Polish | Polski |
| 12 | Croatian | Hrvatski | 42 | Portuguese (Brazil) | Português (Brasil) |
| 13 | Czech | Čeština | 43 | Portuguese | Português |
| 14 | Danish | Dansk | 44 | Punjabi | ਪੰਜਾਬੀ |
| 15 | Dutch (Netherlands) | Nederlands | 45 | Romanian | Română |
| 16 | English (UK) | English (UK) | 46 | Russian | Русский |
| 17 | English (US) | English (US) | 47 | Serbian (Cyrillic) | Српски |
| 18 | Estonian | Eesti | 48 | Serbian (Latin) | Srpski |
| 19 | Farsi | فارسی | 49 | Slovak | Slovenčina |
| 20 | Filipino | Filipino | 50 | Slovene | Slovenščina |
| 21 | Finnish | Suomi | 51 | Spanish | Español |
| 22 | French | Français | 52 | Swedish | Svenska |
| 23 | Gaelic (Scotland) | Gàidhlig | 53 | Tagalog | Tagalog |
| 24 | Galician | Galego | 54 | Tamil | தமிழ் |
| 25 | Georgian | ქართული | 55 | Thai | ไทย |
| 26 | German | Deutsch | 56 | Turkish | Türkçe |
| 27 | Greek | Ελληνικά | 57 | Ukrainian | Українська |
| 28 | Hebrew | עברית | 58 | Urdu | اردو |
| 29 | Hindi | हिन्दी | 59 | Vietnamese | Tiếng Việt |
| 30 | Hungarian | Magyar | | | |

> 实施时以 `locales/` 文件为准，逐一对应 OBS 的 locale code（如 `zh_CN`、`pt_BR`、`sr_CS` 等）。
> 翻译工作量大，但**词条文件可先做英/中/日/德/法/西等主流语种，其余按同一模板逐步补全**，不影响功能架构与语言切换能力（缺失词条自动回退英文）。

#### 5.5.2 实现要点

- **库**：直接用 gpui-component 已依赖的 `rust-i18n ^4.2.0`，`t!("menu.file")` 形式取词条，编译期校验 key，无需额外运行时；
- **词条文件**：`locales/<locale>.yml`，层级命名 `menu.*` / `toolbar.*` / `status.*` / `dialog.*` / `error.*`；以 `en.yml` 为基准，缺词条自动回退英文；
- **切换入口**：View → Language 子菜单（与 OBS 的 Settings → General → Language 同类），选中即写 `settings.json`，**重启生效**（避免运行中重建所有已渲染文本）；
- **首次启动**：读取 Windows 系统 UI 语言（`windows` crate / `GetUserDefaultUILanguage`），匹配到已支持语种则自动选用，否则回退 English (US)；
- **翻译范围**：仅界面字符串（菜单、工具栏 tooltip、状态栏、对话框、错误提示、右键菜单文案）；**用户文档内容不翻译**；
- **字体回退**：CJK（简繁/日/韩）、阿拉伯语、希伯来语等需系统字体回退，字体栈按语言动态调整，不打包字体；
- **RTL**：阿拉伯语、希伯来语、波斯语、乌尔都语为从右到左语言，菜单/工具栏/侧栏做镜像布局（`direction: rtl` 对应 GPUI 的布局翻转）；
- **无障碍**：AccessKit 的 role/name 也走 i18n，保证读屏软件语种一致。

#### 5.5.3 与 OBS 的差异说明

- OBS 用 Qt 的 `.ts → .qm`（lrelease）在 Qt 框架内切换；FireMarkdown 用 Rust 原生的 `rust-i18n`，同样支持"重启生效 + 系统语言自动匹配"，但词条是 YAML 而非 .ts。
- OBS 是 C++/Qt，FireMarkdown 是纯 Rust + GPUI，无 WebView，体积与内存显著更小。

---

### 5.6 ★ 设置界面方案（本轮新增）

> 形态参考 **OBS Settings**（左侧分类导航 + 右侧表单 + 底部「确定 / 取消 / 应用」），用 gpui-component 现成 widgets 组装，无新依赖。
> 入口：`File → 设置…（Ctrl+,）`（File 菜单底部，退出之前）；工具栏右侧齿轮按钮。不单设 Tools 菜单——检查更新/自定义快捷键归 Help，清理 Mermaid 缓存归设置「高级」页。所有文案走 i18n，RTL 语言下左右镜像。

#### 5.6.1 分类与设置项（尽量覆盖，一次想全）

| 分类 | 设置项 |
|---|---|
| **① 常规 General** | 界面语言（59 种，重启生效）· 启动行为（继续上次会话 / 新建空白 / 显示欢迎页）· 自动保存开关 + 间隔（30s/60s/2min/5min/关闭）· 本地备份份数 · 默认工作目录 · 检查更新（开关 + 启动时检查）· 配置导入/导出/恢复默认 |
| **② 外观 Appearance** | 主题（浅色/深色/跟随系统）· 强调色 · 界面字体/编辑字体/等宽字体 · 界面字号/正文字号 · 行高 · 文档最大宽度（窄/标准/宽/全宽）· 界面缩放 100/125/150% · 显示开关（菜单栏/工具栏/大纲/状态栏/块手柄）· 中文排版（中英文自动间距、标点挤压）|
| **③ 编辑器 Editor** | 默认模式（所见即所得/源码）· 输入规则总开关 + 各规则独立开关（`#`/`-`/`1.`/`[]`/`>`/``` ``` ```/`---`/`**`/`~~`）· Tab 宽度（2/4/8）· 空格代替 Tab · 软换行 · 自动配对括号/链接 · 拼写检查 · 光标样式 · 块折叠状态记忆 · 块拖拽排序 |
| **④ Markdown 与渲染** | 方言（CommonMark / GFM / 扩展）· 语法特性开关（表格/脚注/删除线/任务列表/自动链接/内联 HTML/front matter/公式）· 代码高亮主题 · 代码块行号/自动换行/复制按钮 · 图片最大宽度 · 图片相对路径解析 · **Mermaid 引擎（merman/fermaid）、主题（light/dark/neutral）、缩放、缓存上限** · 自定义 CSS 路径 |
| **⑤ 文件与导出** | 默认编码（UTF-8 / UTF-8 BOM / GBK 自动探测）· 换行符（CRLF / LF / 跟随系统）· 文件关联 `.md/.markdown/.txt` 注册/取消 · 资源管理器右键菜单开关 · 图片粘贴落盘目录 + 命名规则 · 导出 HTML（模板/自包含资源）· PDF（纸张/页边距）· 长图（宽度/缩放）|
| **⑥ 快捷键 Hotkeys** | 命令列表 + 当前按键 + 冲突检测 + 自定义录制 + 单项恢复默认 · 全局热键（默认 Ctrl+Alt+M，被占用时提示）· 输入规则速查 |
| **⑦ 高级 Advanced** | Mermaid LRU 缓存上限 · 大文档虚拟化阈值 · 日志级别 + 日志文件位置/保留份数（呼应 SizeRollingWriter：单文件 1 MiB、保留 10 个）· 崩溃恢复开关 · 更新通道（稳定/预览）· 开发者选项（源码模式调试信息）|
| **⑧ 关于 About** | 版本/提交号 · 许可证与开源组件 · 检查更新 · 官网/反馈入口 · 配置目录位置 |

#### 5.6.2 实现要点

- **一份配置**：`%APPDATA%\FireMarkdown\settings.json`，按分类嵌套（general/appearance/editor/markdown/files/hotkeys/advanced），带 `schema_version`，缺项自动补默认值，向前兼容；
- **生效级别**：每项标注「即时」或「重启生效」🔄；重启项写入后仅标记 `pending_restart`，底部汇总「有 N 项将在重启后生效」；
- **事件订阅**：`SettingsStore` 广播变更，只通知对应模块热更新（如主题/字号/渲染开关），**不重建文档、不丢未保存内容**；
- **草稿语义**：对话框内改动先进 draft，点「应用/确定」才落到 store；「取消」丢弃草稿；有未保存改动时顶部显示 `•` 且关闭时二次确认；
- **搜索**：顶部搜索框按标题/说明过滤，自动跳到命中分类；
- **注册表类设置**（文件关联/右键菜单）：仅持久化"期望状态"，点「应用」时写 HKCU（用户级免管理员），失败给 i18n 错误提示；
- **体积**：全部用 gpui-component 已有 widgets（Modal / Switch / Segmented / Select / Slider / TextInput），**零新增依赖**。

#### 5.6.3 与现有入口的关系

- 主题：View 菜单快捷切换保留，设置页给完整配置，二者读写同一份 `settings.json`；
- 语言：View → Language 快捷入口保留，设置页「常规 → 界面语言」是完整入口，共用同一套 59 种词条；
- 快捷键：Help → 快捷键速查（F1）为只读速查，设置页「快捷键」为可编辑表。

---

### 5.7 ★ 标签页右键菜单：Copy Full Path / Copy Name（本轮新增）

> 场景：标签栏的文档标签上**右键**弹出上下文菜单，只放两项——复制完整路径、复制文件名。左键仍是切换标签，不受影响。

#### 5.7.1 行为约定

| 项 | 约定 |
|---|---|
| 触发 | 在目标**标签**上右键（`on_right_click`）；菜单出现在光标处，超出屏幕边缘时自动内缩 |
| 作用对象 | **被右键的那个标签**对应的文档，而非当前活动标签（实现上：右键时记录 target tab，复制时用它的数据） |
| Copy Full Path | 把该文档的**绝对路径**（如 `D:\work\ragingfire-project\markdown-edit\实时通信架构设计.md`）写入**系统剪贴板** |
| Copy Name | 把**文件名含扩展名**（`实时通信架构设计.md`）写入系统剪贴板；**不去扩展名** |
| 未保存/无路径标签 | 两项**置灰禁用**（新建未落盘的文档没有路径可复制） |
| 菜单项数量 | **只放这两项**，不加「关闭 / 关闭其它 / 关闭全部」等 |
| 文案 | 走 i18n：中文「复制完整路径 / 复制文件名」，英文 "Copy Full Path" / "Copy Name"；其它 57 种按同模板补全，缺失回退英文 |
| 关闭方式 | 左键点菜单项 / 点菜单外任意处 / Esc / 窗口 resize |

#### 5.7.2 实现要点

- 用 gpui-component 的 **ContextMenu / Popover** 挂到 tab 的 `on_right_click`；菜单开关是 Entity 的一个 `bool` 状态 + 位置 `(x, y)`；
- 每个 tab 在数据模型里带 `path: Option<PathBuf>` 与 `name: String`，`None` 时菜单项禁用（对应未保存文档）；
- 剪贴板用 gpui 平台层的 `cx.write_to_clipboard(text)`（内部走 Win32 `CF_UNICODETEXT`），复制成功给一条 toast 反馈（文案走 i18n）；
- 路径用 `std::path::PathBuf` 的规范形式（Windows 用 `\`），不做额外转义；
- 菜单文案 key：`tab.copyFullPath` / `tab.copyName`，与 §5.5 词条体系统一。

#### 5.7.3 与现有能力的关系

- 与 §5.3 的文件关联/右键「用烈火Markdown打开」是**两个不同位置的右键菜单**：那个在资源管理器里，这个在应用内标签栏上，互不冲突；
- 与 File → 打开最近文件共用同一份 tab 路径数据，不额外存状态。

---

### 5.8 ★ 界面结构与视图切换标签（本轮修订）

#### 5.8.1 层级结构

```
顶栏（全宽）：☰ 三字按钮 + 中间留白拖动区 + 最小化 / 最大化 / 关闭
├─ 左侧面板（全高）：Project / Outline 双 tab 共用一列
└─ 文档编辑框架（全高，与左侧面板左右并排）
   ├─ 文件标签栏：文档标签（带 × 关闭）+ 新建 + 【所见即所得 / 源码】视图标签
   ├─ 工具栏：格式按钮 + 语言 / 主题 / 设置
   └─ 编辑画布（WYSIWYG）或 源码编辑器
状态栏（全宽）
```

> 关键：文件标签栏与工具栏**属于右侧文档编辑框架内部**，不是全宽全局条；左侧面板自顶栏下方起与框架同高。

#### 5.8.2 本轮两处变更

| # | 变更 | 说明 |
|---|---|---|
| 1 | **移除标签栏右端「✎ 当前：所见即所得（直接在上编辑，看不到 # 与 **）」提示** | 该提示与视图标签信息重复，删除后不再有独立的模式文案元素；状态栏的模式指示保留 |
| 2 | **编辑框「所见即所得 / 源码」双标签移到标签栏右端** | 原位于工具栏下方、画布上方独占一行；现置于标签栏内右端（`margin-left: auto`），紧接「+」新建按钮之后，不再占用独立一行 |

#### 5.8.3 两类标签的分工（不变）

| 标签 | 位置 | 作用 |
|---|---|---|
| 文件标签（带 ×） | 标签栏左段 | 多文档切换、直接关闭 |
| 视图标签（所见即所得 / 源码） | 标签栏右段 | 同一文档的视图切换；选中「源码」显示 Markdown 原文 |

> 切换入口：点击视图标签、点击状态栏模式文字、Ctrl+/ 三者共用同一套 `setMode` 逻辑；切换时状态栏文字同步更新。工具栏右侧原「源码」分段按钮已由视图标签取代，`语言 / 主题 / 设置` 按钮保留。

---

## 六、风险与对策

| 风险 | 等级 | 对策 |
|---|---|---|
| gpui-markdown-editor 与 gpui-component 0.13.0 GPUI 版本不兼容 | 🔴 高 | 第一步 POC 验证；不兼容则锁内核对应组件版本，或自研块模型（另跟你确认） |
| 该内核是 git 依赖、未上 crates.io、许可待核实 | 🟠 中 | 锁 tag v0.3.0 + commit；核实许可证条款 |
| Mermaid 块渲染器扩展点缺失 | 🟠 中 | 按 §5.2 三路径；必要时轻量 fork |
| 59 种语言词条翻译量大、短期难全部完成 | 🟠 中 | 先完成主流语种，`en.yml` 为基准缺失自动回退；架构一次到位，词条可增量补全 |
| RTL 语言（阿拉伯/希伯来/波斯/乌尔都）布局镜像 | 🟠 中 | 单独做 RTL 布局开关并逐屏验证 |
| 中文 IME 光标/输入手感 | 🟠 中 | 内核声明支持 IME；实测中文连续输入、光标跳转、候选词 |
| 大文档（>1MB）块树性能 | 🟡 低 | 内核有投影缓存/bench；必要时分块虚拟化 |
| gpui-kit 与 component 版本配套写法不一 | 🟡 低 | cargo check 实测，锁定解析出的版本 |
| MSI 未签名 SmartScreen 提示 | 🟡 低 | 本机使用可忽略；后续可选 Trusted Signing |
| 设置项多、配置结构演进导致旧配置不兼容 | 🟡 低 | `schema_version` + 缺项补默认值 + 导入时校验 |
| 重启生效项改后当前会话行为不一致 | 🟠 中 | UI 明确「重启生效」标记 + 底部汇总提示，文档会话内保持旧值 |

---

## 七、实施路线（确认后执行）

1. **POC 三件事**：① gpui-kit/component 0.13 能否编译；② gpui-markdown-editor v0.3.0 能否与其共用同一 GPUI（含 IME）；③ Mermaid 块渲染路径可行性。
2. **骨架**：Cargo.toml 锁版本 + 空窗口 + 挂载 MarkdownEditor + `cargo run` 看到可编辑文档。
3. **P0 文档层**：io/无损保存/自动保存/多标签/菜单快捷键。
4. **P0 UI**：照 ui.html 还原——WYSIWYG 主视图 + 工具栏 + 大纲 + 状态栏 + 源码切换。
5. **P0 Mermaid**：按选定路径实现渲染块 + 缓存 + 降级。
6. **P0 多语言**：接入 rust-i18n + `locales/` 词条 + View→Language 切换 + 系统语言探测 + RTL 验证。
7. **P0 设置界面**：照 ui.html 的设置对话框还原——8 分类 + 搜索 + draft/应用/取消 + SettingsStore 持久化 + 重启标记 + 配置导入导出。
8. **P0 打包**：WiX MSI（名称 FireMarkdown / 烈火Markdown）+ 注册表关联 + 单实例。
9. Release 编译 → 你亲自测试 → 再决定 commit（按你的 SOP：改完不提交，等你发话）。

---

## 八、需要你拍板的问题

1. **名称已按你要求改为**：烈火Markdown / FireMarkdown，exe `firemarkdown.exe`，ProgID `FireMarkdown.md`——确认无误？
2. **界面语言**：按 OBS 的 59 种语种清单；词条先做中/英/日/德/法/西等主流语种，其余按模板补全；切换后**重启生效**、首次启动跟随系统语言——这样可以吗？
3. 主视图为 WYSIWYG 单视图（源码模式兜底）；双栏模式放 P2——沿用 v2 确认，OK？
4. 采用 **gpui-markdown-editor v0.3.0（git 依赖）** 作为内核、接受其许可与版本验证风险，OK 吗？
5. 安装包 **MSI**（名称 FireMarkdown）；打开方式右键+关联+快捷键+命令行四合一，OK 吗？
6. 默认主题：浅色为主 + 深色可切换，OK 吗？
7. **设置界面**：按 §5.6 的 8 个分类一次做全（含快捷键自定义、日志、文件关联等），改动先进草稿、「应用」才生效、重启项明确标注——这样可以吗？

> 你回复"开始实施"或逐条给意见后，我再写 Rust 代码。
