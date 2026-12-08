using System.Text.RegularExpressions;

namespace SpaceReclaimer.Rules;

/// <summary>
/// 三层护栏之二:缓存语义白名单 + 禁清模式。编译内置、只读,规则无法绕过。
/// 红线:只清垃圾文件与无用缓存;绝不动用户数据 —— 宁可漏清,绝不错清。
/// </summary>
public static class Guardrails
{
    /// <summary>
    /// 已知「缓存语义」目录名白名单。仅当路径最后一段命中此集合(或 <see cref="CacheNamePatterns"/>)
    /// 时,<c>CacheOnly</c> 规则才允许清理。覆盖 Chrome/Electron/CEF 及常见工具的通用缓存目录。
    /// </summary>
    public static readonly IReadOnlySet<string> CacheDirectoryNames = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
    {
        // Chromium / CEF / Electron 通用
        "Cache", "Cache_Data", "Code Cache", "GPUCache", "ShaderCache",
        "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "GraphiteDawnCache",
        "CachedData", "CachedExtensions", "CachedExtensionVSIXs",
        "GrShaderCache", "ShaderCache", "component_crx_cache",
        "Service Worker", "ScriptCache", "blob_storage",
        "CacheStorage", "Managed Extension Cache", "Extension Scripts",
        // 通讯/办公
        "WxWorkCefCache", "Avator", "Avatar", "AvatarFiles", "Emotion", "defEmotion",
        "resource_cache", "ImageFiles", "Video", "Image", "Pic", "Temp", "temp", "TEMP",
        "Log", "logs", "Logs", "log",
        // 通讯/办公常见临时与日志变体(经核实仅存放临时/日志,不含用户数据)
        "SetupLogs", "SSOTemp", "nt_temp", "TempCache", "cache_data",
        // 通用临时/编译缓存
        "__pycache__", ".cache", "tmp", "installcache", "tmpinstall",
        "Thumbnails", "thumbnails", "Prefetch",
        // 浏览器专属缓存目录(Firefox: cache2 / startupCache)
        "cache2", "startupCache", "OfflineCache",
        // 崩溃转储缓存(仅自动生成的崩溃报告,不含用户数据)
        "Crashpad", "CrashDumps", "crashreports", "Crash Reports",
    };

    /// <summary>缓存语义目录名模式(用于识别带前缀/后缀的缓存目录,如 SetupLogs / nt_temp / xxxCache)。</summary>
    public static readonly IReadOnlyList<Regex> CacheNamePatterns = new[]
    {
        new Regex(@"^_?cache(_data|_storage)?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"cache$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^logs?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"logs?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^temp\d*$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"temp$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
    };

    /// <summary>
    /// 禁清文件模式:命中即拒绝(用户数据 / 凭据 / 数据库 / 密钥)。
    /// 这些模式在任何级别、任何规则下都不允许删除。
    /// </summary>
    public static readonly IReadOnlyList<Regex> ForbiddenFilePatterns = new[]
    {
        new Regex(@"\.db(-wal|-shm)?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"\.sqlite3?(-wal|-shm)?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"\.vscdb$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^Cookies(-journal)?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^Login Data( For Account)?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^(History|Bookmarks|places\.sqlite|logins\.json|key4\.db|cookies\.sqlite)$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^(Local Storage|Session Storage|IndexedDB|leveldb)$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"(^|[\\/])\.env($|\.)", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"key", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"token", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"credential", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^settings.*\.json$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"config.*\.(json|ya?ml|ini)$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
    };

    /// <summary>
    /// 禁清目录名模式:命中即拒绝(模型 / 输出 / 用户数据 / 数据库 / 附件)。
    /// </summary>
    public static readonly IReadOnlyList<Regex> ForbiddenDirectoryPatterns = new[]
    {
        new Regex(@"^models?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^outputs?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^(output|userdata|user_data|MachineData)$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^(File|Files|FileRecv|FileStorage|Msg|MsgAttach|nt_db|DBFiles|Storage|DB|Data|data)$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^db_storage$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"(^|[\\/])\.claude($|[\\/])", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"(^|[\\/])\.codex($|[\\/])", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^sessions?$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^cascade$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^projects$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^blobs$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
        new Regex(@"^manifests$", RegexOptions.IgnoreCase | RegexOptions.Compiled),
    };

    /// <summary>
    /// 「安装源」目录 / 文件名白名单(#3 安装源保护)。
    /// 这些目录存放的是应用/驱动的**卸载所依赖的安装源**。删除后不会立刻破坏使用,
    /// 但会导致对应软件「无法正常卸载 / 修复」(卸载时提示:找不到安装源)。
    /// 红线:引擎删除前必须经 <see cref="FileEngine"/> 的 UninstallSourceGuard 校验;
    /// 命中者仅允许「整根目录一次性移除」,绝不中途截断,以免留下「半卸载源」损坏态。
    /// </summary>
    public static readonly IReadOnlyList<string> UninstallSourceNames = new[]
    {
        // Office / ClickToRun / MSI
        "MSOCache", "ClickToRun", "SetupCache",
        // Java / 驱动安装源缓存
        "installcache", "tmpinstall",
        "Installer2",           // NVIDIA 安装源
        "Package Cache",        // Intel / ProgramData 安装源缓存(需走官方路由)
        // 通用安装源语义目录
        "InstallSource", "Install Sources", "SetupBootstrap",
    };

    /// <summary>判断某目录名是否为「安装源」语义目录(命中即受 UninstallSourceGuard 约束)。</summary>
    public static bool IsUninstallSourceName(string name)
    {
        if (string.IsNullOrWhiteSpace(name)) return false;
        var trimmed = name.TrimEnd('\\', '/');
        if (trimmed.Length == 0) return false;
        foreach (var n in UninstallSourceNames)
            if (trimmed.Equals(n, StringComparison.OrdinalIgnoreCase)) return true;
        return false;
    }

    /// <summary>绝对路径是否含「安装源」语义目录(任一段命中 <see cref="UninstallSourceNames"/>)。</summary>
    public static bool IsUninstallSourcePath(string absolutePath)
    {
        if (string.IsNullOrWhiteSpace(absolutePath)) return false;
        var normalized = absolutePath.Replace('/', '\\').TrimEnd('\\');
        foreach (var seg in normalized.Split('\\', StringSplitOptions.RemoveEmptyEntries))
            if (IsUninstallSourceName(seg)) return true;
        return false;
    }

    /// <summary>
    /// 受保护的系统根:任何情况下禁止直接文件删除,必须走官方 API(见 engine-plan.md)。
    /// 命中即判定为 RequiresOfficialRoute。
    /// </summary>
    public static readonly IReadOnlyList<string> ProtectedSystemRoots = new[]
    {
        @"%SystemRoot%\WinSxS",
        @"%SystemRoot%\Installer",
        @"%SystemRoot%\System32",
        @"%SystemRoot%\SysWOW64",
        @"%ProgramData%\Package Cache",
        @"%ProgramData%\Microsoft\Network\Downloader",
        @"%SystemRoot%\SoftwareDistribution",
        @"%SystemRoot%\servicing",
        @"%SystemRoot%\assembly",
    };

    /// <summary>
    /// 受保护根之下「明确安全、可普通删除」的叶子子路径白名单(编译内置、只读)。
    /// 仅当绝对路径以「受保护根 + 白名单后缀」结尾时,才允许 <see cref="PathKind.Delete"/>。
    /// 这些位置只存放自动重建的缓存/临时产物,不含用户数据、卸载信息或组件本体。
    /// </summary>
    public static readonly IReadOnlyList<string> ProtectedSystemRootAllowedSubpaths = new[]
    {
        @"%SystemRoot%\WinSxS\ManifestCache",
        @"%SystemRoot%\assembly\Temp",
        @"%SystemRoot%\assembly\tmp",
        @"%SystemRoot%\assembly\NativeImages_v4.0.30319_64\Temp",
        // 内核实时故障报告(仅系统异常时自动生成的转储/报告,不含用户数据,可安全删除)
        @"%SystemRoot%\System32\LogFiles\LiveKernelReports",
    };

    /// <summary>判断某名称是否为可清缓存目录名。</summary>
    public static bool IsCacheDirectoryName(string name)
    {
        if (string.IsNullOrWhiteSpace(name)) return false;
        var trimmed = name.TrimEnd('\\', '/');
        if (trimmed.Length == 0) return false;
        if (CacheDirectoryNames.Contains(trimmed)) return true;
        foreach (var p in CacheNamePatterns)
            if (p.IsMatch(trimmed)) return true;
        return false;
    }

    /// <summary>判断文件名是否落入禁清模式。</summary>
    public static bool IsForbiddenFile(string fileName)
    {
        if (string.IsNullOrWhiteSpace(fileName)) return true;
        foreach (var p in ForbiddenFilePatterns)
            if (p.IsMatch(fileName)) return true;
        return false;
    }

    /// <summary>判断目录名是否落入禁清模式。</summary>
    public static bool IsForbiddenDirectory(string dirName)
    {
        if (string.IsNullOrWhiteSpace(dirName)) return true;
        foreach (var p in ForbiddenDirectoryPatterns)
            if (p.IsMatch(dirName)) return true;
        return false;
    }

    /// <summary>
    /// 禁清目录名的「已核实安全」精确路径白名单(编译内置、只读)。
    /// 仅当绝对路径精确等于此集合中的项(或其子路径)时,才允许覆盖禁清目录名判定。
    /// 这些目录名虽与常见用户数据目录同名(如 Data),但经核实仅存放日志/缓存。
    /// </summary>
    public static readonly IReadOnlyList<string> ForbiddenDirectoryAllowedPaths = new[]
    {
        // 百度网盘内核日志目录(经核实仅存放 *.log 历史日志,不含用户数据/数据库)
        @"%APPDATA%\BaiduYunKernel\Data",
        // Codex CLI 日志子目录(经核实仅存放 *.log 诊断日志,不含 auth/config/sessions)
        @"%USERPROFILE%\.codex\log",
        @"%USERPROFILE%\.codex\logs",
    };

    /// <summary>绝对路径是否为「禁清目录名但已核实安全」的精确路径。</summary>
    public static bool IsForbiddenDirectoryAllowedPath(string absolutePath)
    {
        var expanded = Environment.ExpandEnvironmentVariables(absolutePath).TrimEnd('\\', '/');
        foreach (var allowed in ForbiddenDirectoryAllowedPaths)
        {
            var a = Environment.ExpandEnvironmentVariables(allowed).TrimEnd('\\', '/');
            if (expanded.Equals(a, StringComparison.OrdinalIgnoreCase) ||
                expanded.StartsWith(a + "\\", StringComparison.OrdinalIgnoreCase))
                return true;
        }
        return false;
    }

    /// <summary>绝对路径是否位于受保护系统根之下(需走官方路由)。</summary>
    public static bool IsProtectedSystemPath(string absolutePath)
    {
        var expanded = Environment.ExpandEnvironmentVariables(absolutePath).TrimEnd('\\', '/');
        foreach (var root in ProtectedSystemRoots)
        {
            var r = Environment.ExpandEnvironmentVariables(root).TrimEnd('\\', '/');
            if (expanded.Equals(r, StringComparison.OrdinalIgnoreCase) ||
                expanded.StartsWith(r + "\\", StringComparison.OrdinalIgnoreCase))
                return true;
        }
        return false;
    }

    /// <summary>
    /// 绝对路径是否为「受保护根之下、明确安全」的叶子子路径(允许普通删除)。
    /// </summary>
    public static bool IsProtectedSystemAllowedSubpath(string absolutePath)
    {
        var expanded = Environment.ExpandEnvironmentVariables(absolutePath).TrimEnd('\\', '/');
        foreach (var sub in ProtectedSystemRootAllowedSubpaths)
        {
            var s = Environment.ExpandEnvironmentVariables(sub).TrimEnd('\\', '/');
            if (expanded.Equals(s, StringComparison.OrdinalIgnoreCase) ||
                expanded.StartsWith(s + "\\", StringComparison.OrdinalIgnoreCase))
                return true;
        }
        return false;
    }
}
