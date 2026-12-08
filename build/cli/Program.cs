using System.Text;
using System.Text.Json;
using SpaceReclaimer.Engine;
using SpaceReclaimer.Rules;

// SpaceReclaimer 无界面 CLI —— 供人工核对与「虚拟机破坏性实测脚本」驱动引擎。
// 与 GUI 共用同一套规则解析与引擎,保证「所见即所清」。
//
// 用法:
//   srcli list   [--rules <dir>]                        列出全部规则(Id/级别/类别/默认勾选/需实测)
//   srcli scan   <id|all> [--rules <dir>]               只读扫描,不删除任何东西
//   srcli clean  <id> [--rules <dir>] --apply           真正清理(进回收站)。缺 --apply 时为干跑(dry-run)
//   srcli clean  <id> [--rules <dir>] --apply --no-recycle  直接删除(不进回收站,仅 VM 极端场景)
//   srcli clean  <id> [--rules <dir>] --apply --official-only  仅执行官方动作,不删文件
//   srcli plan   <id|all> [--rules <dir>]               打印将执行的文件路径与官方命令(不触碰系统)
//
// 退出码:0=成功;1=参数/规则错误;2=执行中出现错误。

const string DefaultRules = "rules";
var opts = ParseArgs(args);
if (opts is null) return 1;

var rulesDir = opts.GetValueOrDefault("rules", DefaultRules);
if (!Directory.Exists(rulesDir))
{
    // 回退到可执行文件旁的 rules/
    var alt = Path.Combine(AppContext.BaseDirectory, "rules");
    if (Directory.Exists(alt)) rulesDir = alt;
    else { Console.Error.WriteLine($"规则目录不存在: {rulesDir}"); return 1; }
}

var loader = new RuleSetLoader();
var load = loader.LoadDirectory(rulesDir);
if (load.HasErrors)
{
    Console.Error.WriteLine($"规则载入存在错误,已中止:");
    foreach (var i in load.Issues.Where(i => i.Severity == IssueSeverity.Error))
        Console.Error.WriteLine($"  - {i}");
    return 1;
}
var all = loader.Items;

var mode = opts.GetValueOrDefault("_mode", "");
return mode switch
{
    "list" => DoList(all),
    "plan" => DoPlan(all, opts, rulesDir),
    "scan" => DoRun(all, opts, rulesDir, EngineMode.Scan),
    "clean" => DoRun(all, opts, rulesDir, EngineMode.Clean),
    _ => Usage(),
};

static int Usage()
{
    Console.WriteLine("用法: srcli <list|plan|scan|clean> <id|all> [--rules <dir>] [选项]");
    Console.WriteLine("  list                     列出全部规则");
    Console.WriteLine("  plan   <id|all>          打印将清理的路径与官方命令(只读,不改系统)");
    Console.WriteLine("  scan   <id|all>          只读扫描体积");
    Console.WriteLine("  clean  <id> --apply      执行清理(默认进回收站);无 --apply 为干跑");
    Console.WriteLine("       [--no-recycle]      直接删除(不进回收站)");
    Console.WriteLine("       [--official-only]   仅官方动作,不删文件");
    Console.WriteLine("       [--scope machine|user]");
    return 1;
}

static int DoList(IReadOnlyList<RuleItem> all)
{
    Console.WriteLine($"{"Id",-42} {"级别",-6} {"类别",-14} {"默认",-4} {"实测",-4} 名称");
    foreach (var it in all.OrderBy(i => i.Level).ThenBy(i => i.Id, StringComparer.OrdinalIgnoreCase))
        Console.WriteLine($"{it.Id,-42} {LevelTag(it.Level),-6} {it.Category,-14} {(it.DefaultChecked ? "√" : " "),-4} {(it.RequireBreakTest ? "B" : " "),-4} {it.Name}");
    Console.WriteLine($"\n共 {all.Count} 条规则。");
    return 0;
}

static string LevelTag(CleanLevel l) => l switch
{
    CleanLevel.Safe => "L0",
    CleanLevel.Recommended => "L1",
    CleanLevel.Careful => "L2",
    CleanLevel.Risky => "L3",
    _ => "??",
};

static List<RuleItem> Select(IReadOnlyList<RuleItem> all, string selector)
    => selector.Equals("all", StringComparison.OrdinalIgnoreCase)
        ? all.ToList()
        : all.Where(i => i.Id.Equals(selector, StringComparison.OrdinalIgnoreCase)).ToList();

static int DoPlan(IReadOnlyList<RuleItem> all, Dictionary<string, string> opts, string rulesDir)
{
    var sel = Select(all, opts["_target"]);
    if (sel.Count == 0) { Console.Error.WriteLine($"未找到规则: {opts["_target"]}"); return 1; }
    foreach (var it in sel)
    {
        Console.WriteLine($"[{it.Id}] {it.Name}  ({LevelTag(it.Level)}/{it.Category}, 默认勾选={it.DefaultChecked}, 需实测={it.RequireBreakTest})");
        Console.WriteLine($"  {it.Description}");
        if (!string.IsNullOrWhiteSpace(it.Warning)) Console.WriteLine($"  ⚠ {it.Warning}");
        foreach (var p in it.Paths)
        {
            Console.WriteLine($"  · 路径 {p.Kind}{(p.CacheOnly ? " [缓存白名单]" : "")}{(p.Recursive ? " 递归" : "")}  {p.RootPath}");
            if (p.Query.Count > 0) Console.WriteLine($"      查询: {string.Join(" | ", p.Query)}");
            if (p.Excluded.Count > 0) Console.WriteLine($"      排除: {string.Join(" | ", p.Excluded)}");
        }
        foreach (var a in it.Actions)
        {
            var (exe, aargs) = OfficialHandlers.BuildCommand(a.Handler, a.Arguments);
            Console.WriteLine($"  · 官方动作 {a.Handler} → {(exe.Length == 0 ? "(无命令/自定义)" : $"{exe} {aargs}")}");
        }
        Console.WriteLine();
    }
    return 0;
}

static int DoRun(IReadOnlyList<RuleItem> all, Dictionary<string, string> opts, string rulesDir, EngineMode mode)
{
    var sel = Select(all, opts["_target"]);
    if (sel.Count == 0) { Console.Error.WriteLine($"未找到规则: {opts["_target"]}"); return 1; }

    bool apply = opts.ContainsKey("apply");
    bool noRecycle = opts.ContainsKey("no-recycle");
    bool officialOnly = opts.ContainsKey("official-only");
    var scope = opts.GetValueOrDefault("scope", "machine").Equals("user", StringComparison.OrdinalIgnoreCase)
        ? ScanScope.CurrentUser : ScanScope.Machine;

    if (mode == EngineMode.Clean && !apply)
        Console.WriteLine("[干跑] 未指定 --apply,不会删除任何内容。");

    IRecycler recycler = !apply
        ? new SimulatedRecycler(verbose: false)
        : (noRecycle ? new HardDeleteRecycler() : new RecycleBinRecycler());

    var orch = new CleanOrchestrator(scope, recycler);
    var progress = new Progress<ProgressReport>(p =>
        Console.Error.Write($"\r[{p.CompletedRules}/{p.TotalRules}] {Truncate(p.CurrentRule, 48),-48} {Human(p.BytesSoFar)}      "));

    SessionResult session;
    try
    {
        if (mode == EngineMode.Scan)
            session = orch.Scan(sel, progress, CancellationToken.None);
        else if (officialOnly)
            session = RunOfficialOnly(sel, apply);
        else
            session = orch.Clean(sel, progress, CancellationToken.None);
    }
    catch (Exception ex)
    {
        Console.Error.WriteLine($"\n执行异常: {ex.Message}");
        return 2;
    }
    Console.Error.WriteLine();

    // 控制台汇总
    Console.WriteLine();
    Console.WriteLine($"{"规则",-42} {"发现",-12} {"清理",-12} {"跳过",-6} 状态");
    long found = 0, cleaned = 0;
    foreach (var r in session.Rules)
    {
        found += r.FoundBytes; cleaned += r.CleanedBytes;
        var st = r.Succeeded ? "OK" : $"ERR: {Truncate(r.Error ?? "", 40)}";
        Console.WriteLine($"{Truncate(r.RuleId, 42),-42} {Human(r.FoundBytes),-12} {Human(r.CleanedBytes),-12} {r.SkippedItems,-6} {st}");
    }
    Console.WriteLine($"\n合计: 发现 {Human(found)}  清理 {Human(cleaned)}");

    // JSON 报告(供脚本解析)
    var report = opts.GetValueOrDefault("report", "");
    if (report.Length > 0)
    {
        var json = JsonSerializer.Serialize(new
        {
            mode = mode.ToString(),
            applied = apply,
            scope = scope.ToString(),
            totalFoundBytes = found,
            totalCleanedBytes = cleaned,
            rules = session.Rules.Select(r => new
            {
                r.RuleId, r.RuleName, r.FoundBytes, r.FoundItems,
                r.CleanedBytes, r.CleanedItems, r.SkippedItems, r.Succeeded, r.Error,
            }),
            log = session.Log.Select(l => new
            {
                timestamp = l.Timestamp.ToString("o"), l.RuleId, l.Action, l.Path, l.SizeBytes, l.Detail,
            }),
        }, new JsonSerializerOptions { WriteIndented = true, Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping });
        File.WriteAllText(report, json, new UTF8Encoding(false));
        Console.WriteLine($"报告已写出: {report}");
    }
    return session.Rules.Any(r => !r.Succeeded) ? 2 : 0;
}

static SessionResult RunOfficialOnly(IReadOnlyList<RuleItem> sel, bool apply)
{
    var session = new SessionResult();
    foreach (var it in sel)
    {
        var r = new RuleResult { RuleId = it.Id, RuleName = it.Name };
        foreach (var a in it.Actions)
        {
            var outcome = OfficialHandlers.Execute(a.Handler, a.Arguments, dryRun: !apply);
            session.Log.Add(new OperationRecord(DateTimeOffset.Now, it.Id, it.Name,
                outcome.Ok ? "Call" : "Error", a.Handler, 0, outcome.Ok ? outcome.Combined : outcome.Combined));
            if (!outcome.Ok) { r.Succeeded = false; r.Error = outcome.Combined; }
        }
        session.Rules.Add(r);
    }
    return session;
}

static string Human(long b)
{
    string[] u = { "B", "KB", "MB", "GB", "TB" };
    double v = b; int i = 0;
    while (v >= 1024 && i < u.Length - 1) { v /= 1024; i++; }
    return $"{v:0.##} {u[i]}";
}

static string Truncate(string s, int n) => s.Length <= n ? s : s[..(n - 1)] + "…";

static Dictionary<string, string>? ParseArgs(string[] argv)
{
    if (argv.Length == 0) return new() { ["_mode"] = "" };
    var d = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
    d["_mode"] = argv[0].ToLowerInvariant();
    var positional = new List<string>();
    for (int i = 1; i < argv.Length; i++)
    {
        var a = argv[i];
        if (a.StartsWith("--"))
        {
            var key = a[2..];
            if (key is "rules" or "report" or "scope" && i + 1 < argv.Length)
                d[key] = argv[++i];
            else
                d[key] = "true";
        }
        else positional.Add(a);
    }
    if (d["_mode"] is "plan" or "scan")
        d["_target"] = positional.Count > 0 ? positional[0] : "all";
    else if (d["_mode"] is "clean")
        d["_target"] = positional.Count > 0 ? positional[0] : "";
    else d["_target"] = positional.Count > 0 ? positional[0] : "";
    return d;
}

/// <summary>模拟回收站:只记录不删除,用于干跑。</summary>
internal sealed class SimulatedRecycler : IRecycler
{
    private readonly bool _verbose;
    public SimulatedRecycler(bool verbose) => _verbose = verbose;
    public void Delete(string path) { if (_verbose) Console.Error.WriteLine($"[simulate] recycle {path}"); }
    public void EmptyDirectory(string path) { if (_verbose) Console.Error.WriteLine($"[simulate] empty {path}"); }
}

/// <summary>硬删除:直接删,不进回收站(仅 VM 极端场景)。</summary>
internal sealed class HardDeleteRecycler : IRecycler
{
    public void Delete(string path)
    {
        if (Directory.Exists(path)) Directory.Delete(path, recursive: true);
        else if (File.Exists(path)) File.Delete(path);
    }
    public void EmptyDirectory(string path)
    {
        if (!Directory.Exists(path)) return;
        foreach (var f in Directory.GetFileSystemEntries(path)) Delete(f);
    }
}
