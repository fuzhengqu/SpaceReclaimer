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
  `rules/*.rules.xml`，`OnceLock` 解析一次，171 条，级别 4/61/91/15）。
  界面 crate 直接依赖 `sr-core`，冻结的界面契约 `types.rs` 形状稳定。
- **清理接线**：`data::clean_gate` 两道门（勾选且非空 → L3 二次确认）→
  `clean_ids_with_progress`（`std::thread::scope` + 原子取号，每线程独立 `Session`，
  DOP 与扫描同源）→ `apply_clean_outcome` 只扣减真正回收掉的量。
- **L3 二次确认**：顶栏「清理」→「确认清理 / 取消」，未确认不动任何文件。
- **资源编译**：自写 `crates/sr-app/build.rs` 调 Windows SDK `rc.exe`，把
  `app.manifest`（`requireAdministrator` + permonitorv2 + longPathAware）、图标（6 档）
  与 VERSIONINFO（0.1.0）编进 exe。`.rc` 用 UTF-16LE + BOM 写，否则中文说明乱码。
- **清单唯一来源**：使用 `gpui_platform_windows`
  （`default-features = false, features = ["d3d11"]`）并自己 `Application::with_platform`，
  清单只由本仓库提供一份（避免 RT_MANIFEST 重复）。
- **无头清理测试**：`crates/sr-ui/tests/clean_wiring.rs` 用假 `Recycler` 覆盖
  两道门 / 未知 id / 只扣真实回收量 5 个用例。

## 规则集

- 171 条（覆盖 Dism++ 基线 73/73）：L0=4 / L1=61 / L2=91 / L3=15。
- 多语言：zh-Hans/zh-Hant/en/ja/ru/fr 各 171 条规则 + 18 项 UI，校验器逐语种确认
  条目数一致（孤儿/空名/重复均为 0）。
- 聊天/办公类规则必须 `CacheOnly=true`（白名单式）。
- 重复规则治理：`chat-*`（Careful，默认不勾）为唯一权威条目。

## 关键决策备忘

- 引擎裁撤 2 个 Dism++ 函数：DismCompactOs、DismHardLinkMerge（功能由「被取代组件/过期驱动」覆盖）。
- 删除默认进回收站，可恢复。
- L0/L1 默认勾选；L2/L3 默认不勾；L3 必须带 Warning。
- 受保护系统根（WinSxS / Installer / Package Cache / SoftwareDistribution 等）不得普通文件删除，必须走官方 API。
- 回收站不可用时失败而非永久删除：宁可留着用户手动处理，也不冒「删了找不回」的风险。

## 本机环境口径

- OS：Windows 11 build 10.0.26300，SDK 可编译到 26H2；rustc 1.100.1 / `x86_64-pc-windows-msvc` / edition 2024。
- 实测扫描耗时：顺序 ~175–180s，并行（dop=16）~88–104s。
