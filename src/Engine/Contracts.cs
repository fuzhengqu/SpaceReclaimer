namespace SpaceReclaimer.Engine;

/// <summary>一次扫描/清理的操作记录。</summary>
public sealed record OperationRecord(
    DateTimeOffset Timestamp,
    string RuleId,
    string RuleName,
    string Action,      // Scan / Delete / Recycle / Skip / Call / Error
    string Path,
    long SizeBytes,
    string? Detail);

/// <summary>单条规则的结果汇总。</summary>
public sealed class RuleResult
{
    public required string RuleId { get; init; }
    public required string RuleName { get; init; }
    public long FoundBytes { get; set; }      // 扫描发现的体积
    public int FoundItems { get; set; }
    public long CleanedBytes { get; set; }    // 实际清理的字节
    public int CleanedItems { get; set; }
    public int SkippedItems { get; set; }      // 被护栏拦下的条目
    public bool Succeeded { get; set; } = true;
    public string? Error { get; set; }
}

/// <summary>整个扫描/清理会话的结果。</summary>
public sealed class SessionResult
{
    private readonly object _logGate = new();

    public List<RuleResult> Rules { get; } = new();
    public List<OperationRecord> Log { get; } = new();
    public long TotalFoundBytes => Rules.Sum(r => r.FoundBytes);
    public long TotalCleanedBytes => Rules.Sum(r => r.CleanedBytes);
    public bool Cancelled { get; set; }

    /// <summary>线程安全地追加一条操作记录(扫描/清理可并行执行)。</summary>
    public void AddLog(OperationRecord record)
    {
        lock (_logGate) Log.Add(record);
    }
}

/// <summary>进度上报。</summary>
public sealed record ProgressReport(int CompletedRules, int TotalRules, string CurrentRule, long BytesSoFar);

/// <summary>执行模式。</summary>
public enum EngineMode
{
    /// <summary>只读扫描,不删除任何东西。</summary>
    Scan,

    /// <summary>删除(进入回收站)。</summary>
    Clean,
}

/// <summary>扫描范围。</summary>
public enum ScanScope
{
    /// <summary>整机(所有用户)。</summary>
    Machine,

    /// <summary>仅当前用户。</summary>
    CurrentUser,
}
