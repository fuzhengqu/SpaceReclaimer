using Microsoft.Win32;
using SpaceReclaimer.Rules;

namespace SpaceReclaimer.Engine;

/// <summary>
/// #1 卸载残留识别目录(保守)。用于「软件已卸载、但其厂商缓存/日志目录仍留在磁盘」的清理。
///
/// 三段判据(全部满足才认为「残留」,任一不满足即视为在用,跳过):
///  1) 已知应用:目标目录属于本目录登记过的「厂商 + 应用」;
///  2) 未安装:该应用当前「未安装」(注册表卸载项 + Appx + 常见安装目录三路交叉判定均未命中);
///  3) 久未写入:目标目录最近 90 天无写入(避免误判「正在用/刚装过」)。
///
/// 红线:只允许清理厂商的 <c>cache / Cache / logs / Logs / Crashpad / GPUCache</c> 等
/// 明确缓存语义子目录;绝不触碰任何用户数据目录(用户数据名由 <see cref="Guardrails"/> 二次拦截)。
/// </summary>
public static class AppResidueCatalog
{
    /// <summary>「久未写入」判定窗口(天)。</summary>
    public const int StaleDays = 90;

    /// <summary>允许清理的残留子目录名(末段白名单;大小写不敏感)。</summary>
    private static readonly HashSet<string> ResidueDirNames = new(StringComparer.OrdinalIgnoreCase)
    {
        "cache", "caches", "code cache", "gpuCache", "gpucache", "crashpad", "crashdumps",
        "logs", "log", "temp", "tmp", "updater", "update cache", "old", "backup",
        "cacheddata", "cache_data", "shadercache", "blob_storage", "service worker",
    };

    /// <summary>
    /// 登记表:展示名 → 安装检测关键字(注册表 DisplayName / 目录名 / Appx Name 包含其一即视为「已安装」)。
    /// 关键字用「厂商 + 产品」的稳定片段,避免过短误命中。实际数据见 <see cref="ResidueRegistry"/>。
    /// </summary>
    private static (string App, string[] InstallKeys)[] KnownApps => ResidueRegistry.Known.ToArray();

    /// <summary>应用展示名 → 安装关键字的索引(公开给校验器/报表用)。</summary>
    public static IReadOnlyList<string> KnownAppNames => ResidueRegistry.AppNames;

    /// <summary>是否为已知应用展示名(大小写不敏感)。</summary>
    public static bool IsKnownApp(string appName) => ResidueRegistry.IsKnown(appName);

    /// <summary>该应用当前是否「已安装」(注册表卸载项 + Appx + 常见安装目录三路判定;任一路命中即已安装)。</summary>
    public static bool IsAppInstalled(string appName)
    {
        var keys = KeysFor(appName);
        if (keys.Length == 0) return true; // 未登记 → 保守判定为「已安装」,不予清理。

        // 1) 注册表卸载项
        if (RegistryHasUninstall(keys)) return true;

        // 2) Appx(用户级")
        if (AppxHasPackage(keys)) return true;

        // 3) 常见安装目录
        if (InstallDirExists(keys)) return true;

        return false;
    }

    /// <summary>目录最近是否「久未写入」(在 <see cref="StaleDays"/> 天内无写入 → 返回 true)。</summary>
    public static bool IsStale(string directory, int staleDays = StaleDays)
    {
        try
        {
            if (!Directory.Exists(directory)) return true;
            var cutoff = DateTime.UtcNow.AddDays(-staleDays);
            var last = new DirectoryInfo(directory).LastWriteTimeUtc;
            // 先看目录自身,再看一级子项,避免「父目录刚被创建」的假新鲜。
            if (last < cutoff) return true;
            foreach (var f in Directory.EnumerateFileSystemEntries(directory))
            {
                try
                {
                    var t = Directory.Exists(f)
                        ? new DirectoryInfo(f).LastWriteTimeUtc
                        : new FileInfo(f).LastWriteTimeUtc;
                    if (t >= cutoff) return false;
                }
                catch { /* 忽略单项异常 */ }
            }
            return true;
        }
        catch
        {
            return false; // 无法判定时按「不陈旧」处理(保守不清理)。
        }
    }

    /// <summary>
    /// 综合判定:该残留目录是否可清理 = 已知应用 + 未安装 + 久未写入 + 末段为缓存语义目录名。
    /// 返回 false 时 <paramref name="reason"/> 给出原因(供日志)。
    /// </summary>
    public static bool CanCleanResidue(string appName, string directory, out string reason)
    {
        reason = string.Empty;

        if (!IsKnownApp(appName))
        {
            reason = "未登记的应用,不判定为残留";
            return false;
        }

        var leaf = System.IO.Path.GetFileName(directory.TrimEnd('\\', '/'));
        if (!IsResidueDirName(leaf))
        {
            reason = "目录名非缓存语义(仅允许 cache/log 等子目录)";
            return false;
        }

        if (IsAppInstalled(appName))
        {
            reason = "应用仍处于已安装状态,跳过(可能正在使用)";
            return false;
        }

        if (!IsStale(directory))
        {
            reason = $"目录最近 {StaleDays} 天内有写入,视为在用,跳过";
            return false;
        }

        return true;
    }

    /// <summary>末段是否为允许清理的缓存语义目录名。</summary>
    public static bool IsResidueDirName(string name) =>
        !string.IsNullOrWhiteSpace(name) && ResidueDirNames.Contains(name.Trim());

    // ---------- 内部 ----------

    private static string[] KeysFor(string appName) => ResidueRegistry.KeysFor(appName);

    private static bool RegistryHasUninstall(string[] keys)
    {
        string[] roots =
        {
            @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            @"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        };
        foreach (var hive in new[] { RegistryHive.LocalMachine, RegistryHive.CurrentUser })
        {
            foreach (var root in roots)
            {
                try
                {
                    using var baseKey = RegistryKey.OpenBaseKey(hive, RegistryView.Default);
                    using var uninstall = baseKey.OpenSubKey(root);
                    if (uninstall is null) continue;
                    foreach (var subName in uninstall.GetSubKeyNames())
                    {
                        using var sub = uninstall.OpenSubKey(subName);
                        var display = sub?.GetValue("DisplayName") as string;
                        if (!string.IsNullOrWhiteSpace(display) && KeysMatch(display!, keys))
                            return true;
                    }
                }
                catch { /* 权限/格式异常忽略 */ }
            }
        }
        return false;
    }

    private static bool AppxHasPackage(string[] keys)
    {
        // 不走 PowerShell(慢且重);改查 Appx 注册库目录名(轻量、只读)。
        // 目录形如 %ProgramFiles%\WindowsApps\<Name>_<Version>_<arch>__<pubid>。
        try
        {
            foreach (var root in new[]
                     {
                         Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "WindowsApps"),
                         Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Packages"),
                     })
            {
                if (!Directory.Exists(root)) continue;
                foreach (var dir in Directory.EnumerateDirectories(root))
                {
                    if (KeysMatch(Path.GetFileName(dir), keys)) return true;
                }
            }
        }
        catch { /* 无权限枚举忽略 */ }
        return false;
    }

    private static bool InstallDirExists(string[] keys)
    {
        var roots = new[]
        {
            Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),
            Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86),
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData) + "\\Programs"),
        };
        foreach (var root in roots)
        {
            if (string.IsNullOrEmpty(root) || !Directory.Exists(root)) continue;
            try
            {
                foreach (var dir in Directory.EnumerateDirectories(root))
                {
                    var n = Path.GetFileName(dir);
                    if (KeysMatch(n, keys)) return true;
                }
            }
            catch { /* 忽略 */ }
        }
        return false;
    }

    private static bool KeysMatch(string display, string[] keys) =>
        keys.Any(k => display.Contains(k, StringComparison.OrdinalIgnoreCase));
}
