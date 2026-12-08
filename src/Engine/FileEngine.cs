using System.Text;
using System.Text.RegularExpressions;
using SpaceReclaimer.Rules;

namespace SpaceReclaimer.Engine;

/// <summary>
/// 文件引擎:按规则在磁盘上扫描与清理文件/目录。
/// 安全约束(红线):
///  - 只清「缓存语义」目录或明确的垃圾文件;
///  - 命中 <see cref="Guardrails"/> 禁清模式的一律跳过并记录;
///  - 删除默认进入回收站(可恢复);
///  - 受保护系统根不走此引擎(必须由官方处理器处理,由校验器拦截)。
/// </summary>
public sealed class FileEngine
{
    private readonly IRecycler _recycler;
    private readonly bool _scopeAllUsers;
    private readonly string _currentUserProfile;

    // 目录体积测量缓存(会话级):同一次扫描内,多个重叠规则对同一目录只递归统计一次。
    // 用 ConcurrentDictionary 支持并行扫描;条目数设上限,避免极端情况下内存膨胀。
    private const int MeasureCacheLimit = 8192;
    private readonly System.Collections.Concurrent.ConcurrentDictionary<string, long> _measureCache =
        new(StringComparer.OrdinalIgnoreCase);

    public FileEngine(IRecycler recycler, ScanScope scope)
    {
        _recycler = recycler;
        _scopeAllUsers = scope == ScanScope.Machine;
        _currentUserProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
    }

    /// <summary>开始一次新的扫描/清理会话:清空会话级测量缓存。</summary>
    public void BeginSession() => _measureCache.Clear();

    /// <summary>对单条规则执行扫描(只读)。</summary>
    public RuleResult Scan(RuleItem item, SessionResult session)
    {
        var result = new RuleResult { RuleId = item.Id, RuleName = item.Name };
        foreach (var path in ResolvePaths(item))
        {
            var matcher = SafeMatcher.For(path);
            var expanded = ExpandRootPath(path.RootPath);
            if (expanded.Count == 0) continue;

            foreach (var root in expanded)
            {
                if (!SafeDirectoryExists(root)) continue;
                try
                {
                    EnumerateMatches(root, path, item, matcher, entry =>
                    {
                        var size = entry.IsDirectory ? Measure(entry.FullPath) : entry.Size;
                        result.FoundBytes += size;
                        result.FoundItems++;
                    });
                }
                catch (Exception ex)
                {
                    session.AddLog(new OperationRecord(DateTimeOffset.Now, item.Id, item.Name,
                        "Error", root, 0, ex.Message));
                }
            }
        }
        return result;
    }

    /// <summary>对单条规则执行清理(删除到回收站)。</summary>
    public RuleResult Clean(RuleItem item, SessionResult session, CancellationToken ct)
    {
        var result = new RuleResult { RuleId = item.Id, RuleName = item.Name };
        foreach (var path in ResolvePaths(item))
        {
            ct.ThrowIfCancellationRequested();
            var matcher = SafeMatcher.For(path);
            var expanded = ExpandRootPath(path.RootPath);
            if (expanded.Count == 0) continue;

            foreach (var root in expanded)
            {
                if (!SafeDirectoryExists(root)) continue;
                try
                {
                    EnumerateMatches(root, path, item, matcher, entry =>
                    {
                        ct.ThrowIfCancellationRequested();
                        long size = entry.IsDirectory ? Measure(entry.FullPath) : entry.Size;

                        if (IsGuarded(entry, path, item, out var reason))
                        {
                            result.SkippedItems++;
                            session.AddLog(new OperationRecord(DateTimeOffset.Now, item.Id, item.Name,
                                "Skip", entry.FullPath, size, reason));
                            return;
                        }

                        try
                        {
                            if (path.Kind == PathKind.EmptyDirectory && entry.IsDirectory)
                                _recycler.EmptyDirectory(entry.FullPath);
                            else if (path.Kind == PathKind.TruncateFile && !entry.IsDirectory)
                                TryTruncate(entry.FullPath);
                            else
                                _recycler.Delete(entry.FullPath);

                            result.CleanedBytes += size;
                            result.CleanedItems++;
                            session.AddLog(new OperationRecord(DateTimeOffset.Now, item.Id, item.Name,
                                "Recycle", entry.FullPath, size, null));
                        }
                        catch (Exception ex)
                        {
                            session.AddLog(new OperationRecord(DateTimeOffset.Now, item.Id, item.Name,
                                "Error", entry.FullPath, size, ex.Message));
                        }
                    });
                }
                catch (Exception ex)
                {
                    result.Succeeded = false;
                    result.Error = ex.Message;
                    session.AddLog(new OperationRecord(DateTimeOffset.Now, item.Id, item.Name,
                        "Error", root, 0, ex.Message));
                }
            }
        }
        return result;
    }

    // ---------- 内部 ----------

    private static IEnumerable<RulePath> ResolvePaths(RuleItem item) => item.Paths;

    /// <summary>展开根路径(环境变量 + 整机模式下的多用户展开 + 通配)。</summary>
    private List<string> ExpandRootPath(string raw)
    {
        var trimmed = raw.Replace('/', Path.DirectorySeparatorChar).Trim();
        if (trimmed.Length == 0) return new List<string>();

        // 整机模式:把 %USERPROFILE%/%LOCALAPPDATA%/%APPDATA% 展开到所有用户目录
        if (_scopeAllUsers && ContainsUserToken(trimmed))
        {
            var list = new List<string>();
            foreach (var profile in EnumerateUserProfiles())
            {
                var p = SubstituteUserTokens(trimmed, profile);
                foreach (var x in ExpandWildcards(p)) list.Add(x);
            }
            return list;
        }

        var expanded = Environment.ExpandEnvironmentVariables(trimmed);
        return ExpandWildcards(expanded).ToList();
    }

    private static bool ContainsUserToken(string s) =>
        s.Contains("%USERPROFILE%", StringComparison.OrdinalIgnoreCase) ||
        s.Contains("%LOCALAPPDATA%", StringComparison.OrdinalIgnoreCase) ||
        s.Contains("%APPDATA%", StringComparison.OrdinalIgnoreCase);

    private static string SubstituteUserTokens(string s, string profile) =>
        s.Replace("%USERPROFILE%", profile, StringComparison.OrdinalIgnoreCase)
         .Replace("%LOCALAPPDATA%", Path.Combine(profile, "AppData", "Local"), StringComparison.OrdinalIgnoreCase)
         .Replace("%APPDATA%", Path.Combine(profile, "AppData", "Roaming"), StringComparison.OrdinalIgnoreCase);

    private IEnumerable<string> EnumerateUserProfiles()
    {
        var list = new List<string> { _currentUserProfile };
        try
        {
            var usersRoot = Path.Combine(Environment.GetEnvironmentVariable("SystemDrive") ?? "C:", "Users");
            if (Directory.Exists(usersRoot))
            {
                foreach (var dir in Directory.EnumerateDirectories(usersRoot))
                {
                    var name = Path.GetFileName(dir);
                    if (name.Equals("Public", StringComparison.OrdinalIgnoreCase) ||
                        name.Equals("Default", StringComparison.OrdinalIgnoreCase) ||
                        name.Equals("All Users", StringComparison.OrdinalIgnoreCase)) continue;
                    if (!list.Contains(dir, StringComparer.OrdinalIgnoreCase)) list.Add(dir);
                }
            }
        }
        catch { /* 无权限枚举时忽略 */ }
        return list;
    }

    private static IEnumerable<string> ExpandWildcards(string path)
    {
        // 仅在含 * 时做一级目录展开(避免无节制递归);不含 * 直接返回。
        if (!path.Contains('*') && !path.Contains('?')) { yield return path; yield break; }

        var dir = Path.GetDirectoryName(path) ?? path;
        var pattern = Path.GetFileName(path);
        if (!Directory.Exists(dir)) yield break;
        foreach (var match in Directory.EnumerateDirectories(dir, pattern))
            yield return match;
    }

    private static bool SafeDirectoryExists(string path)
    {
        try { return Directory.Exists(path); } catch { return false; }
    }

    /// <summary>枚举 RootPath 下命中的条目(Query 为空时处理 RootPath 自身内容)。</summary>
    private static void EnumerateMatches(string root, RulePath path, RuleItem item, SafeMatcher matcher,
        Action<Entry> onMatch)
    {
        var queries = path.Query.Count > 0 ? path.Query : new List<string> { "*" };

        foreach (var query in queries)
        {
            IEnumerable<string> matches;
            var hasWildcard = query.Contains('*') || query.Contains('?');

            if (query == "*" && path.Query.Count == 0)
            {
                matches = new[] { root };
            }
            else if (hasWildcard)
            {
                matches = Directory.EnumerateFileSystemEntries(root, query,
                    path.Recursive ? SearchOption.AllDirectories : SearchOption.TopDirectoryOnly);
            }
            else
            {
                var candidate = Path.Combine(root, query);
                matches = File.Exists(candidate) || Directory.Exists(candidate)
                    ? new[] { candidate } : Array.Empty<string>();
            }

            foreach (var m in matches)
            {
                if (matcher.IsExcluded(m, root)) continue;
                var isDir = Directory.Exists(m);
                long size = 0;
                if (!isDir) { try { size = new FileInfo(m).Length; } catch { size = 0; } }
                onMatch(new Entry(m, isDir, size));
            }
        }
    }

    /// <summary>护栏判定:是否必须跳过该条目。</summary>
    private static bool IsGuarded(Entry entry, RulePath path, RuleItem item, out string reason)
    {
        reason = string.Empty;
        var name = Path.GetFileName(entry.FullPath.TrimEnd('\\', '/'));

        // 0) #1 卸载残留护栏(纵深防御):ResidueFor 规则逐条再校验
        //    「已知应用 + 未安装 + 久未写入 + 缓存语义目录名」,任一不满足即跳过。
        if (!string.IsNullOrWhiteSpace(item.Applicable?.ResidueFor))
        {
            if (!AppResidueCatalog.CanCleanResidue(
                    item.Applicable!.ResidueFor!, entry.FullPath, out var residueReason))
            {
                reason = "卸载残留保护:" + residueReason;
                return true;
            }
        }

        // 1) 受保护系统根 —— 绝不在此引擎删除
        if (Guardrails.IsProtectedSystemPath(entry.FullPath))
        {
            reason = "受保护系统路径,须走官方 API";
            return true;
        }

        // 1.5) 安装源保护(#3):目录项命中「安装源」语义名时,只允许「整个根目录一次性移除」。
        //      若该条目的父目录本身就是安装源(即当前不是安装源根),说明会留下半删除态,跳过。
        //      只有「待删目录 == 安装源根」时才允许继续走删除。
        if (entry.IsDirectory && Guardrails.IsUninstallSourceName(name))
        {
            var parent = Path.GetFileName(
                Path.GetDirectoryName(entry.FullPath.TrimEnd('\\', '/')) ?? string.Empty);
            if (Guardrails.IsUninstallSourceName(parent))
            {
                reason = "安装源保护:禁止在安装源内部截断删除(会留下半卸载态)";
                return true;
            }
        }

        if (entry.IsDirectory)
        {
            // 2) 缓存语义目录限制:CacheOnly 时,末段必须命中缓存白名单
            if (path.CacheOnly && !Guardrails.IsCacheDirectoryName(name))
            {
                reason = "CacheOnly 规则:目录名不在缓存白名单内";
                return true;
            }
            // 3) 禁清目录名
            if (Guardrails.IsForbiddenDirectory(name))
            {
                reason = "目录名命中禁清模式(用户数据/数据库/附件)";
                return true;
            }
        }
        else
        {
            // 4) 禁清文件模式
            if (Guardrails.IsForbiddenFile(name))
            {
                reason = "文件名命中禁清模式(凭据/数据库/配置/密钥)";
                return true;
            }
        }
        return false;
    }

    private long Measure(string dir)
    {
        if (_measureCache.TryGetValue(dir, out var cached)) return cached;

        long total = 0;
        try
        {
            foreach (var f in Directory.EnumerateFiles(dir, "*", SearchOption.AllDirectories))
            {
                try { total += new FileInfo(f).Length; } catch { }
            }
        }
        catch { }

        // 结果缓存(会话内有效);超上限时不再写入,避免内存膨胀。
        if (_measureCache.Count < MeasureCacheLimit) _measureCache.TryAdd(dir, total);
        return total;
    }

    private static void TryTruncate(string file)
    {
        try
        {
            using var fs = new FileStream(file, FileMode.Truncate, FileAccess.Write, FileShare.ReadWrite);
            fs.SetLength(0);
        }
        catch { }
    }

    private readonly record struct Entry(string FullPath, bool IsDirectory, long Size);

    /// <summary>
    /// 预编译的排除匹配器(性能路径):把规则的 Excluded glob 一次性编译成
    /// <see cref="Regex"/>,避免递归枚举时对每个条目反复编译正则。
    /// </summary>
    private sealed class SafeMatcher
    {
        private readonly Regex[] _regexes;

        private SafeMatcher(Regex[] regexes) => _regexes = regexes;

        public static SafeMatcher For(RulePath path)
        {
            if (path.Excluded.Count == 0) return new SafeMatcher(Array.Empty<Regex>());
            var list = new Regex[path.Excluded.Count];
            for (int i = 0; i < path.Excluded.Count; i++)
            {
                var pattern = "^" + Regex.Escape(path.Excluded[i])
                    .Replace("\\*", ".*").Replace("\\?", ".") + "$";
                list[i] = new Regex(pattern, RegexOptions.IgnoreCase | RegexOptions.Compiled);
            }
            return new SafeMatcher(list);
        }

        public bool IsExcluded(string fullPath, string root)
        {
            if (_regexes.Length == 0) return false;
            var name = Path.GetFileName(fullPath.TrimEnd('\\', '/'));
            var rel = Path.GetRelativePath(root, fullPath);
            foreach (var re in _regexes)
            {
                if (re.IsMatch(name) || re.IsMatch(rel)) return true;
            }
            return false;
        }
    }
}

/// <summary>删除接收器抽象(便于测试注入;生产用回收站实现)。</summary>
public interface IRecycler
{
    /// <summary>删除文件或目录(进入回收站)。</summary>
    void Delete(string path);

    /// <summary>清空目录内容但保留目录本身。</summary>
    void EmptyDirectory(string path);
}
