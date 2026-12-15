<div align="center">

<img src="assets/readme/hero.svg" width="1200" alt="SpaceReclaimer — Windows 空间回收大师：171 条规则、L0–L3 四级安全分级、三层安全护栏" />

**清垃圾、腾空间 —— 只做这一件事。**

一款专注「空间回收」的 Windows 11 深度清理工具：**171 条规则 · L0–L3 四级安全分级 · 三层编译内置护栏**，默认进回收站，可恢复、可审计。

[![规则](https://img.shields.io/badge/规则-171_条-2ea043?style=flat-square)](#规则集)
[![安全分级](https://img.shields.io/badge/安全分级-L0–L3-1f6feb?style=flat-square)](#四级安全分级)
[![护栏](https://img.shields.io/badge/安全护栏-3_层-8957e5?style=flat-square)](#三层安全护栏)
[![平台](https://img.shields.io/badge/平台-Windows_11_x64-0078d4?style=flat-square)](#快速开始)
[![语言](https://img.shields.io/badge/语言-6_种-6e7b8b?style=flat-square)](#多语言)
[![许可](https://img.shields.io/badge/许可-GPL--3.0-brightgreen?style=flat-square)](LICENSE)

</div>

---

> ### 设计红线
>
> **只清垃圾文件与无用缓存；绝不动用户数据 —— 宁可漏清，绝不错清。**
>
> 这不是口号，是被**编译进引擎、XML 规则无法声明也无法关闭**的硬约束。见 [三层安全护栏](#三层安全护栏)。

---

## 这是什么

从 [Chuyu-Team/Dism-Multi-language](https://github.com/Chuyu-Team/Dism-Multi-language) 的「空间回收」能力出发**重新设计与实现**：只保留「清垃圾、腾空间」这一件事，把它做深做透。

| | |
|---|---|
| **界面** | Rust + **GPUI**（`crates/`，当前为界面 MVP） |
| **规则与引擎** | 沿用既有资产：171 条规则 XML + C# 引擎（逐步迁入 `sr-core`） |
| **形态** | 免安装**便携版**（单 exe，免安装），全量版默认以管理员运行 |
| **规则** | **171 条** = Dism++ 基线 **70** 条 + 净新增 **101** 条 |
| **覆盖** | 上游 73 条清理项**全部覆盖（0 缺失）**，且严格**只多不少** |
| **语言** | 简体中文 / 繁體中文 / English / 日本語 / Русский / Français |
| **删除** | 默认**进回收站**（可恢复）；永久删除需显式二次确认 |

一句话：**它只清三类东西 —— 缓存、临时文件、可自动重建的无用产物；除此之外一律不碰。**

---

## 目录

- [快速开始](#快速开始)
- [它能清理什么](#它能清理什么)
- [四级安全分级](#四级安全分级)
- [三层安全护栏](#三层安全护栏)
- [功能详解（9 大能力）](#功能详解9-大能力)
- [规则集](#规则集)
- [界面](#界面)
- [命令行工具 srcli](#命令行工具-srcli)
- [项目结构](#项目结构)
- [构建](#构建)
- [测试与验证](#测试与验证)
- [规则格式](#规则格式)
- [多语言](#多语言)
- [常见问题](#常见问题)
- [文档索引](#文档索引)
- [许可与致谢](#许可与致谢)

---

## 快速开始

### 0. 当前版本说明（0.06）

0.06 起 **扫描与清理都接真实引擎**，单 exe 绿色版：

- **扫描**（0.03 起）：`sr_core` 内嵌 171 条真实规则，点「扫描」按写入磁盘的
  规则做只读枚举与测量，逐条回填大小/条目数。
- **清理**（0.06 新增）：勾选后点「清理」，条目经护栏逐条判定后**移入回收站**
  （`SHFileOperationW`），失败即上报、**绝不退化成永久删除**；含 L3 风险项时
  必须先点「确认清理」。界面数字只扣减真正回收的量，失败项留在列表里可重试。
- **规则数据**：6 个 `rules/*.rules.xml` 片段在编译期内嵌，启动零读盘。
- **提权**：exe 内嵌 `app.manifest`，`requireAdministrator`（系统级目录与
  注册表规则必须提权，与 0.01 的 C# 版一致），因此启动会弹一次 UAC。
- 上一轮 A/B/C 三个对比 exe 已删除，只保留 `SpaceReclaimer.exe`。

```powershell
# 构建（需要 Rust stable + Windows SDK，构建脚本会调用 SDK 的 rc.exe 编资源）
cargo build --release
target\release\SpaceReclaimer.exe
```

详细试用说明见 [docs/mvp-trial-guide.md](docs/mvp-trial-guide.md)。

### 1. 下载并运行（便携版）

```
SpaceReclaimer.exe        # 免安装；全量版首次启动请求管理员权限（UAC）
```

全量版解压后的目录含 `rules/` 与 `Languages/`，**双击即用**，无需安装、不写注册表。

### 2. 三步上手

1. 以**管理员**运行 `SpaceReclaimer.exe`；
2. 点击 **扫描** —— 引擎**只读枚举**，不删任何文件，逐类显示可清理体积；
3. 按需勾选（L0 / L1 默认已勾），点击 **清理** —— 默认**进回收站**，随时可恢复。

> **强烈建议**：先跑一次「扫描」，确认体积符合预期，再执行清理。

---

## 它能清理什么

| 类别 | 覆盖范围 |
|---|---|
| **Win11 系统** | 9 类（组件存储、系统 Appx、Update 缓存、事件日志、卷影副本、回收站、崩溃转储、Windows.old …） |
| **第三方软件** | 7 类，**激进全覆盖**（浏览器、驱动、安装器缓存、开发工具链 …） |
| **聊天 / 办公** | 12 项，**仅清缓存子目录**（飞书 / 微信 / 企业微信 / 钉钉 / QQ / Slack / Teams …） |
| **AI Agent** | 10 类（各类 Agent 运行缓存、会话中间产物 —— 不含会话正文与模型权重） |

> 「激进全覆盖」指的是**覆盖广度**，不是删除力度：覆盖越多应用，越靠白名单精确界定「缓存」与「用户数据」的边界。见 [docs/app-cache-boundaries.md](docs/app-cache-boundaries.md)。

---

## 四级安全分级

每条规则带级别标签，按级别分组显示。默认勾选策略：

| 级别 | 名称 | 默认勾选 | 含义 |
|:---:|---|:---:|---|
| **L0** | 安全 | ✅ 是 | 纯缓存 / 临时文件，删了自动重建，零风险 |
| **L1** | 推荐 | ✅ 是 | 常规垃圾与无用缓存，日常清理范围 |
| **L2** | 谨慎 | ⬜ 否 | 影响特定功能（如需联网重装 / 卸载更新），需知情 |
| **L3** | 高风险 | ⬜ 否 + 强警告 | 系统级或不可逆操作，必须阅读警告 |

当前规则按级别分布：**L0 = 4 · L1 = 61 · L2 = 91 · L3 = 15**。

> **L2 / L3 默认不勾选**；L3 **强制**携带 `Warning` 说明 —— 规则校验器在**编译期**即拦截任何没有警告文本的 L3。

---

## 三层安全护栏

安全判定**编译内置、只读**，XML 规则**无法声明、绕过或关闭**（完整清单见 [docs/protected-paths.md](docs/protected-paths.md)）：

1. **缓存语义白名单** —— `CacheOnly=true` 的规则只允许清理具有「已知缓存语义」的目录名
   （`Cache` / `Code Cache` / `GPUCache` / `Logs` / `Temp` / `nt_temp` / `CacheStorage` …）。
2. **禁清模式拦截** —— 命中即拒绝：`.db` / `.sqlite` / `Cookies` / `Login Data` / `key` / `token` /
   `credential` / `FileStorage` / `Msg` / `models` / `.claude` / `.codex` … 以及同名目录的精确路径白名单。
3. **受保护系统根** —— 禁止普通文件删除，强制走官方 API
   （仅 `WinSxS\ManifestCache`、`System32\LogFiles\LiveKernelReports` 等**明确安全叶子**允许普通删除）。

**任一层不过即不放行**；删除默认进回收站，逐文件记录操作日志。

```
┌──────────────────────────────────────────────────────────────┐
│  规则 XML（可声明：路径 / 动作 / 级别）                            │
└───────────────────────────┬──────────────────────────────────┘
                            ▼
        ┌───────────────────────────────────────────┐
        │  ① 缓存语义白名单   ── 只放行已知缓存目录     │
        │  ② 禁清模式拦截     ── 命中用户数据即拒绝     │  编译内置
        │  ③ 受保护系统根     ── 强制走官方 API        │  不可绕过
        └───────────────────┬───────────────────────┘
                            ▼  三层全过才放行
                   删除 → 回收站（可恢复）+ 逐文件日志
```

---

## 功能详解（9 大能力）

引擎共 **9 大系统清理能力 + 11 类官方动作 + 3 层护栏文件引擎**：

| 能力 | 说明 | 官方接口 |
|---|---|---|
| 组件存储清理 | 被取代的 WinSxS 组件 | `dism /StartComponentCleanup [/ResetBase]` |
| 系统 Appx 清理 | 系统自带 / 过期应用、应用缓存 | `dism /StartComponentCleanup` + Appx 管理 |
| Installer 目录 | 被取代的 msp 补丁、无主 MSI 缓存 | 官方安装器路由（实验性） |
| Package Cache | WIX / VS 安装源缓存 | 官方安装器路由 |
| 过期驱动 | 旧版本驱动包 | `pnputil` |
| Windows Update 缓存 | Download / SoftwareDistribution | 官方清理 + 停止服务 |
| 事件日志 | 系统 / 应用日志 | `wevtutil` |
| 卷影副本 | 旧还原点 / 卷影 | `vssadmin` |
| 回收站 / 转储 / Windows.old | 回收站、内核与用户转储、旧系统备份 | Shell API · 文件引擎（官方路由） |

---

## 规则集

171 条规则，拆分为 6 个片段：

| 片段 | 内容 | 条数 |
|---|---|:---:|
| `frag-01-baseline` | Dism++ 基线 | 70 |
| `frag-02-win11` | Win11 系统深度清理 | 25 |
| `frag-03-thirdparty` | 第三方软件 | 35 |
| `frag-04-chat-office` | 聊天 / 办公缓存 | 10 |
| `frag-05-ai` | AI Agent | 14 |
| `frag-06-residue` | 卸载残留 | 17 |
| | **合计** | **171** |

**对上上游（Dism++）的覆盖**：上游 73 条清理项**全部覆盖、0 缺失** —— 其中 70 条由 `baseline-*` 直接对应，3 条以等价能力承担（系统自带 Appx 由 `win11-appx-cleanup` 承担等）；仅 **2 条**经论证**主动裁撤**（CompactOs #57、硬链接合并 #58 —— 均不减少任何「用户可清理垃圾」的能力）。此外**净新增 101 条**上游不具备的规则，严格满足「**只能更多，不能变少**」。

逐条对照见 [docs/coverage-matrix.md](docs/coverage-matrix.md)。

---

## 界面

单页三栏布局（GPUI 自绘，默认 1280×840，最小 1000×640）：

```
┌──────────────┬───────────────────────────────┬──────────────────────┐
│ 分类树        │ 规则列表（含可清理体积）          │ 详情：产生原因 /     │
│ ▣ 全部        │ ☐ 🗑 系统缓存        1.2 GB     │ 清理影响 / 路径 /    │
│ 🗑 系统垃圾    │ ☐ [C] Chrome 旧版本   340 MB   │ 风险等级 / 大小      │
│ ◈ 应用缓存    │ ⚠ 过期驱动           210 MB    │                      │
│ ▤ 日志文件    │ …                              │                      │
├──────────────┴───────────────────────────────┴──────────────────────┤
│ 可拖分隔条 + 进度条 / 按分类汇总 / Top-N（收起 38px，展开 30% 窗高） │
└─────────────────────────────────────────────────────────────────────┘
```

- **左栏**：五个清理分类（各配语义色与线条图标），单击即切换，分类可整体勾选。
- **中栏**：规则列表，扫描后显示每项可清理体积，可逐项勾选；已知程序显示程序图标。
- **右栏**：所选规则的 `产生原因 + 清理影响 + 路径模式 + 风险等级 + 可释放空间`。
- **顶栏**：当前分类、已选汇总、`扫描` / `清理`、`设置`。
- **底栏**：进度条（颜色随阶段）+ 按分类汇总 + Top-N 大项，可拖动/收起。

---

## 命令行工具 srcli

无界面驱动引擎，用于脚本化扫描 / 清理与自动化测试。

```
srcli <command> [target] [options]

命令:
  list                     列出全部规则（Id / 级别 / 类别 / 默认勾选）
  plan   <id|all>          显示规则的清理计划（路径 / 官方动作 / 风险），不执行
  scan   <id|all>          只读扫描，统计可清理体积
  clean  <id|all>          执行清理（默认进回收站）

选项:
  --apply                   clean 时真正执行（缺省为演练 dry-run）
  --no-recycle              永久删除（默认禁用，慎用）
  --official-only           只跑官方动作，跳过文件引擎
  --scope machine|user      整机 / 仅当前用户（默认 machine）
  --rules <dir>             规则目录（默认 rules）
  --report <path.json>      输出 JSON 报告
```

示例：

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8     # 正确显示中文

srcli list
srcli plan  baseline-01-winsxs-superseded
srcli scan  all  --report scan.json
srcli clean all  --apply --no-recycle=false
```

退出码：`0` 成功 / `1` 运行期错误 / `2` 参数错误。

---

## 项目结构

```
SpaceReclaimer/
├─ Cargo.toml        Rust 工作区（0.04 起的新界面）
├─ crates/
│  ├─ sr-core/       引擎核心：规则内嵌/加载校验 · 护栏 · 只读扫描 · 清理 · 官方处理器
│  ├─ sr-ui/         三栏界面：导航 / 列表 / 详情 / 进度 / 设置（GPUI 自绘）+ 数据接线
│  └─ sr-app/        单窗口入口 + 资源编译（清单 / 图标 / 版本信息），产出 SpaceReclaimer.exe
├─ src/              C# 旧实现（规则 / 引擎 / WinUI 界面），迁入 Rust 后移除
│  ├─ Rules/         规则模型 · 护栏（Guardrails）· 加载校验器 · 多语言
│  ├─ Engine/        3 层护栏文件引擎 · 回收站 · 官方处理器 · 编排 · 报告
│  └─ App/           WinUI 3 单页三栏界面（0.01 版本，历史）
├─ rules/            6 个规则片段（171 条）
│  ├─ frag-01-baseline.rules.xml     Dism++ 基线（70）
│  ├─ frag-02-win11.rules.xml        Win11 系统深度清理（25）
│  ├─ frag-03-thirdparty.rules.xml   第三方软件（35）
│  ├─ frag-04-chat-office.rules.xml  聊天/办公缓存（10）
│  ├─ frag-05-ai.rules.xml           AI Agent（14）
│  └─ frag-06-residue.rules.xml      卸载残留（17）
├─ Languages/        6 语种 UI + 171 条规则翻译（*.xml）+ 生成源（*_src_*.tsv）
├─ build/
│  ├─ cli/           命令行工具 srcli（list/plan/scan/clean）
│  ├─ verify/        规则校验报告器
│  ├─ tests/         规则校验测试（158 断言）
│  ├─ vmtest/        虚拟机破坏性实测脚本生成器
│  ├─ gen-languages.ps1   多语言生成
│  └─ build-all.ps1       C# 旧版一键构建（历史）
└─ docs/             研究报告与交付文档（见下方索引）
```

---

## 构建

### Rust 界面（当前主线）

前置条件：Rust stable（`x86_64-pc-windows-msvc`）+ **Windows SDK**（构建脚本要调用
`rc.exe` 把 `app.manifest`、图标与版本信息编进 exe）。

```powershell
# 检查 + 构建单 exe
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release
# 产物：target\release\SpaceReclaimer.exe
```

`crates/sr-app/build.rs` 会在构建期做三件事，任一步失败都会**明确报错而不是静默跳过**：

1. 找 `rc.exe`：`RC` 环境变量 → `%ProgramFiles(x86)%\Windows Kits\10\bin\<ver>\x64\rc.exe`
   （取最高版本）→ `PATH` → MSVC VC 工具目录；
2. 生成临时 `.rc`（UTF-16LE + BOM，否则 `FileDescription` 等中文会乱码），
   引用 `app.manifest` + `icon.ico` + VERSIONINFO（版本号取自 `Cargo.toml`）；
3. 用 `rc.exe` 编出 `.res` 并交给链接器，同时传 `/MANIFEST:NO` 抑制 link.exe 的默认清单
   ——否则两份 RT_MANIFEST 会让 `rc.exe` 报 **CVT1100（重复资源）**。

> 关于 CVT1100：gpui 的 Windows 后端 crate 打开 `windows-manifest` feature 时会由
> `embed-resource` 把一份清单塞进 `gpui.lib`。本项目因此改为直接依赖
> `gpui_platform_windows`（`default-features = false, features = ["d3d11"]`），
> 自己构造 `Application::with_platform(...)`，清单只由本仓库提供一份。

### C# 旧实现（历史，仅规则校验还在用）

- **Windows 11**（开发机 build 10.0.26300+）或 Windows 10 1809+
- **Visual Studio 2022 / 18**，含「.NET 桌面开发」+「Windows 应用 SDK」
- **.NET 8 SDK**
- ⚠ WinUI 3 应用**必须**用 **VS MSBuild** 构建（`dotnet build` 缺少
  `Microsoft.Build.Packaging.Pri.Tasks.dll`，会在 MrtCore.PriGen 报 MSB4062）；
  但 `Rules` / `Engine` / `cli` / `verify` / `tests` 可用 `dotnet build`。

```powershell
# 生成规则校验报告 + 跑测试 + 构建 CLI（规则资产仍由这套工具校验）
powershell -ExecutionPolicy Bypass -File build\build-all.ps1
```

### 分步构建

```powershell
# 1) 规则校验报告
dotnet run --project build\verify\VerifyRules.csproj -- --all "rules" --report "docs\rule-validation.md"

# 2) 规则校验测试（应为 158 通过 / 0 失败）
dotnet run --project build\tests\RuleValidationTests.csproj -- "rules"

# 3) 命令行工具
dotnet build build\cli\SpaceReclaimer.Cli.csproj

# 4) WinUI 3 应用（必须用 VS MSBuild）
& "C:\Program Files\Microsoft Visual Studio\18\Community\MSBuild\Current\Bin\MSBuild.exe" `
  src\App\SpaceReclaimer.App.csproj /p:Configuration=Release /p:Platform=x64 /restore /v:minimal /nologo
```

---

## 测试与验证

| 层级 | 内容 | 结果 / 命令 |
|---|---|---|
| 规则校验 | 171 条 · **0 错误 / 0 警告** | `build\verify` `--report` |
| 校验测试 | **158 断言**通过 / 0 失败（含护栏白名单回归） | `build\tests` |
| CLI 冒烟 | `list` / `plan` / 只读 `scan` | `build\cli` |
| **VM 破坏性实测** | **9 项** `RequireBreakTest=true` 规则 | `build\vmtest\generated\run-all.ps1` |

### 虚拟机破坏性实测（发布前必做）

对会触发不可逆 / 系统级变更的 **9 条**规则（WinSxS、系统 Appx、Installer、Package Cache、
VS 安装源、过期驱动、过期 Appx、SQL Server / .NET 安装缓存 等）：

```powershell
# 在【快照干净】的 VM 上、以管理员运行
powershell -ExecutionPolicy Bypass -File build\vmtest\generated\run-all.ps1
```

每项自动执行「前置检查 → 快照基线 → 清理 → 健康校验（DISM / SFC / Appx / 驱动 …）→ 判定」，
产出 `PASS` / `REGRESSION` / `CLEAN-ERROR` 与工件目录；**任一项非 `PASS` 即需回滚快照并降级该规则**。

---

## 规则格式

规则为 **Dism++ `Data.xml` 的超集**（同族 XML 词汇，向后兼容），主文件 + 分类片段，
`Level` 属性驱动分组。示例：

```xml
<Rules>
  <Item Id="chat-wechat-cache"
        Name="微信缓存"
        Level="Recommended"        <!-- Safe/Recommended/Careful/Risky -->
        Category="ChatOffice"
        DefaultChecked="true">
    <Description>清理微信聊天缓存（不含任何聊天记录与接收文件）。</Description>
    <Paths>
      <Path Kind="Delete" RootPath="%USERPROFILE%\Documents\WeChat Files"
            Query="FileStorage\Cache" Recursive="true" CacheOnly="true" />
    </Paths>
  </Item>
</Rules>
```

校验器（`RuleSetLoader.ValidateItems`）在**编译期**强制：Id 唯一、L3 必须带 `Warning`、
聊天 / 办公路径必须 `CacheOnly=true`、受保护系统路径不得普通删除等。

---

## 多语言

- **6 语种**：`zh-Hans` / `zh-Hant` / `en` / `ja` / `ru` / `fr`，UI（18 项）+ 171 条规则**全量**。
- 翻译源为 `Languages/_src_<lang>.tsv`（UTF-8），由 `build/gen-languages.ps1` 生成
  `Languages/<lang>.xml`。校验器会确认 6 语种条目数与主规则集**一致**。

```powershell
powershell -ExecutionPolicy Bypass -File build\gen-languages.ps1
```

---

## 常见问题

**Q：它会删掉我的聊天记录 / 接收的文件吗？**
不会。聊天 / 办公类规则**只清理缓存子目录**，且被三层护栏的「禁清模式」二次拦截
（命中 `FileStorage` / `Msg` / `.db` 等即拒绝）。宁可漏清，绝不错清。

**Q：删错了能恢复吗？**
默认**进回收站**，可随时还原。只有显式开启 `--no-recycle` / 永久删除开关才会绕过回收站，且会二次确认。

**Q：为什么要管理员权限？**
清理 WinSxS、Update 缓存、事件日志等系统级位置需要提权，并强制走 DISM / wevtutil 等**微软官方接口**，
绝不手删受保护系统根。

**Q：WinSxS / Windows\Installer 可以被手动删除吗？**
**绝不可以。** 这类位置一旦手删可能损坏系统。SpaceReclaimer 一律**路由到官方接口**
（DISM / pnputil / msiexec / vssadmin / wevtutil / 所属安装器），并受第三层护栏保护。

**Q：第一次用，建议怎么勾？**
先「扫描」看体积 → 只勾 **L0 / L1**（默认已勾）→ 清理。确认效果满意后，再按需逐条开启 L2。
**L3 首次使用前请建立还原点或快照。**

---

## 文档索引

| 文档 | 内容 |
|---|---|
| [docs/PROGRESS.md](docs/PROGRESS.md) | 构建进度与关键决策备忘 |
| [docs/coverage-matrix.md](docs/coverage-matrix.md) | 73 条 Dism++ 基线**逐行覆盖矩阵**（0 缺失） |
| [docs/rule-validation.md](docs/rule-validation.md) | 规则校验报告（171 条、分级统计、破坏性实测清单） |
| [docs/protected-paths.md](docs/protected-paths.md) | **受保护路径白名单**（三层护栏完整清单） |
| [docs/app-cache-boundaries.md](docs/app-cache-boundaries.md) | 22 款聊天 / 办公 / AI 应用的「缓存 vs 用户数据」边界核实 |
| [docs/engine-plan.md](docs/engine-plan.md) | 引擎设计（官方处理器映射等） |

---

## 许可与致谢

- 本项目为独立实现，「空间回收」能力与规则覆盖面参考并致敬
  [Chuyu-Team/Dism-Multi-language](https://github.com/Chuyu-Team/Dism-Multi-language)
  （上游仅提供声明式规则与翻译；引擎与 NCleaner.dll 未开源，本项目引擎为**从零实现**）。
- 上游覆盖口径：**73 条清理项全部覆盖、0 缺失**，另**净新增 101 条**，
  总规则数 **171**，严格满足「**只能更多，不能变少**」。
- 本项目以 **GPL-3.0** 开源，详见 [LICENSE](LICENSE)。
- 请在使用前阅读各级别说明；**L2 / L3 规则首次使用前请建立还原点或快照**。
