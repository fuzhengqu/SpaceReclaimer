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
- [x] ⑦ 0.07：L3 行内二次勾选确认 · 移除安装源依赖项 14 条 · 国内 AI 应用与编码 Agent 宿主缓存支持（frag-07）
- [x] ⑧ 0.08：Dism++ 风格视觉（配色层次 + 强调色阶 + 行语义色带）· 逐条确认弹窗 + 安全项汇总 · 「不再询问此规则」本地记忆
- [x] ⑨ 0.09：实测反馈三修复（拆 `size_bytes==0` 双重入口拦截 · 整行强调色 · 勾选 L3 即弹确认）· 视觉/弹窗二修（琥珀强调色 · Dism++ 单按钮弹窗「确认即永久记住」）· 弹窗三修（Dism++ 原图两按钮排版 · 名称/原因改真实数据字段修 `???`）
- [x] ⑩ 0.1：弹窗按钮顺序（确定左 / 取消右）· 所有 L3 每次勾都逐条确认（勾单条 / 勾分类统一队列）· 勾选状态持久化（含取消勾，启动即预勾）· 主色回到系统蓝 + L3 红底 · 契约解冻采用 sr-core 真实 13 分类两级导航

### 当前实现要点

- **规则数据源**：`sr_core::rules::builtin`（`include_str!` 内嵌 7 个
  `rules/*.rules.xml`，`OnceLock` 解析一次，167 条，级别 2/64/85/16）。
  界面 crate 直接依赖 `sr-core`，冻结的界面契约 `types.rs` 形状稳定。
- **清理接线**：`data::clean_gate` 单道门（勾选且非空 → `Proceed`）→
  `clean_ids_with_progress`（`std::thread::scope` + 原子取号，每线程独立 `Session`，
  DOP 与扫描同源）→ `apply_clean_outcome` 只扣减真正回收掉的量。
- **0.09 · 实测反馈三修复**（0.08 真机反馈）：
  1. **弹窗不出现**——真凶是 `size_bytes == 0` 的双重入口拦截：`clean_gate`
     只认 `size_bytes > 0`，行尺寸全为 0 时直接显示「无可清理」并返回，永不建
     `ConfirmFlow`；且 `ConfirmFlow::build` 也对 `size_bytes == 0` 做 `continue`，
     队列空 → `next_step()` 返回 `Nothing` → 渲染为空 `div`。**两处门槛全拆**：
     `clean_gate` 与 `ConfirmFlow::build` 改为**只看勾选**，`size_bytes` 仅用于显示。
  2. **整行强调色**——原来 `row_band` 只画 3px 左竖线，行底仍浅色。现 `rule_list::row`
     整行 `theme.row_tint(level)` 底色：**只有 L3** 给强调底色（悬停保持），
     L0/L1/L2 全素（连 3px 色带一并去掉）。勾选框 / 图标 / 风险标记 / 次要文字均有
     `_tinted` 变体跟随前景色。
  3. **勾选 L3 即弹确认**——`toggle_row` 拦截：勾上未确认的 L3 时**先不置 `Checked`**，
     挂起 `pending_check` 并弹单条确认窗（`ConfirmFlow::for_single_l3`）；点「允许清理」
     才真勾上并记入 `session_confirmed`（点 × / 遮罩 / Esc 保持未勾选）。点「清理」不再对
     同一轮里已当场确认过的 L3 重复弹窗（`ConfirmFlow::build` 读 `session_confirmed`）。
- **0.09 · 视觉/弹窗二修**（0.09 首轮真机反馈）：
  1. **强调色改琥珀**——首轮 L3 整行是「饱和红底 + 白字」太深，改成**琥珀黄底 + 深字**：
     底 `theme.status_risky()`（`warn`=`0xC98A1E`），字 `theme.risky_fg()`（`0x8A5A10`），
     `row_tint_fg_muted()` 同系深琥珀降透明。风险项标题条、勾选实心块一并走琥珀。
  2. **弹窗完全对齐 Dism++**——删「以后不再询问此规则」勾选框、删「跳过此项」，
     弹窗只剩**一个**「允许清理」按钮；退出靠右上 × / 点遮罩 / Esc（整轮不清，等同取消）。
- **0.09 · 弹窗三修**（0.09 二轮真机反馈）：
  1. **提示语改单条式**——原「以下项目，请逐条确认」（多条目文案）用在一次只问一条的
     L3 弹窗上语义不对；改为 Dism++ 原图结构：标题「温馨提示」+「关于「<规则名>」的警告：」
     + 产生原因 +「您确定要清理么？」。
  2. **修 `???`**——名称/原因原走 `rule.<id>.name` / `rule.<id>.reason` 两个**不存在**的
     i18n 键（缺键回落到 `?`），改为读真实数据字段：名称 ← `RuleRow.title`、
     说明 ← `RuleRow.generated_by`（与详情面板「产生原因」同源）。
  3. **照原图重排版**——删位置/占用信息块（`info_row`）、删「第 x / y 项」；
     底部改**两个按钮**：「确定」（主按钮 `confirm-accept` → `confirm_accept`）+
     「取消」（幽灵按钮 `confirm-cancel` → `cancel_confirm`）。标题色由 `status_risky()`
     改 `theme.text`（普通深色，对齐原图）。×/遮罩/Esc 仍走 `cancel_confirm`（整轮不清）。
     i18n 六语言：改 `confirm.l3_title`=温馨提示、新增 `confirm.l3_warn_prefix`/`l3_ask`/`cancel`，
     删弃用的 `confirm.l3_body` 及孤儿键 `confirm.row_risk`/`row_path`/`row_size`/`item_of`。
- **0.1 · 四项用户反馈 + 契约解冻**（0.1 真机反馈，一次性发版）：
  1. **弹窗按钮顺序**——L3 确认弹窗底部对调：**确定（`confirm-accept`）左、取消（`confirm-cancel`）右**
     （`safe_dialog` 单按钮不动）。
  2. **勾选即逐条确认（所有 L3 每次勾都弹）**——`toggle_row` 勾单条 L3、
     `toggle_category` 勾整个分类，统一走 `ConfirmFlow::for_l3_ids`（取代 `for_single_l3`）：
     勾分类按 `state.rules` 列表顺序把该分类下 L3 收进 `pending_queue: VecDeque<usize>`，
     一条条弹，中途取消即整轮停止（已确认的保留）。`confirm_accept` 按 **id 校验**逐条推进
     （防行号漂移），`cancel_confirm` 清队。非 L3 / 已豁免 L3 直接勾选并落盘。
  3. **勾选状态持久化（含取消勾）**——`confirm_memory.rs` 由 `BTreeSet` 升级为
     **`BTreeMap<id, bool>`**（是否勾选），覆盖 **所有级别** L0/L1/L2/L3：
     新格式 `{"checked":{...}}`；旧格式 `{"remembered":[...]}` 向后兼容、一律视为**已勾选（true）**。
     `AppView::apply_saved_selection` 在**启动构造后 + 扫描完成后**各调一次：记 `true` 的行勾上、
     记 `false` 的行不勾、无记录不动（取代旧 `autocheck_remembered_l3`，预勾不依赖扫描）。
  4. **配色**——**主色回到系统蓝**（`accent`=`0x0078D4`），风险才用黄/红；**L3 整行底色改红**
     （浅红底 `danger_tint`=`#FBE4E2` + 深红字 `danger_fg`=`#9E2B26`，Dism++ 同款）；
     弹窗标题色条与警告 ⚠ 图标改 `danger_fg`，主按钮由琥珀 `warn` 改蓝 `accent`。
  5. **契约解冻 · 真实分类**——正式解冻 `sr-ui/src/types.rs`：采用 `sr-core` 已有 **13 个真实分类**
     （`Obsolete`/`System`/`OldVersionBackup`/`Win11`/`DriverCache`/`ChatOffice`/`AiAgent`/`DevTools`/
     `Browser`/`OfficeCollab`/`Media`/`Security`/`ThirdParty`），导航改**两级分组：系统 / 应用**
     （`TopCategory`）。`sr-core::category::ui_category_key` 输出 13 细 key；`data::category_from_key`
     兼容旧 5 桶 key；`theme` 13 色、`widgets` 13 图标、`i18n` 6 语言全替换为新 nav 键 + 组名。
- **0.09 · 记忆语义**：记忆 = **「确认即永久记住」**——点一次「允许清理」即把该规则 id
  写进 `confirm_remember.json`（无需额外勾选）；**0.1 起该 `autocheck_remembered_l3` 被
  `apply_saved_selection` 取代**（见上，覆盖所有级别且含取消勾），但仍照常显示整行强调底色 +
  「已按记忆自动选中」小标注（`AppView::remembered_auto`），用户可手动取消（安全阀：手动碰过即移除标注）。
- **0.09 · 逐条确认弹窗**：顶栏「清理」不再直接动手，而是先建 `ConfirmFlow`
  （`confirm_dialog.rs`）。危险项（L3）**每条一个模态弹窗**（位置 `x/y`），
  安全项（L0/L1/L2）合并成一个汇总确认框；L3 弹窗为「温馨提示」两按钮式
  （「确定」= 允许清理并永久记住，「取消」= 整轮不清，见 0.09 · 弹窗三修），
  允许即永久记住，写盘 `%LOCALAPPDATA%\SpaceReclaimer\confirm_remember.json`
  （`confirm_memory.rs`，手写最小 JSON，无新依赖），坏 JSON / 读失败一律静默降级为
  「无记忆」，绝不阻断清理。记忆命中的 L3 直放清单，不入弹窗。原行内二次点击 chip
  （`list.l3_pending`）已移除。
- **0.08 · Dism++ 风格视觉**：`theme.rs` 新增表面分层（`sunken`/`card_bg`）、
  `border_strong`、完整强调色阶（`accent_hover`/`accent_active`/`accent_fg`/`accent_tint`）、
  语义前景/底色对（`ok_fg`/`risky_fg`/`danger_fg` + `ok_tint`/`risky_tint`/`danger_tint`）。
  规则列表左侧新增语义色带 `theme.row_band(level)`（`band_w`=3px，L0 无色带），
  详情面板 L3 警示改为 `danger_tint` 底色 + `status_danger` 描边的圆角 callout，
  清理按钮用 `accent_hover`/`accent_active` 三态。
- **资源编译**：自写 `crates/sr-app/build.rs` 调 Windows SDK `rc.exe`，把
  `app.manifest`（`requireAdministrator` + permonitorv2 + longPathAware）、图标（6 档）
  与 VERSIONINFO（0.9.0）编进 exe。`.rc` 用 UTF-16LE + BOM 写，否则中文说明乱码。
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
  门禁 / 未知 id / 只扣真实回收量 4 个用例；
  `crates/sr-ui/tests/confirm_flow.rs` 12 个用例覆盖 L3 跳过不入清单 / 允许才入 /
  记忆命中直放 / 本会话已确认不重复问 / 0 B 已勾选仍弹窗 / 安全项汇总 / 记忆 JSON 往返 /
  坏 JSON 降级 / 转义往返。

## 规则集

- 167 条（覆盖 Dism++ 基线 55/70 可覆盖项）：L0=2 / L1=64 / L2=85 / L3=16。
- 多语言：zh-Hans/zh-Hant/en/ja/ru/fr 各 167 条规则 + 18 项 UI，校验器逐语种确认
  条目数一致（孤儿/空名/重复均为 0）。
- 聊天/办公类规则必须 `CacheOnly=true`（白名单式）。
- 重复规则治理：`chat-*`（Careful，默认不勾）为唯一权威条目。

## 关键决策备忘

- 引擎裁撤 2 个 Dism++ 函数：DismCompactOs、DismHardLinkMerge（功能由「被取代组件/过期驱动」覆盖）。
- **红线裁撤 1 条上游规则**：`#64 苹果 iTunes 备份`（路径 `%AppData%\Apple Computer\MobileSync\Backup\` 属 iPhone 备份，含通讯录/照片/短信等**真实用户数据**）——按「绝不删除用户数据」红线整条移除，宁可漏清绝不错清。（0.07 需求 2 另移除 14 条安装源依赖项。）
- **逐条安全审计**：全部规则逐条审计，产出 `docs/rule-safety-audit.md`（判定：安全 / 需加固 / 已加固 + 三层护栏依据）。
- **0.07 需求 2 · 移除安装源依赖项 14 条**：凡 Warning 命中「删除后无法卸载 / 修复 / 更新」语义的规则（含 `baseline-69/70`）整条移除，避免 Office 2024 等因安装源被清而无法打开。宁可漏清，绝不错清。
- **0.07 需求 3 · 国内 AI + 编码 Agent 宿主**：新增 `rules/frag-07-cn-ai.rules.xml`（12 条，全 `AiAgent`），覆盖通义灵码 / Trae / Qoder / CodeBuddy / Comate / JetBrains 系 IDE 缓存，以及 VS Code（`%APPDATA%\Code`）、VSCodium、Cursor 图形缓存与 Codex CLI `~/.codex\{cache,tmp}`。修正 frag-05 中指向不存在 `~/.codex\log(s)` 的死规则。调研与「为何清不出垃圾」根因见 `docs/agent-app-cache-boundaries.md`。红线照旧：绝不触碰会话历史 / 模型权重 / 凭据 / 配置 / 已装插件。
- **0.08 需求 · Dism++ 视觉 + 逐条确认**：配色取「中等强调」——保留浅色骨架，新增完整强调色阶 + 表面分层 + 行语义色带（`row_band`）。确认粒度取「逐条模态」：危险项（L3）每条一弹窗，安全项（L0/L1/L2）合并为一个汇总确认框，统一替代原行内二次点击 chip。L3 弹窗带「以后不再询问此规则」记忆，落用户本地配置目录；记忆仅对**已确认过的规则 id** 生效，扫描重置不丢记忆、坏 JSON 静默降级，绝不阻断清理。
- **0.08 边界**：`crates/sr-ui/src/types.rs` 冻结 UI 契约未动；`ConfirmStep` 因 `Ready` 带 `Vec<String>` 不派生 `Copy`；`confirm_memory` 用自由函数 `load()/save(&memory)` 而非方法。
- 删除默认进回收站，可恢复。
- L0/L1 默认勾选；L2/L3 默认不勾；L3 必须带 Warning。
- 受保护系统根（WinSxS / Installer / Package Cache / SoftwareDistribution 等）不得普通文件删除，必须走官方 API。
- 回收站不可用时失败而非永久删除：宁可留着用户手动处理，也不冒「删了找不回」的风险。

## 本机环境口径

- OS：Windows 11 build 10.0.26300，SDK 可编译到 26H2；rustc 1.100.1 / `x86_64-pc-windows-msvc` / edition 2024。
- 实测扫描耗时：顺序 ~175–180s，并行（dop=16）~88–104s。
