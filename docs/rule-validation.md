# 规则校验报告

> 生成时间(UTC):2026-12-08 23:07:05
> 生成方式:`dotnet run --project build/verify/VerifyRules.csproj -- --all <rulesDir>`(全量静态校验 + 覆盖矩阵 + 本报告)。
> 规则目录:`rules/`(6 个片段文件)。

## 1. 结论

- 规则条目:**171** 条
- 校验结果:**✅ 通过** ——错误 **0**,警告 **0**,提示 **0**
- 级别分布:L0 安全 4 / L1 建议 61 / L2 谨慎 91 / L3 高风险 15
- 来源分布:Dism++ 基线 **70** 条 / 本项目新增 **101** 条

## 2. 静态校验详情

校验项(由 `RuleSetLoader.ValidateItems` 强制):

- Id / Name / Description 非空;Id 全局唯一;
- L3(高风险)规则必须有非空 Warning;
- 每条规则至少有 1 个路径动作或引擎动作;
- 聊天/办公类规则的路径动作必须 `CacheOnly=true`(仅允许命中已知缓存目录);
- 路径末段命中禁用目录(聊天库/数据库/密钥等)的被拦截,除非在 `ForbiddenDirectoryAllowedPaths` 白名单内;
- 受保护系统路径不得使用 `PathKind.Delete`,除非在 `ProtectedSystemRootAllowedSubpaths` 白名单内;
- 级别低于「谨慎」的规则若标记 `RequireBreakTest`,给出警告(破坏性实测应针对高风险项)。

**本次校验未产生任何错误、警告或提示。**

## 3. 规则构成统计

### 3.1 按级别

| 级别 | 含义 | 默认勾选 | 条数 |
|---|---|---|---:|
| L0 安全 | 删除后无任何功能影响 | ✅ | 4 |
| L1 建议 | 删除后几乎无影响(会自动重建) | ✅ | 61 |
| L2 谨慎 | 删除后可恢复但有代价(需重登/重下) | ⬜ | 91 |
| L3 高风险 | 不可逆或影响系统,需强警告 | ⬜ | 15 |

### 3.2 按大类

| 大类 | 条数 |
|---|---:|
| System | 28 |
| Win11 | 25 |
| ThirdParty | 25 |
| ChatOffice | 17 |
| AiAgent | 14 |
| DevTools | 12 |
| Browser | 11 |
| Media | 11 |
| OldVersionBackup | 9 |
| DriverCache | 7 |
| OfficeCollab | 7 |
| Obsolete | 5 |

### 3.3 动作构成

- 含路径动作的规则:148 条(共 350 个路径动作)
- 含引擎动作的规则:23 条(共 25 个引擎动作)

| 路径动作类型 | 条数 |
|---|---:|
| Delete | 348 |
| EmptyDirectory | 2 |

### 3.4 引擎处理器(官方接口优先)

| 处理器 | 说明 |
|---|---|
| `CrashDumpCleanup` | 崩溃转储文件清理 |
| `DeliveryOptimizationCleanup` | 传递优化(DO)缓存清理 |
| `DismAppxsCleanup` | DISM 应用包缓存清理(清理 AppX/MSIX 旧版本) |
| `DismComponentCleanup` | DISM 组件存储清理(官方接口,清理被取代的 WinSxS 组件) |
| `DismDriverCleanup` | pnputil 驱动包清理(清理未使用的第三方驱动) |
| `ExternalTool` | 外部工具桥接(调用规则指定的官方命令行) |
| `MsiCacheOrphanCleanup` | 孤立 MSI 安装缓存清理 |
| `NCCorruptedAppXOnlineCleanup` | 损坏的 AppX 包清理 |
| `NCDOCacheOnlineCleanup` | 传递优化缓存清理(Delivery Optimization 官方接口) |
| `NCInstallerFolderCleanup` | Windows\Installer 孤立安装缓存清理(走 MSI 官方语义) |
| `NCPackageCacheFolderCleanup` | ProgramData\Package Cache 安装源缓存清理 |
| `NCSRPointOnlineCleanup` | 系统还原点清理(vssadmin 删除历史还原点) |
| `NCVSPackageCacheCleanup` | Visual Studio 包缓存清理 |
| `RecycleBinEmpty` | 清空回收站 |
| `RestorePointCreate` | 创建系统还原点(清理前回滚点) |
| `VssAdminCleanup` | vssadmin 卷影副本清理 |
| `WevtUtilCleanup` | wevtutil 事件日志清理 |

## 4. 需虚拟机破坏性实测的规则(`RequireBreakTest=true`)

共 **9** 条。这些规则在纳入默认勾选前,须在快照/虚拟机中做实测,确认清理后可正常使用、无副作用。

| 规则 Id | 名称 | 级别 | 类别 |
|---|---|---|---|
| `baseline-01-winsxs-superseded` | #被取代的WinSxS组件 | Careful | Obsolete |
| `baseline-17-installer-dir` | #Installer目录 | Careful | System |
| `baseline-33-package-cache` | #Package Cache目录 | Careful | System |
| `baseline-36-vs-installer-cache` | #新版Visual Studio安装源缓存 | Careful | DevTools |
| `baseline-59-obsolete-drivers` | #过期驱动 | Careful | DriverCache |
| `baseline-60-obsolete-appx` | #过期Appx应用 | Careful | System |
| `baseline-70-sqlserver-update-cache` | #Microsoft SQL Server更新缓存（by Honry、撕裂五维空间） | Careful | DevTools |
| `baseline-73-dotnet-install-cache` | #Microsoft .NET安装缓存（by 撕裂五维空间） | Careful | DevTools |
| `win11-appx-cleanup` | Microsoft Store 应用旧版本 | Careful | Win11 |

## 5. 聊天 / 办公类(白名单缓存)安全审查

共 **17** 条。全部强制 `CacheOnly=true`,仅允许命中已知缓存目录(如 `Cache`、`Code Cache`、`GPUCache`、`logs` 等),永不触及聊天记录、接收文件、数据库本体。

| 规则 Id | 名称 | 级别 |
|---|---|---|
| `tp-dingtalk-cef-cache` | 钉钉 CEF 内核缓存与日志 | Recommended |
| `baseline-46-qq-temp` | #QQ临时数据 | Careful |
| `chat-wechat3-cache` | 微信 3.x 缓存（不含聊天记录与接收文件） | Careful |
| `chat-wechat4-cache` | 微信 4.x 缓存（不含聊天记录与接收文件） | Careful |
| `chat-wxwork-cache` | 企业微信缓存（不含核心数据库与微盘文件） | Careful |
| `chat-dingtalk-cache` | 钉钉缓存与日志（不含会话数据库与配置文件） | Careful |
| `chat-feishu-cache` | 飞书 / Lark 缓存（不含登录态与本地库） | Careful |
| `chat-qq-cache` | QQ 缓存（不含聊天记录数据库与接收文件） | Careful |
| `chat-telegram-cache` | Telegram 媒体缓存（云端可重下） | Careful |
| `chat-discord-cache` | Discord 缓存（Electron） | Careful |
| `chat-slack-cache` | Slack 缓存（含常见巨大 Service Worker 缓存） | Careful |
| `chat-teams-classic-cache` | Microsoft Teams（经典版）缓存与日志 | Careful |
| `residue-qq` | QQ 卸载残留（缓存/日志） | Careful |
| `residue-telegram` | Telegram 卸载残留（缓存/日志） | Careful |
| `residue-discord` | Discord 卸载残留（缓存/日志） | Careful |
| `residue-slack` | Slack 卸载残留（缓存/日志） | Careful |
| `baseline-51-fetion-log` | #飞信日志 | Risky |

