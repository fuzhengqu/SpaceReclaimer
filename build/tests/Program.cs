using System.Text.RegularExpressions;
using SpaceReclaimer.Rules;

// 规则安全不变量回归测试(无外部测试框架,零依赖)。
// 用法: dotnet run --project build/tests/RuleValidationTests.csproj -- <rulesDir>
// 退出码: 0=全部通过, 1=存在失败。可直接接入 CI / 一键构建脚本。

var rulesDir = args.Length > 0 ? args[0] : Path.Combine(AppContext.BaseDirectory, "rules");
if (!Directory.Exists(rulesDir))
{
    Console.WriteLine($"规则目录不存在: {rulesDir}");
    return 1;
}

int passed = 0, failed = 0;
var failures = new List<string>();

void Check(string name, Func<(bool ok, string detail)> body)
{
    try
    {
        var (ok, detail) = body();
        if (ok) { passed++; }
        else { failed++; failures.Add($"{name}: {detail}"); Console.WriteLine($"  [FAIL] {name} - {detail}"); }
    }
    catch (Exception ex)
    {
        failed++; failures.Add($"{name}: 异常 {ex.GetType().Name}: {ex.Message}");
        Console.WriteLine($"  [FAIL] {name} - 异常 {ex.Message}");
    }
}

void True(string name, bool ok, string detail = "") =>
    Check(name, () => (ok, ok ? "" : (detail.Length > 0 ? detail : "断言为假")));

// ---- 载入规则 ----
var loader = new RuleSetLoader();
var result = loader.LoadDirectory(rulesDir);
var items = loader.Items;

Console.WriteLine($"规则目录: {rulesDir}");
Console.WriteLine($"条目数: {items.Count}  错误: {result.Issues.Count(i => i.Severity == IssueSeverity.Error)}  警告: {result.Issues.Count(i => i.Severity == IssueSeverity.Warning)}");
Console.WriteLine("运行规则安全不变量测试...");

// ============ 1. 静态校验必须零错误 ============
True("静态校验零错误", !result.HasErrors,
    $"存在 {result.Issues.Count(i => i.Severity == IssueSeverity.Error)} 个错误");
True("静态校验零警告", result.Issues.Count(i => i.Severity == IssueSeverity.Warning) == 0,
    $"存在 {result.Issues.Count(i => i.Severity == IssueSeverity.Warning)} 个警告");

// ============ 2. 基本完整性 ============
True("Id 非空且唯一", items.All(i => !string.IsNullOrWhiteSpace(i.Id)) &&
    items.Select(i => i.Id).Distinct(StringComparer.OrdinalIgnoreCase).Count() == items.Count);
True("Name 非空", items.All(i => !string.IsNullOrWhiteSpace(i.Name)));
True("Description 非空", items.All(i => !string.IsNullOrWhiteSpace(i.Description)));
True("每条规则至少一个路径或动作", items.All(i => i.Paths.Count > 0 || i.Actions.Count > 0));

// ============ 3. 高风险规则必须有警告 ============
True("L3 规则均有 Warning", items.Where(i => i.Level == CleanLevel.Risky).All(i => !string.IsNullOrWhiteSpace(i.Warning)),
    "存在 L3 规则缺 Warning");

// ============ 4. 默认勾选只允许 L0/L1 ============
True("默认勾选仅 L0/L1", items.Where(i => i.DefaultChecked).All(i => i.Level is CleanLevel.Safe or CleanLevel.Recommended),
    "存在 L2/L3 被默认勾选");
True("L2/L3 默认不勾", items.Where(i => i.Level is CleanLevel.Careful or CleanLevel.Risky).All(i => !i.DefaultChecked),
    "存在 L2/L3 被默认勾选");

// ============ 5. 聊天/办公类:必须 CacheOnly,且末段必须是缓存目录名 ============
var chat = items.Where(i => i.Category == RuleCategory.ChatOffice).ToList();
True("聊天办公类非空", chat.Count > 0);
foreach (var it in chat)
{
    True($"聊天办公[{it.Id}] 路径全部 CacheOnly", it.Paths.All(p => p.CacheOnly),
        "存在未标记 CacheOnly 的路径");
    foreach (var p in it.Paths)
    {
        // 命中缓存的根路径末段名必须是缓存语义目录
        var last = LastSegment(p.RootPath);
        // 允许根路径末段为缓存目录,或 Query 模式名为缓存目录(引擎在该根下按 Query 过滤)
        var segs = new List<string> { last };
        segs.AddRange(p.Query.Select(LastSegment));
        True($"聊天办公[{it.Id}] 命中缓存语义目录({string.Join("|", segs)})",
            segs.Any(Guardrails.IsCacheDirectoryName),
            $"路径 {p.RootPath} / Query[{string.Join(",", p.Query)}] 未命中任何缓存目录名");
    }
}

// ============ 6. 全局:任何路径末段都不得命中禁清目录(除非在白名单) ============
foreach (var it in items)
{
    foreach (var p in it.Paths)
    {
        var segs = new[] { LastSegment(p.RootPath) }.Concat(p.Query.Select(LastSegment)).ToList();
        foreach (var seg in segs)
        {
            if (string.IsNullOrWhiteSpace(seg)) continue;
            if (Guardrails.IsForbiddenDirectory(seg) && !Guardrails.IsForbiddenDirectoryAllowedPath(p.RootPath))
            {
                True($"禁清目录拦截[{it.Id}] ({seg})", false,
                    $"路径 {p.RootPath} 命中禁清目录 '{seg}' 且不在白名单");
            }
        }
    }
}
True("禁清目录全局扫描完成", true);

// ============ 7. 受保护系统根:不得直接 Delete(除非在白名单叶子) ============
foreach (var it in items)
{
    foreach (var p in it.Paths)
    {
        if (p.Kind != PathKind.Delete) continue;
        var probe = ExpandProbe(p.RootPath);
        if (Guardrails.IsProtectedSystemPath(probe) && !Guardrails.IsProtectedSystemAllowedSubpath(probe))
        {
            True($"受保护根拦截[{it.Id}]", false,
                $"路径 {p.RootPath} 位于受保护根下却使用 Delete");
        }
    }
}
True("受保护根全局扫描完成", true);

// ============ 8. 任何一个 Delete 路径的目标都不应是用户数据目录本体 ============
// (ChatOffice 已单独校验;此处额外确认聊天类规则不含 Msg/File/FileStorage 等)
var chatForbidden = new Regex(@"^(Msg|MsgAttach|File|FileRecv|FileStorage|Image|Video|Pic|Storage|DB|Data)$", RegexOptions.IgnoreCase);
foreach (var it in chat)
{
    foreach (var p in it.Paths)
    {
        var seg = LastSegment(p.RootPath);
        True($"聊天办公[{it.Id}] 根非用户数据目录({seg})", !chatForbidden.IsMatch(seg),
            $"根路径末段 '{seg}' 疑似用户数据目录");
    }
}

// ============ 9. 引擎处理器必须已登记 ============
foreach (var it in items)
{
    foreach (var a in it.Actions)
    {
        if (string.IsNullOrWhiteSpace(a.Handler)) continue;
        True($"引擎处理器已登记[{it.Id}] ({a.Handler})", EngineHandlers.IsKnown(a.Handler),
            $"处理器 '{a.Handler}' 未登记");
    }
}

// ============ 10. 覆盖度:基线条目数量 ============
// 说明:安全决策 C 已彻底移除 baseline-13(系统自带 Appx 移除),故基线条目为 70。
var baseline = items.Count(i => i.Source == RuleSource.DismppBaseline);
True("基线规则数 >= 70", baseline >= 70, $"实际 {baseline}");
True("规则总数 >= 157", items.Count >= 157, $"实际 {items.Count}");
True("已移除 baseline-13-system-appx", items.All(i => i.Id != "baseline-13-system-appx"),
    "系统自带 Appx 移除规则应已删除");
True("安装源规则均 >= L2 且有 Warning",
    items.Where(i => i.Paths.Any(p => Guardrails.IsUninstallSourcePath(p.RootPath)))
         .All(i => i.Level >= CleanLevel.Careful && !string.IsNullOrWhiteSpace(i.Warning)),
    "命中安装源的规则必须 >= L2 谨慎并填写 Warning");

// ============ 11. #1 卸载残留不变量 ============
var residueItems = items.Where(i => !string.IsNullOrWhiteSpace(i.Applicable?.ResidueFor)).ToList();
True("卸载残留规则存在", residueItems.Count > 0, $"实际 {residueItems.Count}");
True("卸载残留规则均 >= L2 谨慎",
    residueItems.All(i => i.Level >= CleanLevel.Careful),
    "卸载残留规则必须 >= L2(默认不勾选)");
True("卸载残留规则均有 Warning",
    residueItems.All(i => !string.IsNullOrWhiteSpace(i.Warning)),
    "卸载残留规则必须填写残留清理风险提示");
True("卸载残留应用名均已登记",
    residueItems.All(i => ResidueRegistry.IsKnown(i.Applicable!.ResidueFor!)),
    "ResidueFor 应用名必须在 ResidueRegistry 登记");
True("卸载残留路径均 CacheOnly 且命中缓存语义名",
    residueItems.All(i => i.Paths.All(p =>
        p.CacheOnly && (p.Query.Count > 0
            ? p.Query.All(q => Guardrails.IsCacheDirectoryName(q.Trim('*', '?', '\\', '/')))
            : Guardrails.IsCacheDirectoryName(LastSegment(p.RootPath))))),
    "违规: " + string.Join(" | ", residueItems.SelectMany(i => i.Paths
        .Where(p => !(p.CacheOnly && (p.Query.Count > 0
            ? p.Query.All(q => Guardrails.IsCacheDirectoryName(q.Trim('*', '?', '\\', '/')))
            : Guardrails.IsCacheDirectoryName(LastSegment(p.RootPath)))))
        .Select(p => $"{i.Id}:{p.RootPath}[{string.Join(",", p.Query)}]"))));
True("卸载残留规则不触碰用户数据目录名(末段)",
    residueItems.All(i => i.Paths.All(p =>
        !Guardrails.IsForbiddenDirectory(LastSegment(p.RootPath)))),
    "卸载残留规则末段不得命中任何用户数据目录名");

Console.WriteLine();
Console.WriteLine($"通过: {passed}  失败: {failed}");
if (failed > 0)
{
    Console.WriteLine("失败明细:");
    foreach (var f in failures) Console.WriteLine($"  - {f}");
    return 1;
}
Console.WriteLine("✅ 全部规则安全不变量测试通过。");
return 0;

// ---- 辅助 ----
static string LastSegment(string path)
{
    if (string.IsNullOrWhiteSpace(path)) return string.Empty;
    var t = path.TrimEnd('\\', '/');
    var idx = t.LastIndexOfAny(new[] { '\\', '/' });
    return idx >= 0 ? t[(idx + 1)..] : t;
}

static string ExpandProbe(string path) =>
    Environment.ExpandEnvironmentVariables(path.TrimEnd('\\', '/'));
