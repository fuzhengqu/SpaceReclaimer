using System.Diagnostics;
using System.Text;
using SpaceReclaimer.Engine;
using SpaceReclaimer.Rules;

// SpaceReclaimer 扫描性能基线 / 回归基准。
// 直接跑生产 CleanOrchestrator.Scan(真实文件系统),多轮取中位数与 p95,给量化前后对比。
//
// 用法:
//   srbench [--rules <dir>] [--runs N] [--warmup N] [--scope user|machine] [--json <file>]
//
// 输出:
//   - 每轮墙钟耗时、规则数、发现字节、命中条目
//   - 汇总:中位数 / 最小 / 最大 / p95 / 平均吞吐(规则/秒、条目/秒)
//   - JSON 结果(可选)供前后对比脚本解析

const string DefaultRules = "rules";
var opts = ParseArgs(args);
var rulesDir = opts.GetValueOrDefault("rules", DefaultRules);
if (!Directory.Exists(rulesDir))
{
    var alt = Path.Combine(AppContext.BaseDirectory, "rules");
    if (Directory.Exists(alt)) rulesDir = alt;
    else { Console.Error.WriteLine($"规则目录不存在: {rulesDir}"); return 1; }
}
int runs = int.TryParse(opts.GetValueOrDefault("runs", "5"), out var r) ? Math.Max(1, r) : 5;
int warmup = int.TryParse(opts.GetValueOrDefault("warmup", "1"), out var w) ? Math.Max(0, w) : 1;
var scope = opts.GetValueOrDefault("scope", "machine").Equals("user", StringComparison.OrdinalIgnoreCase)
    ? ScanScope.CurrentUser : ScanScope.Machine;

var loader = new RuleSetLoader();
var load = loader.LoadDirectory(rulesDir);
if (load.HasErrors)
{
    Console.Error.WriteLine("规则载入存在错误,已中止:");
    foreach (var i in load.Issues.Where(i => i.Severity == IssueSeverity.Error))
        Console.Error.WriteLine($"  - {i}");
    return 1;
}
var items = loader.Items;
Console.WriteLine($"规则目录: {rulesDir}  条目: {items.Count}  范围: {scope}  预热: {warmup}  正式轮: {runs}");

var orch = new CleanOrchestrator(scope);
var progress = new Progress<ProgressReport>(_ => { });

// 预热(填充 OS 文件系统缓存)
for (int i = 0; i < warmup; i++)
{
    var sw = Stopwatch.StartNew();
    var s = orch.Scan(items, progress, CancellationToken.None);
    sw.Stop();
    Console.WriteLine($"[预热 {i + 1}] {sw.ElapsedMilliseconds} ms  发现 {Human(s.TotalFoundBytes)}");
}

var samples = new List<(double Ms, long Bytes, int Items)>();
for (int i = 0; i < runs; i++)
{
    GC.Collect();
    GC.WaitForPendingFinalizers();
    var sw = Stopwatch.StartNew();
    var s = orch.Scan(items, progress, CancellationToken.None);
    sw.Stop();
    long foundItems = s.Rules.Sum(x => (long)x.FoundItems);
    samples.Add((sw.Elapsed.TotalMilliseconds, s.TotalFoundBytes, (int)foundItems));
    Console.WriteLine($"[轮 {i + 1}] {sw.ElapsedMilliseconds} ms  发现 {Human(s.TotalFoundBytes)}  条目 {foundItems}");
}

var ms = samples.Select(x => x.Ms).OrderBy(x => x).ToArray();
double median = Percentile(ms, 50);
double p95 = Percentile(ms, 95);
long bytes = (long)samples.Average(x => (double)x.Bytes);
double avgItems = samples.Average(x => (double)x.Items);
double rulesPerSec = items.Count / (median / 1000.0);
double itemsPerSec = avgItems / (median / 1000.0);

Console.WriteLine();
Console.WriteLine("=== 汇总 ===");
Console.WriteLine($"中位数(ms): {median:0.0}");
Console.WriteLine($"最小/最大(ms): {ms[0]:0.0} / {ms[^1]:0.0}");
Console.WriteLine($"p95(ms): {p95:0.0}");
Console.WriteLine($"平均发现: {Human(bytes)}  平均条目: {avgItems:0}");
Console.WriteLine($"吞吐: {rulesPerSec:0.0} 规则/秒  {itemsPerSec:0.0} 条目/秒");

var report = opts.GetValueOrDefault("json", "");
if (report.Length > 0)
{
    var json = System.Text.Json.JsonSerializer.Serialize(new
    {
        rules = items.Count,
        scope = scope.ToString(),
        runs,
        warmup,
        medianMs = Math.Round(median, 1),
        minMs = Math.Round(ms[0], 1),
        maxMs = Math.Round(ms[^1], 1),
        p95Ms = Math.Round(p95, 1),
        avgFoundBytes = bytes,
        avgFoundItems = Math.Round(avgItems, 1),
        rulesPerSec = Math.Round(rulesPerSec, 1),
        itemsPerSec = Math.Round(itemsPerSec, 1),
        samplesMs = ms.Select(x => Math.Round(x, 1)).ToArray(),
    }, new System.Text.Json.JsonSerializerOptions { WriteIndented = true });
    File.WriteAllText(report, json, new UTF8Encoding(false));
    Console.WriteLine($"JSON 已写出: {report}");
}
return 0;

static double Percentile(double[] sorted, double p)
{
    if (sorted.Length == 0) return 0;
    if (sorted.Length == 1) return sorted[0];
    double rank = (p / 100.0) * (sorted.Length - 1);
    int lo = (int)Math.Floor(rank), hi = (int)Math.Ceiling(rank);
    return sorted[lo] + (sorted[hi] - sorted[lo]) * (rank - lo);
}

static string Human(long b)
{
    string[] u = { "B", "KB", "MB", "GB", "TB" };
    double v = b; int i = 0;
    while (v >= 1024 && i < u.Length - 1) { v /= 1024; i++; }
    return $"{v:0.##} {u[i]}";
}

static Dictionary<string, string> ParseArgs(string[] argv)
{
    var d = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
    for (int i = 0; i < argv.Length; i++)
    {
        var a = argv[i];
        if (a.StartsWith("--"))
        {
            var key = a[2..];
            if (key is "rules" or "runs" or "warmup" or "scope" or "json" && i + 1 < argv.Length)
                d[key] = argv[++i];
            else d[key] = "true";
        }
    }
    return d;
}
