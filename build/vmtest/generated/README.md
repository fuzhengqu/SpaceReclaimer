# 虚拟机破坏性实测 —— 说明与清单

> 本目录由 `build/vmtest` 自动生成。针对规则集中标记 `RequireBreakTest=true` 的高风险条目,
> 逐项验证「清理后系统与软件仍可正常使用、无副作用」。

## 为什么需要它

这些规则会触发不可逆或影响较大的系统变更(WinSxS 组件、系统 Appx、Installer 目录、
过期驱动、安装源缓存等)。发布前必须在**虚拟机快照**上实测,确认无回归后才可纳入默认勾选。

## 运行前置条件(缺一不可)

1. 一台**可回滚的虚拟机**(VMware/Hyper-V/VirtualBox)或已建还原点的物理机;
2. 运行前先对该机打**快照**;
3. 以**管理员**身份运行 PowerShell;
4. 已用一键构建脚本产出 `srcli.exe` 与 `rules/`。

## 运行方式

```powershell
# 全部运行(逐项,每项自动快照基线并判定)
.\run-all.ps1

# 只跑某一项
.\run-all.ps1 -Only baseline-01-winsxs-superseded

# 非 VM 上强制运行(自行承担风险)
.\run-all.ps1 -Force
```

每项会生成工件目录 `_artifacts\<规则Id>-<时间戳>\`,内含:

- `health-before.json` / `health-after.json`:清理前后健康校验结果;
- `scan-before.json` / `clean.json`:引擎扫描与清理报告;
- `verdict.json`:最终判定(`PASS` / `REGRESSION` / `CLEAN-ERROR`)。

## 判定口径

| 判定 | 含义 | 处置 |
|---|---|---|
| `PASS` | 清理成功且清理后全部健康校验通过 | 该规则可纳入默认勾选评估 |
| `REGRESSION` | 清理后某项健康校验失败 | **回滚快照**;规则需降级/加排除/改走官方接口 |
| `CLEAN-ERROR` | 清理过程本身报错 | 检查 `clean.txt`,修复处理器后重测 |

## 待实测规则清单

| # | 规则 Id | 名称 | 级别 | 类别 |
|---:|---|---|---|---|
| 1 | `baseline-01-winsxs-superseded` | #被取代的WinSxS组件 | Careful | Obsolete |
| 2 | `baseline-13-system-appx` | #系统自带Appx应用 | Careful | System |
| 3 | `baseline-17-installer-dir` | #Installer目录 | Careful | System |
| 4 | `baseline-33-package-cache` | #Package Cache目录 | Careful | System |
| 5 | `baseline-36-vs-installer-cache` | #新版Visual Studio安装源缓存 | Careful | DevTools |
| 6 | `baseline-59-obsolete-drivers` | #过期驱动 | Careful | DriverCache |
| 7 | `baseline-60-obsolete-appx` | #过期Appx应用 | Careful | System |
| 8 | `baseline-70-sqlserver-update-cache` | #Microsoft SQL Server更新缓存（by Honry、撕裂五维空间） | Careful | DevTools |
| 9 | `baseline-73-dotnet-install-cache` | #Microsoft .NET安装缓存（by 撕裂五维空间） | Careful | DevTools |
| 10 | `win11-appx-cleanup` | Microsoft Store 应用旧版本 | Careful | Win11 |

## 备注

- 清理默认**进回收站**(可恢复);如需更彻底的删除,可自行改脚本加 `--no-recycle`(不推荐)。
- 少数规则的官方处理器落到占位命令(如安装源缓存类);脚本的健康校验会暴露其是否真生效,
  若判定为 `PASS` 但 `clean.json` 显示实际清理 0 字节,说明该规则**只是没生效**,应在引擎侧补齐官方路由。
