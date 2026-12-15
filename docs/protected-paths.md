# SpaceReclaimer — 受保护路径白名单（三层护栏）

> 本文档是 SpaceReclaimer 的**安全底座**。所有安全判定都**编译内置、只读**，写在
> `sr-core::guardrails` 中；**XML 规则无法声明、无法绕过、无法关闭**。任何越界行为都会
> 被引擎在枚举阶段直接拦截。
>
> 红线（贯穿全项目）：**只清垃圾文件与无用缓存；绝不动用户数据 —— 宁可漏清，绝不错清。**

---

## 0. 三层护栏总览

| 层 | 名称 | 作用 | 位置 |
|---|---|---|---|
| 第 1 层 | **缓存语义白名单** | `CacheOnly` 规则只允许清理「已知缓存语义」的目录 | `Guardrails.CacheDirectoryNames` / `CacheNamePatterns` |
| 第 2 层 | **禁清模式** | 命中即拒绝：用户数据 / 凭据 / 数据库 / 密钥 / 模型 | `ForbiddenFilePatterns` / `ForbiddenDirectoryPatterns` |
| 第 3 层 | **受保护系统根** | 禁止普通文件删除，必须走官方 API（DISM / pnputil / msiexec / vssadmin …） | `ProtectedSystemRoots` + `ProtectedSystemRootAllowedSubpaths` |

判定顺序：**先命中禁清模式 → 拒绝**；**命中受保护根 → 强制官方路由**；**`CacheOnly` 规则 → 要求目录名命中缓存白名单**。三层是「与」关系，任一层不过即不放行。

---

## 1. 第 1 层：缓存语义白名单（`CacheOnly=true` 规则专用）

仅当被清对象**最后一段目录名**命中以下集合（或模式）时，`CacheOnly` 规则才生效。

### 1.1 精确名集合 `CacheDirectoryNames`

```
Chromium / CEF / Electron 通用
  Cache, Cache_Data, Code Cache, GPUCache, ShaderCache,
  DawnCache, DawnGraphiteCache, DawnWebGPUCache, GraphiteDawnCache,
  CachedData, CachedExtensions, CachedExtensionVSIXs,
  GrShaderCache, component_crx_cache,
  Service Worker, ScriptCache, blob_storage,
  CacheStorage, Managed Extension Cache, Extension Scripts

通讯 / 办公
  WxWorkCefCache, Avator, Avatar, AvatarFiles, Emotion, defEmotion,
  resource_cache, ImageFiles, Video, Image, Pic, Temp, temp, TEMP,
  Log, logs, Logs, log,
  SetupLogs, SSOTemp, nt_temp, TempCache, cache_data

通用临时 / 编译缓存
  __pycache__, .cache, tmp, installcache, tmpinstall,
  Thumbnails, thumbnails, Prefetch
```

### 1.2 模式 `CacheNamePatterns`

| 正则 | 命中示例 |
|---|---|
| `^_?cache(_data\|_storage)?$` | `cache`、`_cache`、`.cache_data`、`cache_storage` |
| `cache$` | `WxWorkCefCache`、`SetupCache`、`resource_cache` |
| `^logs?$` | `log`、`logs` |
| `logs?$` | `SetupLogs`、`install.logs` |
| `^temp\d*$` | `temp`、`Temp7`、`temp0` |
| `temp$` | `SSOTemp`、`nt_temp`、`TempCache` |

> **为什么需要模式**：不同软件缓存目录命名五花八门（`nt_qq\nt_temp`、`<app>\CacheStorage`、
> `SSOTemp`）。模式在「宁可漏清」的前提下尽量覆盖真实缓存目录名，同时不放过任何含用户数据
> 可能的名字（这些名字回到第 2 层被禁清模式拒绝）。

---

## 2. 第 2 层：禁清模式（任何级别、任何规则都拒绝）

### 2.1 禁清文件 `ForbiddenFilePatterns`

| 正则 | 拦截目标 |
|---|---|
| `\.db(-wal\|-shm)?$` | SQLite / 通用数据库及其 WAL |
| `\.sqlite3?(-wal\|-shm)?$` | SQLite 数据库 |
| `\.vscdb$` | VS Code 状态库 |
| `^Cookies(-journal)?$` | 浏览器 / Electron Cookie（**账号凭据**） |
| `^Login Data( For Account)?$` | Chromium 登录数据 |
| `^(History\|Bookmarks\|places\.sqlite\|logins\.json\|key4\.db\|cookies\.sqlite)$` | 浏览器历史 / 书签 / 密码库 |
| `^(Local Storage\|Session Storage\|IndexedDB\|leveldb)$` | 浏览器 / Electron 本地存储 |
| `(^\|[\\/])\.env($\|\.)` | `.env` 环境变量文件（常含密钥） |
| `key` | 任何含 `key` 的文件（密钥） |
| `token` | 任何含 `token` 的文件（令牌） |
| `credential` | 任何含 `credential` 的文件（凭据） |
| `^settings.*\.json$` | 应用设置 |
| `config.*\.(json\|ya?ml\|ini)$` | 应用配置 |

> 说明：`Cookies` / `Login Data` 等**账号凭据类**即便将来以 L3 规则清理，也**必须**先在此白名单
> 中显式放行，且默认不勾选、强提示（Q7 决策）。当前实现一律拒绝。

### 2.2 禁清目录 `ForbiddenDirectoryPatterns`

| 正则 | 拦截目标 |
|---|---|
| `^models?$` | AI 模型权重（不可再生） |
| `^outputs?$` | 生成产物 / 用户输出 |
| `^(output\|userdata\|user_data\|MachineData)$` | 用户数据 |
| `^(File\|Files\|FileRecv\|FileStorage\|Msg\|MsgAttach\|nt_db\|DBFiles\|Storage\|DB\|Data\|data)$` | **聊天记录 / 接收文件 / 附件 / 数据库 / 数据目录** |
| `^db_storage$` | 数据库存储 |
| `(^\|[\\/])\.claude($\|[\\/])` | Claude 会话数据 |
| `(^\|[\\/])\.codex($\|[\\/])` | Codex 会话数据 |
| `^sessions?$` | 会话记录 |
| `^cascade$` | Windsurf 会话（Cascade） |
| `^projects$` | 项目数据 |
| `^blobs$` | 二进制数据（常为模型/缓存 blob） |
| `^manifests$` | 清单 |

### 2.3 「已核实安全」的精确路径白名单 `ForbiddenDirectoryAllowedPaths`

同名目录在个别应用下**仅存日志/缓存**，经人工核实后显式放行（精确路径，不扩散）：

| 精确路径 | 核实结论 |
|---|---|
| `%APPDATA%\BaiduYunKernel\Data` | 仅 `*.log` 历史日志，不含用户数据/数据库 |
| `%USERPROFILE%\.codex\log` | 仅 `*.log` 诊断日志，不含 auth/config/sessions |
| `%USERPROFILE%\.codex\logs` | 同上 |

> 判定语义：绝对路径**等于**白名单项或**位于其子路径**下才放行。

---

## 3. 第 3 层：受保护系统根（强制官方路由）

命中以下根的路径**禁止** `PathKind.Delete` 普通文件删除，规则必须改用官方动作
（`DismComponentCleanup` / `PnPUtilDriverCleanup` / `NCInstallerFolderCleanup` / `VssAdminCleanup` …）。

### 3.1 受保护根 `ProtectedSystemRoots`

```
%SystemRoot%\WinSxS                                    组件存储
%SystemRoot%\Installer                                 MSI 安装缓存
%SystemRoot%\System32                                  系统核心
%SystemRoot%\SysWOW64                                  系统核心（32 位）
%ProgramData%\Package Cache                            WIX/VS 安装源缓存
%ProgramData%\Microsoft\Network\Downloader             Delivery Optimization
%SystemRoot%\SoftwareDistribution                      Windows Update 缓存
%SystemRoot%\servicing                                 服务栈
%SystemRoot%\assembly                                  .NET 程序集缓存
```

### 3.2 「受保护根之下可普通删除」的叶子白名单 `ProtectedSystemRootAllowedSubpaths`

这些位置**只存放自动重建的缓存/临时产物**，不含用户数据、卸载信息或组件本体：

| 精确路径 | 说明 |
|---|---|
| `%SystemRoot%\WinSxS\ManifestCache` | 组件清单缓存（自动重建） |
| `%SystemRoot%\assembly\Temp` | .NET 程序集临时目录 |
| `%SystemRoot%\assembly\tmp` | 同上（不同大小写） |
| `%SystemRoot%\assembly\NativeImages_v4.0.30319_64\Temp` | 原生镜像临时目录 |
| `%SystemRoot%\System32\LogFiles\LiveKernelReports` | 实时内核故障报告（仅系统异常自动生成，可安全删除） |

> 判定语义：绝对路径**等于**白名单项或**位于其子路径**下，才允许普通删除。

---

## 4. 规则校验期约束（`RuleSetLoader.ValidateItems`）

编译期即拦截，避免坏规则进入运行时：

1. `Id` / `Name` / `Description` 非空；`Id` 全局唯一。
2. L3 规则**必须**带 `Warning`。
3. 每条规则至少有一个 `Path` 或 `Action`。
4. 聊天/办公类别（`Category=ChatOffice`）的路径**必须** `CacheOnly=true`（白名单式）。
5. 路径最后一段命中禁清目录名时，**必须**落在 `ForbiddenDirectoryAllowedPaths` 中才放行。
6. 受保护系统路径**不得**使用 `PathKind.Delete`，除非落在 `ProtectedSystemRootAllowedSubpaths` 中。

---

## 5. 运行时兜底

- 删除默认**进回收站**（`--no-recycle` 才会永久删除，默认禁用）。
- 引擎按「匹配 → 干净判定 → 回收站/官方动作」逐个执行，逐文件写操作日志。
- 官方动作**只调用系统自带工具**（dism / pnputil / msiexec / vssadmin / wevtutil …），
  绝不手删 WinSxS / Installer / Package Cache / Delivery Optimization。

> **变更纪律**：任何对 `sr-core::guardrails` 的改动都属于「收紧安全边界」或「经实测证实的必要放行」，
> 必须同步更新本文档、`docs/rule-validation.md`，并重跑 `cargo test --workspace` 全绿。
