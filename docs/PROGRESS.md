# SpaceReclaimer — 构建进度

> 追踪实现进度。每完成一步在此打勾，避免上下文丢失后重复劳动。
> 当前主线为 **Rust + GPUI**，全部交付物在本仓库内自洽。

## 能力清单（Rust / GPUI）

每片都要求 `clippy -D warnings` + `cargo test --workspace` + release 构建 + PE 校验 + 真机实测。

- [x] ① `sr-core` 骨架：规则模型映射、路径解析器、加载校验器
- [x] ② 护栏模块：保护区 / 排除项 / 用户目录边界 / `DeletablePath` 编译期红线
- [x] ③ 展开 / 枚举 / 测量 / 护栏判定：**只读扫描接进 UI**
- [x] ④ 清理：回收站删除 + 三态结果，`RecycleGuard` 预检/校验堵死「静默永久删除」
- [x] ⑤ 官方处理器 + `IsApplicable` + 残留判据 + DOP / 进度节流
- [x] ⑥ 规则内嵌 · 清理接线 · 清单/图标 · 单 exe 绿色发布

### 当前实现要点

- **规则数据源**：`sr_core::rules::builtin`（`include_str!` 内嵌 6 个
  `rules/*.rules.xml`，`OnceLock` 解析一次，170 条，级别 3/60/91/16）。
  界面 crate 直接依赖 `sr-core`，冻结的界面契约 `types.rs` 形状稳定。
- **清理接线**：`data::clean_gate` 两道门（勾选且非空 → L3 二次确认）→
  `clean_ids_with_progress`（`std::thread::scope` + 原子取号，每线程独立 `Session`，
  DOP 与扫描同源）→ `apply_clean_outcome` 只扣减真正回收掉的量。
- **L3 二次确认**：顶栏「清理」→「确认清理 / 取消」，未确认不动任何文件。
- **资源编译**：自写 `crates/sr-app/build.rs` 调 Windows SDK `rc.exe`，把
  `app.manifest`（`requireAdministrator` + permonitorv2 + longPathAware）、图标（6 档）
  与 VERSIONINFO（0.5.0）编进 exe。`.rc` 用 UTF-16LE + BOM 写，否则中文说明乱码。
- **WinUI 风格自绘滚动条**：gpui 没有内建 Scrollbar，`overflow_y_scroll` 只响应滚轮不画滚动条。
  `widgets::v_scrollbar` + `ScrollControl` 用 `canvas` 在滚动区右侧叠加短胶囊滑块
  （`ScrollHandle` + `.track_scroll`），三态显示：默认隐藏 → 指针进入滚动区显示 3px
  半透明细条 → 指针到滚动条列 / 按住滑块 / 拖动中变为 6px 深色粗条（拖出滚动区仍保持）。
  不画整列悬停底色 / 轨道填充；滑块长度恒在 28–56 px（且不超过可见高 28%），
  不随视口比例拉长；支持拖动与点击轨道定位；内容不溢出时自动隐藏。
  规则列表、底部结果面板、详情面板中段均已接入。
- **详情面板**：标题行 + 字段 + 打开位置按钮放进可滚动中段（右侧自绘滚动条），
  底部永久删除说明与 L3 警示固定不滚；「产生原因 / 清理影响 / 路径」等字段自动换行
  完整显示（不再省略号截断）；行名与详情标题仍单行截断，悬停显示 `TextTooltip` 完整文本。
- **清单唯一来源**：使用 `gpui_platform_windows`
  （`default-features = false, features = ["d3d11"]`）并自己 `Application::with_platform`，
  清单只由本仓库提供一份（避免 RT_MANIFEST 重复）。
- **无头清理测试**：`crates/sr-ui/tests/clean_wiring.rs` 用假 `Recycler` 覆盖
  两道门 / 未知 id / 只扣真实回收量 5 个用例。

## 规则集

- 170 条（覆盖 Dism++ 基线 72/73）：L0=3 / L1=60 / L2=91 / L3=16。
- 多语言：zh-Hans/zh-Hant/en/ja/ru/fr 各 170 条规则 + 18 项 UI，校验器逐语种确认
  条目数一致（孤儿/空名/重复均为 0）。
- 聊天/办公类规则必须 `CacheOnly=true`（白名单式）。
- 重复规则治理：`chat-*`（Careful，默认不勾）为唯一权威条目。

## 关键决策备忘

- 引擎裁撤 2 个 Dism++ 函数：DismCompactOs、DismHardLinkMerge（功能由「被取代组件/过期驱动」覆盖）。
- **红线裁撤 1 条上游规则**：`#64 苹果 iTunes 备份`（路径 `%AppData%\Apple Computer\MobileSync\Backup\` 属 iPhone 备份，含通讯录/照片/短信等**真实用户数据**）——按「绝不删除用户数据」红线整条移除，宁可漏清绝不错清。Dism++ 覆盖口径由 73/73 变为 **72/73**。
- **逐条安全审计**：170 条规则全部逐条审计，产出 `docs/rule-safety-audit.md`（判定：安全 / 需加固 / 已加固 + 三层护栏依据）。
- 删除默认进回收站，可恢复。
- L0/L1 默认勾选；L2/L3 默认不勾；L3 必须带 Warning。
- 受保护系统根（WinSxS / Installer / Package Cache / SoftwareDistribution 等）不得普通文件删除，必须走官方 API。
- 回收站不可用时失败而非永久删除：宁可留着用户手动处理，也不冒「删了找不回」的风险。

## 本机环境口径

- OS：Windows 11 build 10.0.26300，SDK 可编译到 26H2；rustc 1.100.1 / `x86_64-pc-windows-msvc` / edition 2024。
- 实测扫描耗时：顺序 ~175–180s，并行（dop=16）~88–104s。
