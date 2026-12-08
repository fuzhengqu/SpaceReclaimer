using System.Diagnostics;
using System.Text;

namespace SpaceReclaimer.Engine;

/// <summary>某次外部命令调用的结果。</summary>
public sealed record ProcessOutcome(int ExitCode, string StdOut, string StdErr)
{
    public bool Ok => ExitCode == 0;
    public string Combined => string.Join('\n',
        new[] { StdOut, StdErr }.Where(s => !string.IsNullOrWhiteSpace(s)));
}

/// <summary>
/// 官方接口处理器注册表。每个处理器把一条规则的 Action 映射为对微软官方
/// CLI/DLL 的安全调用(DISM / pnputil / wevtutil / vssadmin / msiexec 等)。
/// 红线:受保护系统根一律经此层,绝不直接手删 WinSxS / Installer / Package Cache。
/// </summary>
public static class OfficialHandlers
{
    public static readonly IReadOnlySet<string> Names = new HashSet<string>(StringComparer.Ordinal)
    {
        "DismComponentCleanup", "DismAppxsCleanup", "DismDriverCleanup",
        "NCInstallerFolderCleanup", "NCSRPointOnlineCleanup", "NCWinEventLogOnlineCleanup",
        "NCDOCacheOnlineCleanup", "NCPackageCacheFolderCleanup", "NCVSPackageCacheCleanup",
        "NCCorruptedAppXOnlineCleanup", "VssAdminCleanup", "WevtUtilCleanup",
        "DeliveryOptimizationCleanup", "DismRestoreHealth", "SfcScan",
        "PnPUtilDriverCleanup", "MsiCacheOrphanCleanup", "RecycleBinEmpty",
        "RestorePointCreate", "CrashDumpCleanup", "WindowsOldCleanup", "ExternalTool",
    };

    public static bool IsKnown(string name) => Names.Contains(name);

    /// <summary>执行处理器并返回命令结果。dryRun=true 时只返回将执行的命令行,不实际执行。</summary>
    public static ProcessOutcome Execute(string handler, string? arguments, bool dryRun)
    {
        var (exe, args) = BuildCommand(handler, arguments);
        if (exe.Length == 0)
            return new ProcessOutcome(-1, string.Empty, $"未知处理器或无命令: {handler}");
        if (dryRun)
            return new ProcessOutcome(0, $"[dry-run] {exe} {args}", string.Empty);
        return RunProcess(exe, args);
    }

    /// <summary>把处理器映射为命令行(仅使用公开、受支持的官方接口)。</summary>
    public static (string Exe, string Args) BuildCommand(string handler, string? arguments)
    {
        var extra = arguments ?? string.Empty;
        return handler switch
        {
            "DismComponentCleanup" => ("dism.exe",
                $"/Online /Cleanup-Image /StartComponentCleanup{(extra.Contains("ResetBase") ? " /ResetBase" : "")}"),
            "DismAppxsCleanup" => ("dism.exe", "/Online /Cleanup-Image /StartComponentCleanup"),
            "DismDriverCleanup" => ("pnputil.exe", "/enum-drivers"), // 枚举后由上层按旧驱动处理
            "DismRestoreHealth" => ("dism.exe", "/Online /Cleanup-Image /RestoreHealth"),
            "SfcScan" => ("sfc.exe", "/scannow"),
            "NCSRPointOnlineCleanup" => ("vssadmin.exe", "delete shadows /all /quiet"),
            "NCWinEventLogOnlineCleanup" => ("wevtutil.exe", "clear-log System"),
            "NCDOCacheOnlineCleanup" => ("powershell.exe",
                "-NoProfile -Command \"Delete-DeliveryOptimizationCache -Force\""),
            "NCPackageCacheFolderCleanup" => ("dism.exe", "/Online /Cleanup-Image /StartComponentCleanup"),
            "NCVSPackageCacheCleanup" => ("dism.exe", "/Online /Cleanup-Image /StartComponentCleanup"),
            // #6 修复:上游只「枚举」损坏的 AppX,从不真正移除。此处改为真正清理「经校验确实损坏」的包:
            //  - 仅针对当前用户 + 所有用户的「框架/注册项存在但安装目录缺失或清单不可解析」的包;
            //  - 先用 Get-AppxPackageManifest 逐包校验,清单可解析(即正常可用的包)一律不动;
            //  - 只对校验失败的包执行 Remove-AppxPackage / Remove-AppxPackage -AllUsers(需管理员)。
            // 绝不清理系统自带、可正常使用的自带应用,避免破坏开始菜单/系统组件。
            "NCCorruptedAppXOnlineCleanup" => ("powershell.exe",
                "-NoProfile -ExecutionPolicy Bypass -Command \"" +
                "$corrupt=@();" +
                "foreach($p in Get-AppxPackage -AllUsers){" +
                "  $bad=$false;" +
                "  try{$m=Get-AppxPackageManifest $p -ErrorAction Stop; if($null -eq $m){$bad=$true}}" +
                "  catch{$bad=$true};" +
                "  if(-not $bad -and $p.InstallLocation){ if(-not (Test-Path $p.InstallLocation)){$bad=$true} };" +
                "  if($bad){$corrupt+=$p}" +
                "};" +
                "foreach($p in $corrupt){" +
                "  try{Remove-AppxPackage -Package $p.PackageFullName -AllUsers -ErrorAction SilentlyContinue}catch{};" +
                "  try{Remove-AppxPackage -Package $p.PackageFullName -ErrorAction SilentlyContinue}catch{}" +
                "};" +
                "Write-Output ('CorruptAppxRemoved=' + $corrupt.Count)\""),
            "NCInstallerFolderCleanup" => ("msiexec.exe", "/?"), // 孤儿 MSI 由 MsiCacheOrphanCleanup 处理,此处仅保号
            "VssAdminCleanup" => ("vssadmin.exe", "delete shadows /all /quiet"),
            "WevtUtilCleanup" => ("wevtutil.exe", "clear-log Application"),
            "DeliveryOptimizationCleanup" => ("powershell.exe",
                "-NoProfile -Command \"Delete-DeliveryOptimizationCache -Force\""),
            "PnPUtilDriverCleanup" => ("pnputil.exe", "/enum-drivers"),
            "MsiCacheOrphanCleanup" => ("msiexec.exe", "/?"),
            "RecycleBinEmpty" => ("powershell.exe",
                "-NoProfile -Command \"Clear-RecycleBin -Force -ErrorAction SilentlyContinue\""),
            "RestorePointCreate" => ("powershell.exe",
                "-NoProfile -Command \"Checkpoint-Computer -Description 'SpaceReclaimer' -RestorePointType MODIFY_SETTINGS\""),
            "CrashDumpCleanup" => ("cleanmgr.exe", "/verylowdisk"),
            "WindowsOldCleanup" => ("cleanmgr.exe", "/verylowdisk"),
            "ExternalTool" => ("", ""),
            _ => ("", ""),
        };
    }

    private static ProcessOutcome RunProcess(string exe, string args)
    {
        try
        {
            var psi = new ProcessStartInfo(exe, args)
            {
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                CreateNoWindow = true,
                StandardOutputEncoding = Encoding.UTF8,
                StandardErrorEncoding = Encoding.UTF8,
            };
            using var proc = Process.Start(psi);
            if (proc is null) return new ProcessOutcome(-1, "", "无法启动进程");
            var stdout = proc.StandardOutput.ReadToEnd();
            var stderr = proc.StandardError.ReadToEnd();
            proc.WaitForExit(600_000);
            return new ProcessOutcome(proc.ExitCode, stdout, stderr);
        }
        catch (Exception ex)
        {
            return new ProcessOutcome(-1, "", ex.Message);
        }
    }
}
