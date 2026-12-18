# 中间产物的定义和存放位置
- ai设计文档、编译代码所生产的脚本等。
# 提交代码注意事项
- 不提交tmp 和tmp 目录下文件。
- 提交代码要用英文，提交代码要以评审方式提交。
- 要用ssh 方式提交。
## 提交信息规范（Conventional Commits）

所有 commit message 必须遵循 Conventional Commits 1.0.0：

<type>(<scope>): <subject>

### 允许的 type（不在此列表中的 type 一律不允许使用）
- feat: 新增功能（用户可感知的新能力）
- fix: 修复缺陷
- docs: 仅文档、注释变更（注意是 docs，不是 doc）
- style: 仅格式调整，不影响逻辑
- refactor: 重构，行为不变
- perf: 性能优化
- test: 测试相关
- build: 构建系统或依赖变更
- ci: CI 配置或脚本
- chore: 其他杂务
- revert: 回滚既有提交

### 判定规则
- 改动同时包含功能与修复时，按"主要意图"选择 type，不要把多个 type 拼在一起。
- 不确定选 feat 还是 refactor 时：外部行为有变化用 feat，无变化用 refactor。
- 破坏性变更在 type 后加 `!`，并在 footer 写 `BREAKING CHANGE: <说明>`。
- 一次提交只做一件事；无关改动拆成多个 commit。

### 书写要求
- subject 用祈使句，不加句号，长度 ≤ 50 字符。
- scope 用模块名，小写，例如 feat(auth)、fix(mqtt)。
- 禁止 `update`、`修改`、`fix bug` 这类无信息量的 subject。

### 正例
feat(kcp): 支持快速重传配置
fix(otel): 修复 span 链路 ID 丢失
docs: 补充 OTLP Collector 部署说明
refactor(voice)!: 移除旧版变声接口

BREAKING CHANGE: 删除 VoiceEngine.setPitch 方法

### 反例
update code              # 缺 type
feat: 修了个 bug          # 语义与 type 不符
feat: 新增功能，顺便改了点格式  # 混入无关改动
