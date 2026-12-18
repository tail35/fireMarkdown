"""UI 契约自动检测：把 PLAN.md §5.8 与 doc/ui.html 的结构要求
逐项对照 doc/ui.html 与 src/main.rs，输出仍有差异的清单。

用法：python tests/check_ui_contract.py
退出码：0 = 全部一致；1 = 存在差异。
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UI = (ROOT / "doc" / "ui.html").read_text(encoding="utf-8")
PLAN = (ROOT / "doc" / "PLAN.md").read_text(encoding="utf-8")
RS = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")


def has(text, pattern):
    return re.search(pattern, text, re.S) is not None


# (编号, 要求, ui.html 检查, Rust 检查)
CONTRACT = [
    ("C1", "顶栏：☰ + 中间留白拖动区 + 最小化/最大化/关闭",
     lambda: has(UI, r'class="hamburger"') and has(UI, r'class="titlebar-drag"')
             and all(f'data-win="{k}"' in UI for k in ("min", "max", "close")),
     lambda: 'render_title_bar' in RS and 'WindowControlArea::Drag' in RS
             and all(f'WindowControlArea::{k}' in RS for k in ("Min", "Max", "Close"))),

    ("C2", "顶栏下即左右布局：左侧面板与右侧文档编辑框架并排同高",
     lambda: has(UI, r'<div class="main">[\s\S]*?class="sidebar"[\s\S]*?class="editor-frame"'),
     lambda: 'render_sidebar(cx, border)' in RS and 'render_editor_frame(' in RS
             and has(RS, r'\.child\(self\.render_sidebar[\s\S]{0,200}\.child\(self\.render_editor_frame')),

    ("C3", "文档编辑框架内含 文件标签栏 / 工具栏 / 编辑画布",
     lambda: has(UI, r'<div class="editor-frame">[\s\S]*?class="tabbar"[\s\S]*?class="toolbar"[\s\S]*?class="stage"'),
     lambda: has(RS, r'fn render_editor_frame[\s\S]*?render_tab_bar[\s\S]*?render_toolbar[\s\S]*?flex_1\(\)')),

    ("C4", "标签栏右端有 所见即所得 / 源码 视图标签",
     lambda: has(UI, r'class="tabbar"[^>]*>[\s\S]*?id="viewTabs"[\s\S]*?data-mode="wysiwyg"[\s\S]*?data-mode="source"'),
     lambda: has(RS, r'fn render_tab_bar[\s\S]*?render_view_tabs')
             and '"所见即所得"' in RS and '"源码"' in RS and 'render_view_tabs(' in RS),

    ("C5", "标签栏右端无「✎ 当前…」模式提示",
     lambda: 'mode-tip' not in UI and 'modeLabel' not in UI,
     lambda: 'mode-tip' not in RS and 'modeLabel' not in RS),

    ("C6", "工具栏无源码按钮（由视图标签取代）",
     lambda: 'id="modeSeg"' not in UI,
     lambda: '"tb-source"' not in RS),

    ("C7", "工具栏保留 语言 / 主题 / 设置 入口",
     lambda: all(k in UI for k in ('id="langBtn"', 'id="themeBtn"', 'id="settingsBtn"')),
     lambda: all(k in RS for k in ('"tb-theme"', '"tb-lang"', '"tb-settings"'))),

    ("C8", "状态栏模式文字跟随切换且可点击",
     lambda: 'id="modeStatus"' in UI and 'modeStatus' in UI,
     lambda: '"mode-status"' in RS and has(RS, r'fn render_status[\s\S]*?source_mode[\s\S]*?on_click')),

    ("C9", "每个文件标签带 × 关闭按钮，直接关闭",
     lambda: 'class="x"' in UI and "closest('.x')" in UI,
     lambda: 'fn close_tab' in RS and '"×"' in RS),

    ("C10", "左侧面板 Project / Outline 双 tab 共用一列",
     lambda: 'id="sideTabs"' in UI and 'id="paneProject"' in UI and 'id="paneOutline"' in UI,
     lambda: '"side-project"' in RS and '"side-outline"' in RS and 'render_project_tree' in RS),

    ("C11", "两类标签分工：切换共用 setMode / 同源模式逻辑",
     lambda: 'function setMode' in UI and "$$('#viewTabs .view-tab')" in UI,
     lambda: 'enter_source_mode' in RS and 'exit_source_mode' in RS),

    ("C12", "PLAN.md §5.8 记录了本轮界面结构",
     lambda: True,
     lambda: '### 5.8' in PLAN and '视图切换标签' in PLAN),
]


def html_structure_checks():
    """HTML 静态校验：标签配平、无重复 ID、JS 语法（交给 node 另跑）。"""
    issues = []
    for tag in ("div", "aside", "button", "span"):
        opens = len(re.findall(r"<" + tag + r"[ >]", UI))
        closes = len(re.findall(r"</" + tag + r">", UI))
        if opens != closes:
            issues.append(f"HTML 标签 {tag} 不配平：{opens} 开 / {closes} 闭")
    ids = re.findall(r'id="([^"]+)"', UI)
    dup = sorted({k for k in ids if ids.count(k) > 1})
    if dup:
        issues.append("重复 ID：" + ", ".join(dup))
    return issues


# 范围差异：PLAN.md / ui.html 中存在、但 Rust 首版未落地的项（P1/P2 或演示交互）
# 这些不计入契约失败，仅如实列出「还不一样」的地方。
SCOPE_GAPS = [
    ("Mermaid 图块嵌入 WYSIWYG 画布", 'class="mermaid', 'mermaid::render_with_cache'),
    ("导出 HTML / PDF / 长图", 'data-act="导出"', 'export::'),
    ("查找 / 替换面板", 'data-act="查找"', 'fn find_replace'),
    ("全局热键唤起", '全局热键', 'RegisterHotKey'),
    ("崩溃恢复实际流程", '崩溃恢复', 'fn recover_crash'),
    ("双栏模式（P2）", '双栏模式', 'fn dual_pane'),
    ("块手柄拖拽/折叠（设计稿演示）", 'class="handle"', 'fn move_block'),
]


def scope_report():
    found = []
    for name, ui_marker, rs_marker in SCOPE_GAPS:
        in_ui = ui_marker in UI or ui_marker in PLAN
        in_rs = rs_marker in RS
        if in_ui and not in_rs:
            found.append(name)
    return found


def main():
    print("=" * 72)
    print("UI 契约检测：PLAN.md §5.8 + doc/ui.html  →  doc/ui.html / src/main.rs")
    print("=" * 72)
    diffs = []
    for code, desc, ui_check, rs_check in CONTRACT:
        try:
            ui_ok, rs_ok = bool(ui_check()), bool(rs_check())
        except Exception as exc:  # noqa: BLE001
            ui_ok, rs_ok = False, False
            desc += f" (检测异常 {exc})"
        mark = "OK  " if (ui_ok and rs_ok) else "DIFF"
        print(f"[{mark}] {code} {desc}")
        print(f"        ui.html: {'通过' if ui_ok else '不符'} | src/main.rs: {'通过' if rs_ok else '不符'}")
        if not (ui_ok and rs_ok):
            diffs.append((code, desc, ui_ok, rs_ok))

    print("-" * 72)
    issues = html_structure_checks()
    if issues:
        print("HTML 静态校验：")
        for i in issues:
            print("  ! " + i)
    else:
        print("HTML 静态校验：标签配平、无重复 ID  [OK]")

    gaps = scope_report()
    if gaps:
        print("范围差异（设计稿/方案有、Rust 首版未落地，属 P1/P2 或演示交互）：")
        for g in gaps:
            print(f"  - {g}")
    else:
        print("范围差异：无")

    print("-" * 72)
    if diffs:
        print(f"仍有 {len(diffs)} 项不一致：")
        for code, desc, ui_ok, rs_ok in diffs:
            side = "ui.html" if not ui_ok else "src/main.rs"
            if not ui_ok and not rs_ok:
                side = "两边"
            print(f"  - {code} {desc}  →  {side}")
        return 1
    print("结论：设计稿、方案文档与 Rust 代码在以上契约项上全部一致。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
