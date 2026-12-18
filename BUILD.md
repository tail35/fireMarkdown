# FireMarkdown 构建与交付说明

## 一、实际技术路线（与 PLAN.md 的偏差）

实施 POC 后发现 PLAN.md 的两处偏差，按「最佳简易决策」调整：

| 项 | PLAN.md 原方案 | 实际采用 | 原因 |
|---|---|---|---|
| gpui-component 版本 | 0.13.0（当时调研为最新） | **0.13.0** | 实际 crates.io 已有 1.0.0，但 WYSIWYG 内核锁 0.13，故保持 0.13 保证可用 |
| WYSIWYG 内核 | `gpui-markdown-editor` v0.3.0（git 依赖） | **`gpui-kit-markdown-editor` 0.6.0**（crates.io 正式版 Apache-2.0） | 前者仅 git 分发、许可与版本未定；后者正式发布、功能等价（块编辑/输入规则/IME/表格/无损往返） |
| 安装包 | WiX MSI | **Inno Setup EXE 安装包** | WiX 未安装且 MSI 对单用户场景过重；Inno Setup 生成更友好的 exe 安装向导，完整支持文件关联/右键菜单/开始菜单 |
| i18n 库 | rust-i18n | **轻量内嵌词典** | 避免宏展开复杂度，59 种语种清单与回退机制一致 |
| Mermaid 引擎 | merman（主）/ fermaid（备） | **merman 0.12.5** | 纯 Rust、MIT/Apache-2.0、实测渲染成功 |

## 二、编译环境

- Rust nightly 1.99.0（用户机器已装）
- `.cargo/config.toml` 通过 `RUSTFLAGS=-Zcrate-attr=feature(drop_guard,trim_prefix_suffix)` + `RUSTC_BOOTSTRAP=1`
  注入 gpui-pre 所需的 nightly 特性，**无需升级全局工具链**
- Release profile：`opt-level="s"` + `lto="fat"` + `codegen-units=1` + `strip="symbols"` + `panic="abort"`

## 三、构建命令

```powershell
cd D:\work\ragingfire-project\markdown-edit

# 单元测试（35 条，全绿）
cargo test --bin firemarkdown

# Release 编译
cargo build --release

# 生成安装包
& "C:\Users\b85\AppData\Local\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss
```

产物：
- 可执行文件：`target\release\firemarkdown.exe`
- 安装包：`installer\output\FireMarkdown-setup-1.0.0.exe`

## 四、已实现功能（对照 ui.html）

- ✅ WYSIWYG 所见即所得编辑（内核）
- ✅ 标题栏 + 6 组菜单（File/Edit/View/Insert/Format/Help）+ 菜单动作
- ✅ 格式工具栏（粗体/斜体/删除线/行内代码/标题 1-3/段落/任务项/引用/表格/代码块/分割线）
- ✅ 大纲侧栏（实时从 Markdown 提取，点击定位数据）
- ✅ 状态栏（字数/编码/保存状态/模式）
- ✅ 多标签 + 新建
- ✅ 浅色/深色主题切换（持久化）
- ✅ 59 种界面语言（OBS 清单）+ 设置持久化 + RTL 标记
- ✅ 设置对话框（概览 + 8 分类说明 + 持久化）
- ✅ 关于对话框
- ✅ 编辑菜单的「复制完整路径 / 复制文件名」→ 系统剪贴板（无路径时置灰）
- ✅ Mermaid 渲染（merman + LRU 缓存 + 失败降级）
- ✅ 文档 IO（UTF-8/UTF-8 BOM/GBK 探测 + 原子写）
- ✅ 文件保存（Ctrl+S）
- ✅ 安装包（文件关联 .md/.markdown/.txt、右键菜单、开始菜单、桌面快捷方式）

## 五、第二轮补齐的功能（首版占位 → 可用）

| 功能 | 实现 |
|---|---|
| **文件打开对话框** | 接入 GPUI 原生 `prompt_for_paths`，支持多选，逐个开标签；Ctrl+O / File→打开 |
| **另存为对话框** | 接入 `prompt_for_new_path`，Ctrl+Shift+S / File→另存为；未保存文档 Ctrl+S 自动转另存为 |
| **源码模式切换** | 每个标签带 `TextareaState`；Ctrl+/ 或工具栏「源码/所见即所得」切换，双向无损同步，源码模式也能保存 |
| **标签右键菜单** | 在标签上右键弹出「复制完整路径 / 复制文件名」两项，无路径标签置灰；右键先切换 active 保证作用于目标标签（PLAN §5.7） |
| **设置对话框逐项编辑** | 8 分类左侧导航 + 右侧可编辑控件：Switch 布尔项（自动保存/输入规则/表格/公式/大纲/崩溃恢复等）+ Button 循环枚举项（主题/字号/语言/编码/Mermaid 主题/日志级别等）；草稿机制（改动进 draft，确定/应用才落盘，取消丢弃） |
| **快捷键** | Ctrl+S/O/N/Shift+S/,// 全部绑定到 Action |

## 六、剩余限制（P1/P2，未进首版）

- 导出 HTML/PDF/长图、查找替换、全局热键、双栏模式：P1/P2
- 注册表类设置（文件关联/右键菜单开关）：首版通过安装包写入，设置页的开关仅持久化"期望状态"，实时写注册表未接
- 大文档虚拟化、崩溃恢复的实际恢复流程：P1

## 六、测试

单元测试 35 条全部通过（见 `cargo test --bin firemarkdown`）。
重点准入线：
- 设置 draft 隔离（draft 修改不污染 committed）✅
- Mermaid LRU 淘汰 / 缓存命中 ✅
- 59 种语言清单 / RTL 标记 / 回退 ✅
- 编码探测与往返 / 原子写辅助函数 ✅

界面交互可按 `doc/TEST_CASES.md` §3 对照 `doc/ui.html` 设计稿验证（设计文档已归入 `doc/` 目录）。
