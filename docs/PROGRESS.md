# SpaceReclaimer — 构建进度

> 追踪实现进度。每完成一步在此打勾，避免上下文丢失后重复劳动。
>
> **当前主线是 Rust + GPUI 重写**（0.02 起），见下方「Rust 重写（0.02 → 0.06）」
> 一节。其上的「阶段」等章节是 **0.01 版 C# 实现的历史记录**，该实现在 0.06
> 已整体移除（`rules/*.rules.xml` 与 `Languages/*.xml` 保留继续用）。

## Rust 重写（0.02 → 0.06）

分 6 片把 C# 版的能力逐条搬回 Rust，每片都要求
`clippy -D warnings` + `cargo test --workspace` + release 构建 + PE 校验 + 真机实测。

- [x] ① `sr-core` 骨架：规则模型映射、路径解析器、加载校验器（0.02）
- [x] ② 护栏模块 1:1 迁移：保护区 / 排除项 / 用户目录边界 / `DeletablePath` 编译期红线（0.02）
- [x] ③ 展开 / 枚举 / 测量 / 护栏判定：**只读扫描接进 UI**（0.03）
- [x] ④ 清理：回收站删除 + 三态结果，`RecycleGuard` 预检/校验堵死「静默永久删除」（0.04）
- [x] ⑤ 官方处理器 + `IsApplicable` + 残留判据 + DOP / 进度节流（0.05）
- [x] ⑥ `sr-mock` 退役 · 清理接线 · 清单/图标/CVT1100 · 移除旧 C# · 发布 0.06

### 0.06 具体做了什么

- 规则数据源：`sr-mock`（假数据）→ `sr_core::rules::builtin`（`include_str!` 内嵌
  6 个 `rules/*.rules.xml`，`OnceLock` 解析一次，171 条，级别 4/61/91/15）。
  界面 crate 直接依赖 `sr-core`，冻结的界面契约 `types.rs` 形状未变。
- 清理接线：`data::clean_gate` 两道门（勾选且非空 → L3 二次确认）→
  `clean_ids_with_progress`（`std::thread::scope` + 原子取号，每线程独立 `Session`，
  DOP 与扫描同源）→ `apply_clean_outcome` 只扣减真正回收掉的量。
- L3 二次确认在 Rust 侧自建（旧 C# 无确认框）：顶栏「清理」→「确认清理 / 取消」。
- 资源编译：自写 `crates/sr-app/build.rs` 调 Windows SDK `rc.exe`，把
  `app.manifest`（`requireAdministrator` + permonitorv2 + longPathAware）、图标（6 档）
  与 VERSIONINFO（0.6.0）编进 exe。`.rc` 用 UTF-16LE + BOM 写，否则中文说明乱码。
- 修掉 CVT1100（RT_MANIFEST 重复）：不 fork gpui，改用 `gpui_platform_windows`
  （`default-features = false, features = ["d3d11"]`）并自己 `Application::with_platform`，
  清单只由本仓库提供一份。
- 无头清理测试：`crates/sr-ui/tests/clean_wiring.rs` 用假 `Recycler` 覆盖
  两道门 / 未知 id / 只扣真实回收量 5 个用例。
- 发布：tag `0.06` → https://github.com/fuzhengqu/SpaceReclaimer/releases/tag/0.06
  （无附件，与前几版一致：单请求体受限，`cargo build --release` 产物即 exe）。
  旧 C# 代码在独立提交 `9c5ae83`（「移除历史 C# 代码」）里删除，可整提交回滚。

## 阶段（0.01 版 C# 实现，0.06 已移除代码）

- [x] ① 项目骨架 + 研究报告迁移
- [x] ② 规则模型 / 护栏 / 加载校验器（src/Rules）
- [x] ③ 引擎（3 层护栏文件引擎 + 回收站 + 12→9 官方处理器 + 编排 + 报告）
- [x] ④ 规则集（rules/）— 73 基线全覆盖 + Win11 + 第三方 + 聊天办公 + AI + 卸载残留（171 条，0 错误 0 警告）
- [x] ⑤ WinUI 3 单页三栏 UI（src/App，unpackaged，VS MSBuild 构建通过）
- [x] ⑥ 测试 + VM 破坏性实测脚本（158 断言通过；10 项破坏性脚本已生成）
- [x] ⑦ 交付物（build-all.ps1 / README.md / coverage-matrix.md / rule-validation.md / protected-paths.md / dist 便携版）

## 第二轮功能增强（12 项需求）

- [x] P1 #3/#6 规则修正：删 `baseline-13`；重写 `baseline-18`（NCCorruptedAppXOnlineCleanup 只删已校验损坏包）；安装源 5 项降级为 L2「默认不勾」；新增 `UninstallSourceGuard`。
- [x] P2 #10 分类重构：`RuleCategory` 扩展（系统子类/应用子类）+ `RuleTopCategory` + `CategoryInfo`；规则重打标签；左栏改为「系统/应用 → 用途子类」两栏树（`NavNode`）+ 顶部「等级筛选」下拉 + 安全色标（L0 绿/L1 蓝/L2 黄/L3 红）。
- [x] P2 #2 按类三态全选（`NavNode.CheckedState` 三态，勾选向下传播）。
- [x] P2 #4/#9 三栏均可拖拽（`Thumb` 分隔条 + `DragDelta` 调整列宽）。
- [x] P2 #5 打开所在路径（详情栏按钮，解析规则路径宏并回退到最近存在的祖先目录）。
- [x] P2 #7 扫描总览：顶部总览条 + 每项体积/条目数/状态。
- [x] P2 #8 图标：类别字形 + 关键软件（微信/飞书/钉钉/QQ/浏览器/IDE/Office 等）内嵌字形。
- [x] P2 #11 WinUI：Mica 背景（`MicaBackdrop`）+ `ExtendsContentIntoTitleBar` 沉浸标题栏。
- [x] P4 #1 卸载残留清理（保守：仅厂商 cache/log 子目录；默认不勾）；三层生效：`ResidueRegistry`（20 应用注册表）+ `AppResidueCatalog` 三路「未安装」判定（注册表卸载键/Appx 目录/常见安装目录）+ 90 天陈旧判定；`ResidueFor` 规则仅在应用未安装时整体适用，`FileEngine.IsGuarded` 逐条二次防御；17 条 residue 规则（frag-06）已本地化至 6 语（各 171 条目，0 孤儿/0 空名/0 重复）。
- [x] P5 #12 性能优化（先基线基准，再并行扫描 + 减少重复 stat + 节流进度，给量化前后对比）。
  - 基准工具：`build/bench`（`srbench`，直接跑生产 `CleanOrchestrator.Scan`，多轮取中位数/p95）。
  - **实测（本机 16 逻辑核 / 32GB / 171 规则 / 整机扫描）**：中位数 `4714ms`（36.9 规则/秒，基线 `build/bench/baseline.json`）→ 并行后 `~2300–2560ms`（68–75 规则/秒，`opt3.json` / `final.json`），**约 1.8×–2.1× 提速**，发现字节/条目数完全一致（7.38 GB / 441 条），158 项安全不变量测试与多语言校验全绿。
  - 手段：① 规则间并行扫描（`Parallel.For`，DOP=逻辑核数上限 16，`SPACERECLAIMER_DOP` 可覆盖）；② 排除 glob 预编译为 `Regex`（`SafeMatcher`，消除逐条 `Regex.IsMatch` 编译）；③ 会话级目录体积测量缓存（`_measureCache`，重叠目录只递归统计一次）；④ 进度节流 ~20Hz（`ProgressThrottle`，避免 UI 线程被淹没）；⑤ 线程安全日志（`SessionResult.AddLog`）。
  - 清理（`Clean`）保持**串行**：删除进回收站 + 官方处理器需有序执行，不做并行。

## 收尾状态

- 一键构建 `build\build-all.ps1` 全链路通过：规则+引擎 → 校验报告 → 158 测试 → srcli → WinUI 应用（VS MSBuild）→ 便携版组装（`build\dist\SpaceReclaimer\`）。
- 便携版内容：`SpaceReclaimer.exe` + WinUI 运行时 + `rules\`（6 片段）+ `Languages\`（6 语）+ `cli\srcli.exe`。
- 多语言：zh-Hans/zh-Hant/en/ja/ru/fr 各 171 条规则 + 18 项 UI，校验器逐语种确认条目数一致（孤儿/空名/重复均为 0）。
- 重复规则治理：删除 frag-03 中与 frag-04 路径完全重复的 3 条第三方缓存规则（`tp-telegram-cits-cache`/`tp-discord-cache`/`tp-slack-cache`），保留 frag-04 更保守的 `chat-*`（Careful，默认不勾）为唯一权威条目；同步清理 6 语语言文件、`_src_*.tsv`、`_ref_en_for_translation.tsv`、`docs\rules-extract.tsv` 及历史的 `_translate_*_helper.ps1`。规则总数 174→171。
- ⏳ 待补：在真机 VM 上**执行** 10 项 `RequireBreakTest=true` 的破坏性实测（脚本已就绪，尚未运行）。
- ⏳ 待补：`baseline-17/33/36` 的官方路由可能仅清 0 字节（引擎侧官方处理器需补全），见 `build/vmtest/generated/README.md` 说明。

## 基线口径修正

- 上游 Data.xml 清理项实为 **73** 条（Level 0-3 且为 # 前缀 / 含 General 的清理项），
  先前记的「74」为口径误差；coverage-matrix 以 73 行为准。
- 本机 OS 版本：Windows 11 build 10.0.26300，SDK 可编译到 26H2。

## 交付物清单（Q22）

1. 便携版程序（unpackaged，单目录）
2. 完整规则集（rules/*.rules.xml）
3. 受保护路径白名单（Guardrails 内置）
4. 规则校验报告（rule-validation.md）
5. coverage-matrix.md（73 基线逐行 ✓）
6. README.md + 一键构建脚本（build/）


## 关键决策备忘

- 引擎裁撤 2 个 Dism++ 函数：DismCompactOs、DismHardLinkMerge（功能由「被取代组件/过期驱动」覆盖）。
- 删除默认进回收站，可恢复。
- L0/L1 默认勾选；L2/L3 默认不勾；L3 必须带 Warning。
- 聊天/办公类规则必须 `CacheOnly=true`（白名单式）。
- 受保护系统根（WinSxS / Installer / Package Cache / SoftwareDistribution 等）不得普通文件删除，必须走官方 API。
