using SpaceReclaimer.Rules;

namespace SpaceReclaimer.Engine;

/// <summary>
/// 清理编排器:把规则集 → 文件引擎 + 官方处理器,输出可追踪的会话结果。
/// 只读扫描(Scan)与清理(Clean)共用同一套规则解析,保证「所见即所清」。
/// </summary>
public sealed class CleanOrchestrator
{
    private readonly FileEngine _fileEngine;

    public CleanOrchestrator(ScanScope scope, IRecycler? recycler = null)
    {
        _fileEngine = new FileEngine(recycler ?? new RecycleBinRecycler(), scope);
    }

    /// <summary>只读扫描:不删除任何东西。规则之间彼此独立,可并行。</summary>
    public SessionResult Scan(IReadOnlyList<RuleItem> items, IProgress<ProgressReport>? progress,
        CancellationToken ct)
    {
        var session = new SessionResult();
        var total = items.Count;
        if (total == 0) return session;
        _fileEngine.BeginSession();

        var results = new RuleResult?[total];
        int completed = 0;
        long bytes = 0;
        var throttle = new ProgressThrottle(progress, TimeSpan.FromMilliseconds(50));

        var dop = ResolveDop();
        var options = new ParallelOptions { MaxDegreeOfParallelism = dop, CancellationToken = ct };

        Parallel.For(0, total, options, i =>
        {
            var item = items[i];
            if (!IsApplicable(item))
            {
                Interlocked.Increment(ref completed);
                throttle.Report(completed, total, item.Name, Volatile.Read(ref bytes));
                return;
            }

            RuleResult r;
            try { r = _fileEngine.Scan(item, session); }
            catch (OperationCanceledException) { throw; }
            catch (Exception ex)
            {
                r = new RuleResult { RuleId = item.Id, RuleName = item.Name, Succeeded = false, Error = ex.Message };
            }

            results[i] = r;
            var done = Interlocked.Increment(ref completed);
            var b = Interlocked.Add(ref bytes, r.FoundBytes);
            throttle.Report(done, total, item.Name, b);
        });

        foreach (var r in results)
            if (r is not null) session.Rules.Add(r);

        throttle.Flush(total, total, string.Empty, bytes);
        return session;
    }

    /// <summary>清理:文件进回收站,官方动作经官方 CLI 执行。</summary>
    public SessionResult Clean(IReadOnlyList<RuleItem> items, IProgress<ProgressReport>? progress,
        CancellationToken ct)
    {
        var session = new SessionResult();
        var total = items.Count;
        _fileEngine.BeginSession();
        var completed = 0;
        long bytes = 0;

        foreach (var item in items)
        {
            ct.ThrowIfCancellationRequested();
            if (!IsApplicable(item)) { completed++; continue; }

            var r = _fileEngine.Clean(item, session, ct);

            // 官方处理器动作
            foreach (var action in item.Actions)
            {
                ct.ThrowIfCancellationRequested();
                if (!action.RequireElevation && !IsElevated()) { /* 无提升时官方动作多半失败,记录 */ }
                var outcome = OfficialHandlers.Execute(action.Handler, action.Arguments, dryRun: false);
                session.AddLog(new OperationRecord(DateTimeOffset.Now, item.Id, item.Name,
                    outcome.Ok ? "Call" : "Error", action.Handler, 0,
                    outcome.Ok ? null : outcome.Combined));
                if (!outcome.Ok) { r.Succeeded = false; r.Error = outcome.Combined; }
            }

            session.Rules.Add(r);
            bytes += r.CleanedBytes;
            completed++;
            progress?.Report(new ProgressReport(completed, total, item.Name, bytes));
        }
        return session;
    }

    private static bool IsApplicable(RuleItem item)
    {
        var a = item.Applicable;
        if (a is null) return true;

        if (a.MinOsVersion is not null && CompareOs(Environment.OSVersion.Version, a.MinOsVersion) < 0)
            return false;
        if (a.MaxOsVersion is not null && CompareOs(Environment.OSVersion.Version, a.MaxOsVersion) >= 0)
            return false;

        foreach (var f in a.FileExist)
            if (!File.Exists(Environment.ExpandEnvironmentVariables(f)) &&
                !Directory.Exists(Environment.ExpandEnvironmentVariables(f)))
                return false;

        // #1 卸载残留:仅当对应应用「未安装」时才适用(已安装=在用,规则整条跳过)。
        // 逐目录的「久未写入 + 缓存语义子目录」判据由 FileEngine 的残留护栏二次把关。
        if (!string.IsNullOrWhiteSpace(a.ResidueFor) &&
            AppResidueCatalog.IsAppInstalled(a.ResidueFor!))
            return false;

        return true;
    }

    private static int CompareOs(Version current, string required)
    {
        if (!Version.TryParse(required, out var req)) return 0;
        return current.CompareTo(req);
    }

    /// <summary>
    /// 扫描/清理并行度:默认取逻辑核心数(受 I/O 影响适度上浮)。
    /// 可用环境变量 SPACERECLAIMER_DOP 覆盖(便于基准测试与低配机降档)。
    /// </summary>
    private static int ResolveDop()
    {
        var raw = Environment.GetEnvironmentVariable("SPACERECLAIMER_DOP");
        if (int.TryParse(raw, out var v) && v > 0) return Math.Min(v, 64);
        return Math.Clamp(Environment.ProcessorCount, 2, 16);
    }

    /// <summary>
    /// 进度节流器:把高频的并行进度回调合并到 ~20Hz,
    /// 避免 UI 线程被大量 <see cref="Progress{T}"/> 编组淹没(高 CPU/卡顿)。
    /// </summary>
    private sealed class ProgressThrottle
    {
        private readonly IProgress<ProgressReport>? _progress;
        private readonly TimeSpan _interval;
        private long _lastTicks;

        public ProgressThrottle(IProgress<ProgressReport>? progress, TimeSpan interval)
        {
            _progress = progress;
            _interval = interval;
        }

        public void Report(int completed, int total, string current, long bytes)
        {
            if (_progress is null) return;
            var now = Environment.TickCount64;
            var last = Interlocked.Read(ref _lastTicks);
            if (now - last < _interval.TotalMilliseconds) return;
            if (Interlocked.CompareExchange(ref _lastTicks, now, last) != last) return;
            _progress.Report(new ProgressReport(completed, total, current, bytes));
        }

        public void Flush(int completed, int total, string current, long bytes)
            => _progress?.Report(new ProgressReport(completed, total, current, bytes));
    }

    private static bool IsElevated()
    {
        try
        {
            using var id = System.Security.Principal.WindowsIdentity.GetCurrent();
            var p = new System.Security.Principal.WindowsPrincipal(id);
            return p.IsInRole(System.Security.Principal.WindowsBuiltInRole.Administrator);
        }
        catch { return false; }
    }
}
