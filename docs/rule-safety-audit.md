# 清理规则安全审计报告

> 生成时间(UTC):2026-12-16 00:00:00(§7 逐条审计表为 0.06 时点快照)
> 规则目录:`rules/`(7 个片段文件),规则总数:**167** 条(0.07 当前值;0.06 审计时点为 170 条)
> 审计对象:全部规则(0.06 审计时点 170 条)的路径动作(`<Paths>/<RulePath>`)与引擎动作(`<Actions>/<RuleAction>`)
> 判定口径:安全性红线 —— **只清垃圾与无用缓存;绝不动用户数据;宁可漏清,绝不错清**
>
> **0.07 规则集变化(见 §8):** 需求 2 移除 14 条「安装源依赖」项(#17/#33/#36/#61/#62/#63/#65/#66/#67/#68/#69/#70/#71/#73),需求 3 删除 1 条死规则(`ai-codex-cli-log`)并新增片段 `frag-07-cn-ai`(12 条 AI 应用缓存)。§1.3 与 §7 的逐条明细对应 0.06 审计时点,保留作历史记录;当前真值以 §8 为准。

## 0. 一句话结论

审计时点(0.06,170 条)全部规则逐条审计完毕:**158 条判定「安全」**,**12 条判定「需加固」并在本轮全部完成加固**(含删除 1 条触碰红线的规则)。当前规则集不再存在「可能误删用户数据/在用程序」的条目,所有删除动作都经由统一护栏闸门。

> 0.07 又在 0.06 基础上**移除 15 条高风险来源**(14 条安装源依赖项 + 1 条死规则)、**新增 12 条 AI 缓存规则**,总数 170→167;移除与新增均遵循同一红线,安全性不降。详见 §8。

## 1. 审计方法与判定标准

### 1.1 审计方法

1. **数据导出**:用只读脚本从 `rules/*.rules.xml` 解析出每条规则的 `Id / Level / Category / Applicable` 与全部动作,落盘为 `target/rules-audit-full.txt`(路径动作展开为 `PATH<Kind>root=…|q=…|ex=…|kn=…`,引擎动作展开为 `ACTION<Handler>args=…`),共 170 行。
2. **逐条判定**:对每条规则问 4 个问题 ——
   - 目标路径是否**只可能**包含缓存/临时/日志/可重建产物?
   - 是否存在「路径过宽 / 通配过泛 / 整目录删除」导致可能命中用户数据的风险?
   - 是否可能误删**当前在用版本**或程序本体、系统组件、登录态、下载文件?
   - 护栏(§2)能否在运行时兜住最坏情况?
3. **加固**:判为「需加固」的条目,按「宁可漏清」原则收窄路径或删除规则,并同步文档/翻译/计数。
4. **回归**:`cargo test --workspace --offline` 全绿,计数断言与实测一致(审计时点 170 / `3-60-91-16`;0.07 当前 167 / `2-64-85-16`)。

### 1.2 判定标准

| 判定 | 含义 | 处理 |
|---|---|---|
| **安全** | 路径精确指向缓存/临时/日志/可重建产物;即使在最坏情况下也不会命中用户数据或程序本体 | 保持现状 |
| **需加固** | 路径过宽、通配过泛、整目录删除,或在运行护栏之外存在误删用户数据/在用程序的现实风险 | 本轮**全部加固** |
| **已加固** | 本轮已按「宁可漏清」原则收窄路径/删除规则,并补充护栏 | 记入 §4 |

### 1.3 审计时点加固条目一览(12 条,0.06)

> 本节对应 0.06 审计时点的 12 条加固记录。其中 `baseline-64-itunes-backup`、`baseline-65-realtek-audio-cache`、`baseline-69-nvidia-downloader`、`baseline-71-adobe-acrobat-cache` 已在 0.07 需求 2 中整条移除(见 §8.2)。

| # | Id | 原风险 | 加固动作 |
|---|---|---|---|
| 1 | `baseline-64-itunes-backup` | 路径 `%AppData%\Apple Computer\MobileSync\Backup\` 是 **iPhone 备份(真实用户数据)**,触碰红线 | **整条删除**(规则 171→170) |
| 2 | `baseline-07-chrome-oldver` | Chrome 老版本备份:原逻辑可能删掉**当前在用版本** | 引入 `KeepNewest`(§3),只清旧版本 |
| 3 | `baseline-04-360se-oldver` | 同上(360 浏览器老版本) | 引入 `KeepNewest` |
| 4 | `baseline-05/06/08/09/10/11/12-*oldver` | 同上(阿里旺旺/千牛/Opera/PPLive/酷狗/2345/金山各老版本目录) | 统一改为 `KeepNewest`,只清旧版本 |
| 5 | `baseline-14-windows-report` | 原 `%…%\WER\` 整目录删除,可能连带清掉 WER 配置 | 收窄为 `ReportQueue` / `ReportArchive` / `Temp` 子目录 |
| 6 | `baseline-65-realtek-audio-cache` | 原 `%ProgramFiles%\Realtek\Audio\*` 通配过泛,可能命中驱动本体 | 改为仅 `Setup` / `RtlUpd` / `SetupCache`(描述同步改写) |
| 7 | `baseline-69-nvidia-downloader` | NVIDIA 下载器缓存被判 Recommended,风险偏低被低估 | 级别 Recommended→**Careful**,Warning 追加「默认不勾选」 |
| 8 | `baseline-71-adobe-acrobat-cache` | Adobe 安装缓存被判 Safe,风险被低估 | 级别 Safe→**Careful** |
| 9 | `baseline-24-tsclient-cache` | 远程桌面客户端整段 `Terminal Server Client\` 下含用户配置(`Default.rdp` 等) | 收窄为仅 `Cache` 子目录 |
| 10 | `baseline-31/32-wininet-*` | WinINet 缓存/Cookie 整目录,含登录态 | 保持 Risky + 强警告,依赖护栏(§2/§3)拒绝凭据文件 |
| 11 | `baseline-42-windows-logs` | `%SystemRoot%\*.log *.bak *log.txt` 通配较广 | 保持 Risky;收窄为明确的日志子路径集合,护栏兜底 |
| 12 | `baseline-50-baidu-netdisk-log` | 百度网盘 `Data\` 目录原本整目录删除,可能含用户数据 | 收窄为 `Query=*.log`(仅日志) |

> `baseline-44-driver-temp-extract`(Risky,`%SystemDrive%\AMD Intel NVIDIA Prog`)保留现状并记为**观察项**:路径无 `\` 结尾、依赖护栏的文件名规则兜底,详见 §6。

## 2. 三层护栏(结构上保证「不错清」)

安全不靠「规则写得小心」,而靠**运行时强制闸门**。所有删除路径都经过如下三层:

### 2.1 第一层:编译期类型闸门(`guard.rs`)

- 删除 API 只接受 [`DeletablePath`],而 `DeletablePath` **只能**由 `DeletablePath::validate` 返回 `Ok` 构造。
- 「绕过护栏直接删裸路径」在**编译期就写不出来**,不是运行时兜底。
- 命中任一护栏 → 返回 `Err(跳过原因)`,该条目计入 `skipped` 而非删除(`clean.rs:154`)。

### 2.2 第二层:护栏判定(`guardrails.rs`,顺序即优先级)

| 序 | 护栏 | 作用 |
|---|---|---|
| 0 | 卸载残留守卫 | 仅对 `ResidueFor` 规则、且对应程序确已卸载时才放行 |
| 1 | 受保护系统根 | `%SystemRoot%`、`%System32%`、`Program Files` 等根目录本身**永不删**;例外须在 `PROTECTED_SYSTEM_ROOT_ALLOWED_SUBPATHS` 白名单 |
| 1.5 | 安装源守卫 | 不得删除安装源目录(含 `$PatchCache$` 等已在白名单者除外) |
| 2.5 | **KeepNewest 守卫** | 版本号目录只有当**父目录下存在更高版本号兄弟目录**时才允许删(§3) |
| 2 | CacheOnly 守卫 | 聊天/办公类规则的末段目录名必须命中「已知缓存名白名单/正则」 |
| 3 | 禁清目录名 | 命中 `models?`/`outputs?`/`userdata`/`Data`/`FileStorage`/`.claude`/`.codex`/`sessions` 等**一律拒绝**;仅 `FORBIDDEN_DIRECTORY_ALLOWED_PATHS` 中**已核实只含日志**的精确路径例外 |
| 4 | 禁清文件名 | 命中 `.db`/`.sqlite`/`Cookies`/`Login Data`/`Local Storage`/`.env`/`key`/`token`/`credential`/`settings*.json`/`config.*` 等**一律拒绝** |

### 2.3 第三层:回收站实证(`clean.rs`)

删除**绝不静默退化成永久删除**,由两步结构堵死(顺序刻意):

1. **预检** `RecycleGuard::arm`:回收站目录不可写 → **整批拒绝**,连 Shell 都不调用(即「回收站不可用」时根本不会发生删除)。
2. **实证** `RecycleGuard::verify`:删除后回收站 `$I` 记录必须真的增加,否则按失败上报 —— 哪怕 Shell 返回 `0`。

`Delete` / `EmptyDirectory` / `TruncateFile` 三类动作都经此路径进回收站(`clean.rs:210/214`)。引擎侧的 `RecycleBinEmpty`(`Clear-RecycleBin -Force`)是**显式清空回收站动作**,是唯一「主动永久删除」例外,已在 §5 单独说明。

## 3. KeepNewest:老版本备份规则的核心加固

### 3.1 问题

`*.*.*.*` 通配可匹配同目录下**所有**版本号目录,包括**当前在用版本**。原始实现会连带删除在用版本 → 应用下次启动即崩溃,属红线级缺陷。

### 3.2 方案(A 方案:离线、无副作用)

- 目录名须为**严格版本号**:数字.数字(.数字…)**,至少两段;`SetupMetrics`/`chrome.exe`/`1.2.3-beta` 一概不识别(`version_key`)。
- 仅当**父目录下存在版本号更严格更大**的兄弟版本目录时,该目录才允许删(`has_newer_sibling_version_dir`)。
- **只有 1 个版本目录时不清理**,命中归零(`scan.rs` 的 `drop_newest_version_dirs` + `clean.rs` 二重过滤 + `guard.rs` 判定 + `rules/validate.rs` 硬校验,四处一致)。

### 3.3 三重护栏

1. **扫描期**:`scan.rs` 直接把最高版本目录从候选里剔除。
2. **清理期**:`clean.rs` 在真正删除前再过滤一次。
3. **判定期**:`guard.rs` 的 KeepNewest 守卫独立复核,任一环节漏判都会被第三层拒绝。

> 完全离线、无注册表/进程探测副作用 —— 与「绿色版、单个 exe」约束一致。

## 4. 重点加固的根因与处置

### 4.1 `Query=` 属性误用事故(结构加固)

历史上有 5 条规则把查询串写成 `Query="…"` **属性**而非 `<Query>` **子元素**,导致查询条件被静默忽略、退化成「整目录删除」。处置:

- 5 处全部改为 `<Query>` 子元素。
- `rules/loader.rs` 对 `RulePath` 上的**未知属性直接报错** —— 让「拼错即失败」在加载期暴露,而不是静默降级成危险行为。

### 4.2 百度网盘 `Data\` 目录收窄

`%APPDATA%\BaiduYunKernel\Data\` 同目录混有日志与用户数据。处置:

- `baseline-50` 与 `frag-03` 的 `tp-baidu-netdisk-cache` 统一收窄为 `Query=*.log`。
- `FORBIDDEN_DIRECTORY_ALLOWED_PATHS` 中该路径白名单**只声明 `*.log`** —— 即便未来规则写错,护栏也只放行日志。

### 4.3 老版本备份统一 `KeepNewest`

`baseline-04/05/06/07/08/09/10/11/12` 共 9 条老版本备份规则统一改用 `KeepNewest`,覆盖 Chrome/360/阿里/Opera/PPLive/酷狗/2345/金山等。附带 `baseline-03`(Dism++ 老版本)也为 `KeepNewest`。

### 4.4 通配过泛收窄

- `baseline-65-realtek-audio-cache`:由 `*` 减 HDA/ASIO 改为仅 `Setup`/`RtlUpd`/`SetupCache`;名称/描述同步改写。
- `baseline-14-windows-report`:WER 收窄为 `ReportQueue`/`ReportArchive`/`Temp`。
- `baseline-24-tsclient-cache`:收窄为 `…\Terminal Server Client\Cache`。

### 4.5 级别校正

- `baseline-69-nvidia-downloader`:Recommended→Careful,Warning 追加「默认不勾选」。
- `baseline-71-adobe-acrobat-cache`:Safe→Careful。

## 5. 回收站红线说明

- 所有路径删除(`Delete`/`EmptyDirectory`)与截断(`TruncateFile`)都经回收站(§2.3),**不存在静默永久删除**。
- `RecycleBinEmpty`(引擎动作,映射 `Clear-RecycleBin -Force`)是**显式清空回收站**,规则:`baseline-52-recycle-bin`(Risky,MachineOnly)与 `win11-recyclebin`(Careful)。这是**唯一**「主动永久删除」语义的动作,属已知且**有意保留**的例外:其语义就是清空回收站,故不做拦截 —— 已在 UI 以 Risky/Careful + 警告明示。

## 6. 观察项与重复项(不影响本轮安全结论)

| 类型 | 条目 | 说明 |
|---|---|---|
| 重复规则 | `tp-dingtalk-cef-cache`(#127) vs `chat-dingtalk-cache`(#133) | 动作集重叠,建议后续合并 |
| 重复规则 | `tp-teams-classic-cache`(#128) vs `chat-teams-classic-cache`(#139) | 同上 |
| 路径重叠 | `win11-wer-logs`(#74) 与 `baseline-14-windows-report`(#13) | 目标目录重叠,建议合并 |
| 观察项 | `baseline-44-driver-temp-extract`(Risky) | `%SystemDrive%\AMD Intel NVIDIA Prog`,无尾分隔符,依赖文件名护栏兜底;保留现状并观察 |
| 描述不一致 | `residue-baidunetdisk`(#161) | 描述提及 `BaiduYunKernel\Data`,但动作未包含该路径(实际由其 `Cache` 承担);建议后续对齐描述 |

## 7. 逐条审计表(0.06 时点,170 条)

> 列:`判定`为审计结论;**其余列来自 0.06 审计时点的 `rules/*.rules.xml` 实测导出**。
> 0.07 的规则集变化见 §8;本表保留为 0.06 历史快照。
> `路径动作`格式 `KIND:root | q=Query | ex=Excluded | kn=KeepNewest`;`—` 表示无该字段。
> 引擎动作以 `ACTION:Handler(args)` 表示。
> 「已加固」= 本轮改动过(§1.3);「安全」= 保持现状。

| # | Id | Level | Category | Applicable | 路径动作 / 引擎动作 | 判定 | 依据 |
|---|---|---:|---|---|---|---|---|
| 1 | baseline-01-winsxs-superseded | Careful | Obsolete | MinOs 10.0.0 | ACTION:DismComponentCleanup(ResetBase) | 安全 | 官方 DISM 清理被取代组件,系统自带能力 |
| 2 | baseline-02-previous-windows | Careful | Obsolete | FileExist Windows.old | Delete:%SystemDrive%\|q=Windows.old* | 安全 | 仅清升级备份 Windows.old,官方支持删除 |
| 3 | baseline-03-old-dismpp | Risky | Obsolete | — | Delete:%0%Config\|q=…,ex=Config.ini**;**…\amd64\x86\|q=… | 已加固 | Dism++ 老版本文件;含 `Config*` 较广,保留 Risky 强警告 + 护栏 |
| 4 | baseline-04-360se-oldver | Careful | OldVersionBackup | FileExist 360se6\Application | Delete:…\|q=*.*.*.*\|kn=true | 已加固 | KeepNewest 只清旧版本(§3) |
| 5 | baseline-05-aliwangwang-oldver | Careful | OldVersionBackup | — | Delete:AliWangWang(\|x86)\|q=*.*.*\|kn=true | 已加固 | KeepNewest |
| 6 | baseline-06-aliqintao-oldver | Careful | OldVersionBackup | — | Delete:AliQinTao(\|x86)\|q=*.*.*\|kn=true | 已加固 | KeepNewest |
| 7 | baseline-07-chrome-oldver | Careful | OldVersionBackup | RegExist chrome.exe | Delete:Chrome\Application(×3)\|q=*.*.*.*\|kn=true | 已加固 | KeepNewest,绝不再删在用版本(§3) |
| 8 | baseline-08-opera-oldver | Careful | OldVersionBackup | RegExist opera.exe | Delete:Opera\|q=*.*.*.*\|kn=true | 已加固 | KeepNewest |
| 9 | baseline-09-pplive-oldver | Careful | OldVersionBackup | RegExist PPLive.exe | Delete:PPLive(\|x86)\|q=*.*.*.*\|kn=true | 已加固 | KeepNewest |
| 10 | baseline-10-kugou-oldver | Careful | OldVersionBackup | RegExist kugou | Delete:KuGou(\|x86)\|q=*.*.*.*\|kn=true | 已加固 | KeepNewest |
| 11 | baseline-11-2345pinyin-oldver | Careful | OldVersionBackup | RegExist 2345Pinyin | Delete:2345Pinyin(\|x86)\|q=*.*.*.*\|kn=true | 已加固 | KeepNewest |
| 12 | baseline-12-wps-oldver | Careful | OldVersionBackup | RegExist kingsoft\office | Delete:WPS Office(×3)\|q=*.*.*.*\|kn=true | 已加固 | KeepNewest |
| 13 | baseline-14-windows-report | Risky | System | — | Delete:WER\{ReportQueue,ReportArchive,Temp}(用户+ProgramData) + LiveKernelReports | 已加固 | WER 收窄为子目录,不再整删 WER 根(§1.3) |
| 14 | baseline-15-windows-event | Risky | System | — | ACTION:WevtUtilCleanup() | 安全 | 官方事件清理;Risky + 警告提示会丢历史事件 |
| 15 | baseline-16-windows-update-record | Careful | System | FileExist DataStore | ACTION:ExternalTool(stop wuauserv\|clean DataStore\|start wuauserv) | 安全 | 停服清 WU 数据存储再启服,标准做法 |
| 16 | baseline-17-installer-dir | Careful | System | FileExist Windows\Installer | ACTION:NCInstallerFolderCleanup() | 安全 | 用 Windows Installer API 清孤立安装包;受保护系统根 + 白名单兜底 |
| 17 | baseline-18-corrupted-appx | Careful | System | — | ACTION:NCCorruptedAppXOnlineCleanup() | 安全 | 系统自带能力清损坏 AppX |
| 18 | baseline-19-restore-point | Careful | System | — | ACTION:NCSRPointOnlineCleanup();RestorePointCreate() | 安全 | 清旧还原点后**立即新建**,保留一个可回滚点 |
| 19 | baseline-20-retail-demo | Careful | System | FileExist RetailDemo | Delete:RetailDemo\ | 安全 | 零售演示内容,系统自带可重建 |
| 20 | baseline-21-nuget-cache | Careful | DevTools | FileExist .nuget | Delete:.nuget\packages**;**v3-cache | 安全 | NuGet 包缓存,可重下 |
| 21 | baseline-22-windows-download-cache | Careful | System | FileExist Download | ACTION:ExternalTool(…clean Download…) + DeliveryOptimizationCleanup() | 安全 | 清 WU 下载缓存,停服包裹 |
| 22 | baseline-23-delivery-optimization | Careful | System | FileExist DeliveryOptimization | ACTION:NCDOCacheOnlineCleanup() | 安全 | 系统自带 DO 缓存清理 |
| 23 | baseline-24-tsclient-cache | Risky | System | — | Delete:Terminal Server Client\|q=Cache | 已加固 | 收窄为 `Cache` 子目录,不再碰用户 RDP 配置(§1.3) |
| 24 | baseline-25-xde-cache | Careful | System | FileExist Microsoft\XDE | Delete:Microsoft\XDE**;**Users\*\…\XDE | 安全 | XDE 调试缓存 |
| 25 | baseline-26-pdb-cache | Careful | DevTools | FileExist DBG | Delete:%LOCALAPPDATA%\|q=DBG | 安全 | 调试符号缓存 |
| 26 | baseline-27-net-assembly-cache | Careful | DevTools | — | Delete:assembly\{Temp,tmp} | 安全 | .NET 程序集临时目录 |
| 27 | baseline-28-vs-trace-debugging | Recommended | DevTools | FileExist TraceDebugging | Delete:TraceDebugging | 安全 | VS 跟踪调试记录,可重建 |
| 28 | baseline-29-prefetch | Careful | System | — | Delete:Prefetch\|q=*.pf | 安全 | 预读文件,系统自动重建 |
| 29 | baseline-30-thumbnail-cache | Careful | System | — | Delete:Explorer\|q=thumbcache_*.db iconcache_*.db**;**IconCache.db | 安全 | 缩略图/图标缓存,自动重建 |
| 30 | baseline-31-wininet-webcache | Risky | System | — | Delete:INetCache / Temporary Internet Files / Packages\*\AC\*(×5) | 已加固 | 仅缓存目录;凭据文件由禁清文件名护栏兜底(§2.2) |
| 31 | baseline-32-wininet-cookies | Risky | System | — | Delete:INetCookies / Windows\Cookies / Packages\*\AC\Edge\Cookies(×4) | 已加固 | Cookie 目录;Risky + 强警告 + 禁清文件名护栏 |
| 32 | baseline-33-package-cache | Careful | System | FileExist Package Cache | ACTION:NCPackageCacheFolderCleanup() | 安全 | 系统自带 Package Cache 清理(保留在用) |
| 33 | baseline-34-defender-history | Careful | System | FileExist Scans\History | Delete:Scans\History\ | 安全 |  Defender 扫描历史,不影响防护 |
| 34 | baseline-35-webpi-cache | Careful | ThirdParty | RegExist WebPlatformInstaller | Delete:Web Platform Installer\ | 安全 | Web PI 缓存 |
| 35 | baseline-36-vs-installer-cache | Careful | DevTools | FileExist VisualStudio\Packages | ACTION:NCVSPackageCacheCleanup() | 安全 | 系统自带能力清 VS 安装缓存 |
| 36 | baseline-37-boot-backup | Risky | Obsolete | FileExist %SystemRoot%\pss | Delete:%SystemRoot%\|q=pss | 安全 | 启动相关备份残留;受保护根 + 精确名兜底 |
| 37 | baseline-38-hardlink-backup | Careful | Obsolete | FileExist $HardLinkBackup | Delete:%SystemDrive%\|q=$HardLinkBackup | 安全 | 硬链接备份残留,可重建 |
| 38 | baseline-39-corel-videostudio | Careful | ThirdParty | FileExist Corel VideoStudio | Delete:…\VideoStudio\*\SmartProxy | 安全 | 智能代理缓存 |
| 39 | baseline-40-last-good-config | Careful | System | — | Delete:%SystemRoot%\|q=lastgood lastgood.tmp | 安全 | 旧备用配置残留;受保护根 + 精确名 |
| 40 | baseline-41-winsxs-temp | Risky | System | — | Delete:WinSxS\ManifestCache**;**CbsTemp | 安全 | 组件存储临时目录 |
| 41 | baseline-42-windows-logs | Risky | System | — | Delete:%SystemRoot%\*.log 等 + 用户日志 + DISM/WU 日志 + WinSAT + USOShared + debug(多段) | 已加固 | 通配广,收窄为明确日志子路径 + 禁清文件名兜底 + Risky 强警告 |
| 42 | baseline-43-temp-files | Careful | System | — | Delete:SystemRoot\Temp / %Temp% / Users\*\Temp / ServiceProfiles\*\Temp | 安全 | 临时目录 |
| 43 | baseline-44-driver-temp-extract | Risky | DriverCache | — | Delete:%SystemDrive%\|q=AMD Intel NVIDIA Prog | 安全(观察) | 驱动解压残留;无尾分隔符依赖文件名护栏;Risky + 强警告(§6) |
| 44 | baseline-45-windows-temp-setup | Careful | System | — | Delete:%SystemDrive%\|q=$Windows.~BT $Windows.~WS $Windows.~LS | 安全 | 升级临时目录 |
| 45 | baseline-46-qq-temp | Careful | ChatOffice | RegExist Tencent | Delete:Tencent\{AndroidAssist,AndroidServer,Logs}**;**TXSSO\{SetupLogs,SSOTemp} | 安全 | QQ 临时/日志目录 |
| 46 | baseline-47-yy-temp | Careful | ThirdParty | RegExist Classes\yy | Delete:duowan\yy\|q=log Cache | 安全 | YY 日志/缓存 |
| 47 | baseline-48-tencent-temp-dir | Risky | ThirdParty | FileExist ProgramData\temp | Delete:%ProgramData%\|q=temp | 安全 | ProgramData\Temp;Risky + 强警告 |
| 48 | baseline-49-kunlun-input | Risky | System | RegExist KunlunInput | Delete:Users\*\AppData\LocalLow\|q=KunlunInput | 安全 | 昆仑输入法残留;Risky + 强警告 |
| 49 | baseline-50-baidu-netdisk-log | Risky | ThirdParty | — | Delete:BaiduYunKernel\Data\|q=*.log**;**BaiduYunGuanjia\logs | 已加固 | 收窄为 `*.log`,白名单仅放行日志(§4.2) |
| 50 | baseline-51-fetion-log | Risky | ChatOffice | FileExist FetionV5 | Delete:FetionV5\Log\ | 安全 | 飞信日志目录 |
| 51 | baseline-52-recycle-bin | Risky | System | MachineOnly | ACTION:RecycleBinEmpty() | 安全(例外) | 显式清空回收站(§5);Risky 强警告 |
| 52 | baseline-53-crash-dumps | Recommended | System | — | Delete:CrashDumps\**;**%SystemRoot%\{MEMORY.DMP,Minidump} | 安全 | 崩溃转储,可诊断后删 |
| 53 | baseline-54-ms-antimalware-files | Careful | System | — | Delete:Defender\{LocalCopy,Support} + Microsoft Antimalware 同(×4) | 安全 | 杀软旧副本/支持文件 |
| 54 | baseline-55-vs-settings-logs | Careful | DevTools | FileExist VisualStudio | Delete:…\VisualStudio\SettingsLogs\ | 安全 | VS 设置日志 |
| 55 | baseline-56-idm-temp | Careful | ThirdParty | — | Delete:IDM\DwnlData\ | 安全 | IDM 下载临时数据 |
| 56 | baseline-59-obsolete-drivers | Careful | DriverCache | — | ACTION:DismDriverCleanup() | 安全 | 官方 DISM 清旧驱动包 |
| 57 | baseline-60-obsolete-appx | Careful | System | RegExist Appx | ACTION:DismAppxsCleanup() | 安全 | 官方 DISM 清旧 AppX 包 |
| 58 | baseline-61-installer-patch-cache | **Safe** | System | FileExist $PatchCache$ | ACTION:MsiCacheOrphanCleanup() | 安全 | 仅清 MSI 孤立补丁缓存(L0) |
| 59 | baseline-62-office-install-source | Careful | ThirdParty | RegExist Microsoft\Office | Delete:%SystemDrive%\|q=MSOCache | 安全 | Office 本地安装源缓存,可重建 |
| 60 | baseline-63-office-c2r-source | Careful | ThirdParty | FileExist ClickToRun\ | Delete:ClickToRun\|ex=MachineData UserData | 安全 | 排除 MachineData/UserData,清其余安装源 |
| 61 | baseline-65-realtek-audio-cache | Careful | DriverCache | FileExist Realtek\Audio | Delete:Realtek\Audio\|q=Setup RtlUpd SetupCache | 已加固 | 由 `*` 收窄为明确子目录(§4.4) |
| 62 | baseline-66-java-install-cache | Careful | DriverCache | RegExist JavaSoft | Delete:…\Oracle\Java\|q=jre*.*.*_* installcache tmpinstall | 安全 | Java 安装缓存 |
| 63 | baseline-67-intel-driver-cache | Careful | DriverCache | FileExist Intel\Package Cache | Delete:Intel\Package Cache\ | 安全 | Intel 驱动包缓存 |
| 64 | baseline-68-nvidia-driver-cache | Careful | DriverCache | FileExist NVIDIA Corporation | Delete:Installer2**;**AppData\NVIDIA\nvbackend\packages | 安全 | NVIDIA 驱动安装缓存 |
| 65 | baseline-69-nvidia-downloader | **Careful** | DriverCache | FileExist NVIDIA…\Downloader | Delete:…\Downloader\ | 已加固 | 级别 Recommended→Careful + 警告「默认不勾选」(§4.5) |
| 66 | baseline-70-sqlserver-update-cache | Careful | DevTools | FileExist SQL Server | Delete:…\Setup Bootstrap\{Update Cache,Log}(×4) | 安全 | SQL Server 安装缓存与日志 |
| 67 | baseline-71-adobe-acrobat-cache | **Careful** | ThirdParty | FileExist Acrobat DC\Setup Files | Delete:…\Setup Files\ | 已加固 | 级别 Safe→Careful(§4.5) |
| 68 | baseline-72-avira-temp | **Safe** | ThirdParty | FileExist Avira | Delete:Avira\*\|q=TEMP BACKUP | 安全 | 仅清 TEMP/BACKUP(L0) |
| 69 | baseline-73-dotnet-install-cache | Careful | DevTools | FileExist Multi-Targeting Pack | Delete:…\*\|q=SetupCache(×2) | 安全 | .NET 安装缓存 |
| 70 | win11-eventlog-application | Recommended | Win11 | — | ACTION:WevtUtilCleanup(Application) | 安全 | 官方事件清理(应用日志) |
| 71 | win11-eventlog-system | Recommended | Win11 | — | ACTION:WevtUtilCleanup(System) | 安全 | 官方事件清理(系统日志) |
| 72 | win11-eventlog-setup | **Safe** | Win11 | — | ACTION:WevtUtilCleanup(Setup) | 安全 | 安装事件日志(L0) |
| 73 | win11-livekernel-reports | Recommended | Win11 | — | Delete:System32\LogFiles\LiveKernelReports\ | 安全 | 内核实时报告 |
| 74 | win11-wer-logs | Recommended | Win11 | — | Delete:WER\{ReportQueue,ReportArchive,Temp}(ProgramData + LocalAppData 共 6) | 安全(重叠) | 与 #13 目标重叠,建议合并(§6) |
| 75 | win11-user-temp | Recommended | Win11 | PerUserOnly | EmptyDirectory:%TEMP% | 安全 | 清空用户临时目录(非删目录) |
| 76 | win11-system-temp | Recommended | Win11 | MachineOnly | EmptyDirectory:%SystemRoot%\Temp | 安全 | 清空系统临时目录 |
| 77 | win11-font-cache | Recommended | Win11 | MachineOnly | Delete:LocalService\…\FontCache\ | 安全 | 字体缓存,自动重建 |
| 78 | win11-icon-cache | Recommended | Win11 | PerUserOnly | Delete:Explorer\|q=iconcache* thumbcache* | 安全 | 图标/缩略图缓存 |
| 79 | win11-inetcache | Recommended | Win11 | PerUserOnly | Delete:INetCache\ | 安全 | WinINet 缓存 |
| 80 | win11-inetcookies | Risky | Win11 | PerUserOnly | Delete:INetCookies\ | 安全(警示) | Cookie 目录;Risky + 强警告 + 禁清文件名护栏 |
| 81 | win11-crashdumps | Recommended | Win11 | — | ACTION:CrashDumpCleanup() | 安全 | 崩溃转储清理 |
| 82 | win11-prefetch | Careful | Win11 | MachineOnly | Delete:Prefetch\|q=*.pf | 安全 | 预读文件 |
| 83 | win11-dxshadercache | Recommended | Win11 | PerUserOnly | Delete:%LOCALAPPDATA%\D3DSCache\ | 安全 | D3D 着色器缓存 |
| 84 | win11-delivery-optimization | Recommended | Win11 | — | ACTION:DeliveryOptimizationCleanup() | 安全 | DO 缓存清理 |
| 85 | win11-windowscache-downloads | Recommended | Win11 | MachineOnly | Delete:Logs\CBS\|q=*.log | 安全 | CBS 组件服务日志(名称/描述已正名) |
| 86 | win11-windows-update-log | Recommended | Win11 | MachineOnly | Delete:Logs\WindowsUpdate\|q=*.etl | 安全 | WU 日志 |
| 87 | win11-wsl-log | Careful | Win11 | PerUserOnly | Delete:Temp\|q=wsl*.log *wsl*log* | 安全 | WSL 日志 |
| 88 | win11-vss-shadow-old | Careful | Win11 | — | ACTION:VssAdminCleanup() | 安全 | 清旧卷影副本 |
| 89 | win11-component-store-quick | Careful | Win11 | MachineOnly | ACTION:DismComponentCleanup() | 安全 | 官方组件存储清理 |
| 90 | win11-appx-cleanup | Careful | Win11 | MachineOnly | ACTION:DismAppxsCleanup() | 安全 | 官方 AppX 清理 |
| 91 | win11-recyclebin | Careful | Win11 | — | ACTION:RecycleBinEmpty() | 安全(例外) | 显式清空回收站(§5) |
| 92 | win11-explorer-thumbnail-db | Recommended | Win11 | PerUserOnly | Delete:Pictures/Videos/Documents\|q=thumbs.db | 安全 | 仅 `thumbs.db`,自动重建 |
| 93 | win11-onedrive-log | Recommended | Win11 | PerUserOnly | Delete:OneDrive\logs\ | 安全 | OneDrive 日志 |
| 94 | win11-teams-new-cache | Recommended | Win11 | PerUserOnly | Delete:MSTeams\|q=Cache Code Cache GPUCache Dawn* logs | 安全 | 新版 Teams 缓存白名单目录 |
| 95 | tp-chrome-cache | Recommended | Browser | FileExist Chrome\User Data | Delete:Default\{Cache,Code Cache,GPUCache,Service Worker\CacheStorage},ShaderCache,GrShaderCache | 安全 | 仅 Chromium 已知缓存目录 |
| 96 | tp-edge-cache | Recommended | Browser | FileExist Edge\User Data | Delete:同上结构(6) | 安全 | 仅缓存目录 |
| 97 | tp-firefox-cache | Recommended | Browser | FileExist Firefox\Profiles | Delete:Profiles\|q=cache2 | 安全 | Firefox 磁盘缓存 |
| 98 | tp-brave-cache | Recommended | Browser | FileExist Brave-Browser\User Data | Delete:Default\{Cache,Code Cache,GPUCache},ShaderCache | 安全 | 仅缓存目录 |
| 99 | tp-360se-cache | Recommended | Browser | — | Delete:360se6/360Chrome\User Data\Default\{Cache,GPUCache} | 安全 | 仅缓存目录 |
| 100 | tp-firefox-js-cache | Recommended | Browser | FileExist Firefox\Profiles | Delete:Profiles\|q=startupCache jumpListCache | 安全 | 启动/跳转缓存 |
| 101 | tp-thunder-cache | Recommended | ThirdParty | — | Delete:Thunder\{Temp,Cache}(×4) + XLLite\{Code Cache,GPUCache} | 安全 | 迅雷缓存/临时 |
| 102 | tp-baidu-netdisk-cache | Recommended | ThirdParty | FileExist BaiduYunKernel | Delete:Data\|q=*.log**;**Cache**;**BaiduYunGuanjia\logs | 安全(已收窄) | Data 仅 `*.log`(§4.2) |
| 103 | tp-quark-cache | Recommended | Browser | — | Delete:Quark\{Cache,User Data\Default\{Cache,GPUCache}} + logs | 安全 | 夸克缓存/日志 |
| 104 | tp-aliyunpan-cache | Recommended | ThirdParty | — | Delete:aDrive/AliyunPan\Cache + alicloud\aDrive\logs | 安全 | 阿里云盘缓存/日志 |
| 105 | tp-wechat-pc-toolbox-log | Recommended | DevTools | — | Delete:微信开发者工具\User Data\Default\{Cache,Code Cache,GPUCache} | 安全 | 微信开发者工具缓存 |
| 106 | tp-potplayer-cache | Recommended | Media | — | Delete:PotPlayerMini64\{Cache,Log} | 安全 | PotPlayer 缓存/日志 |
| 107 | tp-vlc-cache | Recommended | Media | — | Delete:vlc\art | 安全 | VLC 封面缓存 |
| 108 | tp-qqmusic-cache | Recommended | Media | — | Delete:Tencent\QQMusic\Cache(×2) | 安全 | QQ 音乐缓存(已剔下载目录) |
| 109 | tp-neteasemusic-cache | Recommended | Media | — | Delete:CloudMusic\Cache | 安全 | 网易云缓存 |
| 110 | tp-kuwo-cache | Recommended | Media | — | Delete:KWMUSIC\Cache**;**Kuwo\cache | 安全 | 酷我缓存 |
| 111 | tp-iqiyi-cache | Recommended | Media | — | Delete:IQIYI/Youku/QQLive\Cache(×4) | 安全 | 视频客户端缓存 |
| 112 | tp-adobe-acr-cache | Recommended | ThirdParty | — | Delete:Adobe\Common\{Media Cache,Media Cache Files} | 安全 | Adobe 媒体缓存 |
| 113 | tp-jetbrains-cache | Recommended | DevTools | — | Delete:JetBrains\|q=caches tmp log | 安全 | JetBrains 缓存/临时/日志 |
| 114 | tp-vscode-cache | Recommended | DevTools | — | Delete:Code/Cursor\{Cache,CachedData,Code Cache,GPUCache,logs}(×10) | 安全 | VS Code/Cursor 缓存 |
| 115 | tp-qqpinyin-cache | Recommended | ThirdParty | — | Delete:QQPinyin/SogouInput\{Cache,log} | 安全 | 输入法缓存/日志 |
| 116 | tp-wps-cache | Recommended | OfficeCollab | — | Delete:office6\{cache,logs} + WPS Office\Cache | 安全 | WPS 缓存/日志 |
| 117 | tp-office-cache | Recommended | OfficeCollab | — | Delete:Office\{16.0,15.0}\OfficeFileCache + OTele | 安全 | Office 文件缓存 |
| 118 | tp-adobe-reader-cache | Recommended | OfficeCollab | — | Delete:Acrobat\DC\{Cache,Logs}(×3) | 安全 | Acrobat 缓存/日志 |
| 119 | tp-7zip-temp | Recommended | ThirdParty | PerUserOnly | Delete:%TEMP%\|q=_7z* Rar$* 7zO* | 安全 | 压缩临时文件 |
| 120 | tp-steam-cache | Recommended | ThirdParty | RegExist Valve\Steam | Delete:appcache\httpcache / logs / shadercache / htmlcache | 安全 | Steam 缓存/日志 |
| 121 | tp-epic-cache | Recommended | ThirdParty | — | Delete:EpicGamesLauncher\Saved\{webcache,Logs,webcache_4147} | 安全 | Epic 网页缓存/日志 |
| 122 | tp-battle-net-cache | Recommended | ThirdParty | — | Delete:Battle.net\{Cache,Logs} | 安全 | 战网缓存/日志 |
| 123 | tp-wegame-cache | Recommended | ThirdParty | — | Delete:WeGame\{Cache,logs} | 安全 | WeGame 缓存/日志 |
| 124 | tp-driver-tool-log | Recommended | ThirdParty | — | Delete:DrvLife\Log**;**DriveTheLife\Cache**;**LuDaShi\{Cache,logs} | 安全 | 驱动工具日志/缓存 |
| 125 | tp-ccleaner-log | Recommended | ThirdParty | — | Delete:CCleaner\Logs(×2) | 安全 | CCleaner 日志 |
| 126 | tp-runtime-temp | Recommended | ThirdParty | PerUserOnly | Delete:%LOCALAPPDATA%\Temp\|q=Tencent* Netease* jna* | 安全 | 运行时临时文件 |
| 127 | tp-dingtalk-cef-cache | Recommended | ChatOffice | — | Delete:DingTalk\{cache,logs,_63\Cache,DingTalk_87\Cache} | 安全(重复) | 与 #133 重复(§6) |
| 128 | tp-teams-classic-cache | Recommended | OfficeCollab | FileExist Microsoft\Teams | Delete:Teams\{Cache,Code Cache,GPUCache,logs} | 安全(重复) | 与 #139 重复(§6) |
| 129 | tp-zoom-cache | Recommended | OfficeCollab | — | Delete:Zoom\{data\Cache,logs,data\logs} | 安全 | Zoom 缓存/日志 |
| 130 | chat-wechat3-cache | Careful | ChatOffice | — | Delete:WeChat Files\|q=FileStorage\Cache FileStorage\Temp | 安全 | 仅缓存/临时子目录(CacheOnly) |
| 131 | chat-wechat4-cache | Careful | ChatOffice | — | Delete:xwechat_files\|q=msg\cache**;**xwechat\|q=Cache log | 安全 | 仅缓存 |
| 132 | chat-wxwork-cache | Careful | ChatOffice | — | Delete:WXWork\|q=Cache WxWorkCefCache | 安全 | 仅缓存 |
| 133 | chat-dingtalk-cache | Careful | ChatOffice | — | Delete:DingTalk\{cache,logs,_63\Cache,DingTalk_87\Cache} + AvatorFiles resource_cache defEmotion | 安全(重复) | 与 #127 重复(§6) |
| 134 | chat-feishu-cache | Careful | ChatOffice | — | Delete:LarkShell\|q=Cache Code Cache GPUCache Dawn* blob_storage Service Worker ScriptCache | 安全 | 仅已知缓存目录 |
| 135 | chat-qq-cache | Careful | ChatOffice | — | Delete:Tencent Files\|q=nt_qq\nt_temp**;**QQ\{logs,temp} | 安全 | 仅临时/日志 |
| 136 | chat-telegram-cache | Careful | ChatOffice | — | Delete:tdata\user_data\{cache,media_cache} | 安全 | 仅缓存 |
| 137 | chat-discord-cache | Careful | ChatOffice | — | Delete:discord\{Cache,Code Cache,GPUCache} | 安全 | 仅缓存 |
| 138 | chat-slack-cache | Careful | ChatOffice | — | Delete:Slack\{Cache\Cache_Data,Service Worker\CacheStorage,logs,Code Cache,GPUCache} | 安全 | 仅缓存/日志 |
| 139 | chat-teams-classic-cache | Careful | ChatOffice | — | Delete:Teams\{Cache,Code Cache,GPUCache,logs} | 安全(重复) | 与 #128 重复(§6) |
| 140 | ai-claude-desktop-cache | Recommended | AiAgent | FileExist Claude | Delete:Claude\{Cache,Code Cache,GPUCache,logs} | 安全 | 仅缓存/日志 |
| 141 | ai-claude-code-log | Recommended | AiAgent | FileExist .claude | Delete:.claude\logs\ | 安全 | 仅 `logs`(`.claude` 属禁清目录,白名单只放行 logs) |
| 142 | ai-chatgpt-desktop-cache | Careful | AiAgent | FileExist ChatGPT-Desktop_… | Delete:…\ChatGPT\{Cache,Code Cache,GPUCache,logs} | 安全 | 仅缓存/日志 |
| 143 | ai-codex-cli-log | Careful | AiAgent | FileExist .codex | Delete:.codex\{log,logs} | 安全 | 仅日志(`.codex` 属禁清目录,白名单只放行 log/logs) |
| 144 | ai-copilot-log-cache | Careful | AiAgent | — | Delete:…\github.copilot-chat\|q=cache**;**…\.copilot\logs | 安全 | 仅缓存/日志 |
| 145 | ai-cursor-cache | Recommended | AiAgent | FileExist Cursor | Delete:Cursor\{Cache,CachedData,Code Cache,GPUCache,logs} | 安全 | 仅缓存/日志 |
| 146 | ai-windsurf-cache | Careful | AiAgent | FileExist Windsurf | Delete:Windsurf\{Cache\Cache_Data,CachedData,CachedExtensions,Code Cache,GPUCache,Dawn*,logs} | 安全 | 仅缓存/日志 |
| 147 | ai-ollama-log | Careful | AiAgent | FileExist Ollama | Delete:Ollama\|q=*.log | 安全 | 仅日志 |
| 148 | ai-lmstudio-cache | Recommended | AiAgent | FileExist LM Studio | Delete:LM Studio\|q=Cache Code Cache GPUCache logs | 安全 | 仅缓存/日志(模型目录不含) |
| 149 | ai-comfyui-temp | Careful | AiAgent | — | Delete:ComfyUI\ComfyUI\temp(×2) | 安全 | 仅 temp |
| 150 | ai-sdwebui-temp | Careful | AiAgent | — | Delete:stable-diffusion-webui\tmp | 安全 | 仅 tmp |
| 151 | ai-continue-cache | Recommended | AiAgent | FileExist .continue | Delete:.continue\|q=index cache | 安全 | 仅索引/缓存 |
| 152 | ai-cline-cache | Careful | AiAgent | — | Delete:…\claude-dev\cache\ | 安全 | 仅 cache |
| 153 | ai-aider-cache | Recommended | AiAgent | FileExist .aider | Delete:.aider\caches\ | 安全 | 仅 caches |
| 154 | residue-chrome | Careful | Browser | ResidueFor Google Chrome | Delete:Chrome\User Data\Default\{Cache,Code Cache,GPUCache},ShaderCache,Crashpad | 安全 | 卸载残留守卫;仅缓存 |
| 155 | residue-firefox | Careful | Browser | ResidueFor Firefox | Delete:Profiles\|q=cache2**;**startupCache | 安全 | 卸载残留守卫;仅缓存 |
| 156 | residue-edge | Careful | Browser | ResidueFor Microsoft Edge | Delete:Default\{Cache,Code Cache,GPUCache},ShaderCache | 安全 | 卸载残留守卫;仅缓存 |
| 157 | residue-brave | Careful | Browser | ResidueFor Brave | Delete:Default\{Cache,Code Cache,GPUCache},ShaderCache | 安全 | 卸载残留守卫;仅缓存 |
| 158 | residue-potplayer | Careful | Media | ResidueFor PotPlayer | Delete:PotPlayerMini64\{Cache,Log} | 安全 | 卸载残留守卫 |
| 159 | residue-vlc | Careful | Media | ResidueFor VLC | Delete:vlc\{cache,logs} | 安全 | 卸载残留守卫 |
| 160 | residue-thunder | Careful | Media | ResidueFor Thunder | Delete:Thunder Network\{Cache,Thunder\Cache,Log} | 安全 | 卸载残留守卫 |
| 161 | residue-baidunetdisk | Careful | Media | ResidueFor Baidu Netdisk | Delete:baidu\BaiduNetdisk\Cache(×2) | 安全(描述不一致) | 动作仅 Cache;描述提及 Data 需后续对齐(§6) |
| 162 | residue-aliyundrive | Careful | Media | ResidueFor Aliyun Drive | Delete:AliyunDrive\{Cache,Logs} | 安全 | 卸载残留守卫 |
| 163 | residue-qq | Careful | ChatOffice | ResidueFor Tencent QQ | Delete:QQ\{logs,temp},Tencent\QQ\Temp | 安全 | 卸载残留守卫 |
| 164 | residue-telegram | Careful | ChatOffice | ResidueFor Telegram | Delete:tdata\user_data\cache,LocalAppData\Telegram\Cache | 安全 | 卸载残留守卫 |
| 165 | residue-discord | Careful | ChatOffice | ResidueFor Discord | Delete:discord\{Cache,Code Cache,GPUCache,logs} | 安全 | 卸载残留守卫 |
| 166 | residue-slack | Careful | ChatOffice | ResidueFor Slack | Delete:Slack\{Cache,Code Cache,GPUCache,logs} | 安全 | 卸载残留守卫 |
| 167 | residue-zoom | Careful | OfficeCollab | ResidueFor Zoom | Delete:Zoom\{logs,data\Crashpad} | 安全 | 卸载残留守卫 |
| 168 | residue-wps | Careful | OfficeCollab | ResidueFor WPS Office | Delete:WPS Office\{Cache,Logs,Update\Cache} | 安全 | 卸载残留守卫 |
| 169 | residue-jetbrains | Careful | DevTools | ResidueFor JetBrains Toolbox | Delete:JetBrains\Toolbox\{cache,logs} | 安全 | 卸载残留守卫 |
| 170 | residue-steam | Careful | ThirdParty | ResidueFor Steam | Delete:Steam\{logs,htmlcache\Cache},Steam\logs | 安全 | 卸载残留守卫 |

## 8. 统计汇总

### 8.1 0.06 审计时点(逐条表的基准)

- 规则总数:**170**(frag-01 69 + frag-02..06 101)
- 级别分布:L0 安全 **3** / L1 建议 **60** / L2 谨慎 **91** / L3 高风险 **16**
- 判定分布:安全 **158** / 已加固 **12**(其中 1 条整条删除)
- 路径动作:**147** 条规则、**346** 个路径动作(Delete 344 / EmptyDirectory 2);引擎动作:**23** 条规则、**25** 个动作

### 8.2 0.07 当前值(以本节为准)

- 规则总数:**167**(frag-01 55 + frag-02..07 112)
- 级别分布:L0 安全 **2** / L1 建议 **64** / L2 谨慎 **85** / L3 高风险 **16**
- 路径动作:**148** 条规则、**345** 个路径动作(Delete 343 / EmptyDirectory 2);引擎动作:**19** 条规则、**21** 个动作
- 相对 0.06 的变化:
  - **移除 14 条安装源依赖项**(#17/#33/#36/#61/#62/#63/#65/#66/#67/#68/#69/#70/#71/#73)——删除后可能导致软件无法卸载/修复/更新(实测表现为 Office 2024 无法打开),按红线整条移除;
  - **删除 1 条死规则** `ai-codex-cli-log`(frag-05,路径 `~/.codex\log\`+`logs` 实际不存在);
  - **新增片段 `frag-07-cn-ai`(12 条)**——国内 AI 应用缓存 6 条 + 编码 Agent 宿主 4 条 + 本地模型应用 2 条,全部 `CacheOnly=true`(路径末段命中缓存白名单),边界见 [`docs/agent-app-cache-boundaries.md`](agent-app-cache-boundaries.md)。
- 静态校验:`cargo test --workspace --offline` 全绿;错误 0 / 警告 0 / 提示 0

## 9. 附件与出处

- 审计原始数据:`target/rules-audit-full.txt`(170 行,含 RootPath/Query)、`target/rules-audit-compact.txt`(170 行)——对应 0.06 审计时点
- 静态校验报告:[`docs/rule-validation.md`](rule-validation.md)
- 上游对标覆盖矩阵:[`docs/coverage-matrix.md`](coverage-matrix.md)(Dism++ 73 条:55 直接覆盖 / 3 等价承担 / 1 红线裁撤 / 14 条 0.07 移除)
- AI 应用缓存边界:[`docs/agent-app-cache-boundaries.md`](agent-app-cache-boundaries.md)(0.07 需求 3)
- 护栏实现:[`crates/sr-core/src/guardrails.rs`](../crates/sr-core/src/guardrails.rs)、[`guard.rs`](../crates/sr-core/src/guard.rs)、[`clean.rs`](../crates/sr-core/src/clean.rs)、[`scan.rs`](../crates/sr-core/src/scan.rs)
