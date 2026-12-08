using System.Xml;
using System.Xml.Serialization;

namespace SpaceReclaimer.Rules;

/// <summary>校验问题级别。</summary>
public enum IssueSeverity { Info, Warning, Error }

/// <summary>一条校验问题。</summary>
public sealed record ValidationIssue(IssueSeverity Severity, string RuleId, string Message);

/// <summary>校验结果。</summary>
public sealed class ValidationResult
{
    public List<ValidationIssue> Issues { get; } = new();
    public bool HasErrors => Issues.Any(i => i.Severity == IssueSeverity.Error);
    public int ItemCount { get; set; }
}

/// <summary>
/// 规则加载与校验。加载 rules\ 目录下的所有片段文件,合并为统一规则集,并执行安全校验。
/// </summary>
public sealed class RuleSetLoader
{
    private static readonly XmlSerializer Serializer = new(typeof(RuleDocument));

    public IReadOnlyList<RuleItem> Items { get; private set; } = Array.Empty<RuleItem>();

    /// <summary>从目录加载全部 *.rules.xml 片段。</summary>
    public ValidationResult LoadDirectory(string rulesDirectory)
    {
        var result = new ValidationResult();
        var all = new List<RuleItem>();

        if (!Directory.Exists(rulesDirectory))
        {
            result.Issues.Add(new ValidationIssue(IssueSeverity.Error, "", $"规则目录不存在: {rulesDirectory}"));
            return result;
        }

        foreach (var file in Directory.EnumerateFiles(rulesDirectory, "*.rules.xml", SearchOption.TopDirectoryOnly)
                                       .OrderBy(f => f, StringComparer.OrdinalIgnoreCase))
        {
            try
            {
                using var fs = File.OpenRead(file);
                using var reader = XmlReader.Create(fs, new XmlReaderSettings { IgnoreComments = true, IgnoreWhitespace = true });
                if (Serializer.Deserialize(reader) is not RuleDocument doc)
                {
                    result.Issues.Add(new ValidationIssue(IssueSeverity.Error, "", $"无法解析规则文件: {Path.GetFileName(file)}"));
                    continue;
                }
                doc.SourceFile = Path.GetFileName(file);
                foreach (var item in doc.Items)
                    all.Add(item);
            }
            catch (Exception ex)
            {
                var full = ex;
                var msg = new System.Text.StringBuilder();
                while (full != null) { msg.Append($" [{full.GetType().Name}] {full.Message}"); full = full.InnerException; }
                result.Issues.Add(new ValidationIssue(IssueSeverity.Error, "", $"读取 {Path.GetFileName(file)} 失败:{msg}"));
            }
        }

        Items = all;
        result.ItemCount = all.Count;
        ValidateItems(all, result);
        return result;
    }

    /// <summary>对合并后的规则集执行安全与一致性校验。</summary>
    private static void ValidateItems(IReadOnlyList<RuleItem> items, ValidationResult result)
    {
        var ids = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var item in items)
        {
            void Err(string m) => result.Issues.Add(new ValidationIssue(IssueSeverity.Error, item.Id, m));
            void Warn(string m) => result.Issues.Add(new ValidationIssue(IssueSeverity.Warning, item.Id, m));

            if (string.IsNullOrWhiteSpace(item.Id)) { Err("缺少 Id"); continue; }
            if (!ids.Add(item.Id)) Err($"Id 重复: {item.Id}");
            if (string.IsNullOrWhiteSpace(item.Name)) Err("缺少 Name");
            if (string.IsNullOrWhiteSpace(item.Description)) Err("缺少 Description");

            if (item.Level == CleanLevel.Risky && string.IsNullOrWhiteSpace(item.Warning))
                Err("L3 高风险规则必须填写 Warning");

            if (item.Paths.Count == 0 && item.Actions.Count == 0)
                Err("规则既无 Paths 也无 Actions");

            // 护栏校验:聊天/办公类规则必须 CacheOnly,且不得直接指向禁清目录
            foreach (var p in item.Paths)
            {
                if (string.IsNullOrWhiteSpace(p.RootPath)) { Err("Path 缺少 RootPath"); continue; }

                if (item.Category == RuleCategory.ChatOffice && !p.CacheOnly)
                    Err($"聊天/办公类规则的路径必须 CacheOnly=true: {p.RootPath}");

                // 显式路径不得整体指向用户数据根(粗判:最后一个目录段命中禁清目录)
                var tail = p.RootPath.TrimEnd('\\', '/');
                var lastSeg = tail.Split('\\', '/').LastOrDefault() ?? tail;
                if (lastSeg is "*" or "") { }
                else if (Guardrails.IsForbiddenDirectory(lastSeg) && !Guardrails.IsForbiddenDirectoryAllowedPath(p.RootPath))
                    Err($"路径末段命中禁清目录: {p.RootPath}");

                // 受保护系统路径必须走官方动作,不允许普通 Delete(明确安全的叶子子路径除外)
                if (p.Kind == PathKind.Delete && Guardrails.IsProtectedSystemPath(p.RootPath)
                    && !Guardrails.IsProtectedSystemAllowedSubpath(p.RootPath))
                    Err($"受保护系统路径不得直接文件删除,须走官方 API: {p.RootPath}");

                // 安装源保护(#3):命中「安装源」语义的路径,必须是 L2 及以上且填写影响卸载的 Warning。
                // 这些目录删除后会导致对应软件无法正常卸载/修复。
                if (Guardrails.IsUninstallSourcePath(p.RootPath))
                {
                    if (item.Level < CleanLevel.Careful)
                        Err($"安装源保护:命中安装源的规则级别必须 ≥ L2 谨慎: {p.RootPath}");
                    if (string.IsNullOrWhiteSpace(item.Warning))
                        Err($"安装源保护:命中安装源的规则必须填写 Warning(影响卸载): {p.RootPath}");
                }
            }

            foreach (var a in item.Actions)
            {
                if (string.IsNullOrWhiteSpace(a.Handler))
                    Err("Action 缺少 Handler");
                if (!EngineHandlers.IsKnown(a.Handler))
                    Err($"未知引擎处理器: {a.Handler}");
            }

            if (item.RequireBreakTest && item.Level < CleanLevel.Careful)
                Warn("标记了破坏性实测但级别低于 L2");

            // #1 卸载残留:ResidueFor 规则必须 L2 及以上 + 填 Warning + 应用名已登记。
            if (!string.IsNullOrWhiteSpace(item.Applicable?.ResidueFor))
            {
                if (!ResidueRegistry.IsKnown(item.Applicable!.ResidueFor!))
                    Err($"卸载残留:ResidueFor 应用名未登记: {item.Applicable.ResidueFor}");
                if (item.Level < CleanLevel.Careful)
                    Err("卸载残留:ResidueFor 规则级别必须 ≥ L2 谨慎(默认不勾选)");
                if (string.IsNullOrWhiteSpace(item.Warning))
                    Err("卸载残留:ResidueFor 规则必须填写 Warning(残留清理风险提示)");
            }
        }
    }
}

/// <summary>已知引擎处理器名(与 engine-plan.md 的 12 函数 + 通用文件引擎对齐)。</summary>
public static class EngineHandlers
{
    public const string FileEngine = "FileEngine";

    private static readonly HashSet<string> Known = new(StringComparer.Ordinal)
    {
        FileEngine,

        // 来自 Dism++ 的 12 个引擎函数(其中 2 个已裁撤)
        "DismComponentCleanup",
        "DismAppxsCleanup",
        "DismDriverCleanup",
        "NCInstallerFolderCleanup",
        "NCSRPointOnlineCleanup",
        "NCWinEventLogOnlineCleanup",
        "NCDOCacheOnlineCleanup",
        "NCPackageCacheFolderCleanup",
        "NCVSPackageCacheCleanup",
        "NCCorruptedAppXOnlineCleanup",

        // 本项目新增的官方路由处理器
        "VssAdminCleanup",
        "WevtUtilCleanup",
        "DeliveryOptimizationCleanup",
        "DismRestoreHealth",
        "SfcScan",
        "PnPUtilDriverCleanup",
        "MsiCacheOrphanCleanup",
        "RecycleBinEmpty",
        "RestorePointCreate",
        "CrashDumpCleanup",
        "WindowsOldCleanup",
        "ExternalTool",
    };

    public static bool IsKnown(string handler) => Known.Contains(handler);

    /// <summary>人类可读的处理器说明(用于文档/校验报告);未知返回「(未登记)」。</summary>
    public static string Describe(string handler) => handler switch
    {
        FileEngine => "纯文件引擎:按规则路径删除/清空(默认进回收站),三层护栏保护",
        "DismComponentCleanup" => "DISM 组件存储清理(官方接口,清理被取代的 WinSxS 组件)",
        "DismAppxsCleanup" => "DISM 应用包缓存清理(清理 AppX/MSIX 旧版本)",
        "DismDriverCleanup" => "pnputil 驱动包清理(清理未使用的第三方驱动)",
        "NCInstallerFolderCleanup" => "Windows\\Installer 孤立安装缓存清理(走 MSI 官方语义)",
        "NCSRPointOnlineCleanup" => "系统还原点清理(vssadmin 删除历史还原点)",
        "NCWinEventLogOnlineCleanup" => "Windows 事件日志清理(wevtutil 清空,保留日志本体)",
        "NCDOCacheOnlineCleanup" => "传递优化缓存清理(Delivery Optimization 官方接口)",
        "NCPackageCacheFolderCleanup" => "ProgramData\\Package Cache 安装源缓存清理",
        "NCVSPackageCacheCleanup" => "Visual Studio 包缓存清理",
        "NCCorruptedAppXOnlineCleanup" => "损坏的 AppX 包清理",
        "VssAdminCleanup" => "vssadmin 卷影副本清理",
        "WevtUtilCleanup" => "wevtutil 事件日志清理",
        "DeliveryOptimizationCleanup" => "传递优化(DO)缓存清理",
        "DismRestoreHealth" => "DISM /RestoreHealth 组件存储修复",
        "SfcScan" => "sfc /scannow 系统文件校验",
        "PnPUtilDriverCleanup" => "pnputil 驱动包枚举与清理",
        "MsiCacheOrphanCleanup" => "孤立 MSI 安装缓存清理",
        "RecycleBinEmpty" => "清空回收站",
        "RestorePointCreate" => "创建系统还原点(清理前回滚点)",
        "CrashDumpCleanup" => "崩溃转储文件清理",
        "WindowsOldCleanup" => "Windows.old 旧系统清理",
        "ExternalTool" => "外部工具桥接(调用规则指定的官方命令行)",
        _ => "(未登记)",
    };
}
