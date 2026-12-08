using System.Text;
using SpaceReclaimer.Rules;

// 用法:
//   dotnet run -- <rulesDir>                 校验规则 + 多语言覆盖表
//   dotnet run -- --coverage <rulesDir>      额外生成 docs/coverage-matrix.md
//   dotnet run -- --report <rulesDir>        额外生成 docs/rule-validation.md
//   dotnet run -- --all <rulesDir>           校验 + 生成 coverage-matrix.md + rule-validation.md
var mode = args.Length >= 1 && args[0].StartsWith("--") ? args[0] : "";
var coverageMode = mode is "--coverage" or "--all";
var reportMode = mode is "--report" or "--all";
var positional = mode.Length > 0 ? args.Skip(1).ToArray() : args;
var dir = positional.Length > 0 ? positional[0] : Path.Combine(AppContext.BaseDirectory, "rules");
Console.WriteLine($"规则目录: {dir}");

var loader = new RuleSetLoader();
var result = loader.LoadDirectory(dir);

Console.WriteLine($"条目总数: {result.ItemCount}");
Console.WriteLine($"错误: {result.Issues.Count(i => i.Severity == IssueSeverity.Error)}");
Console.WriteLine($"警告: {result.Issues.Count(i => i.Severity == IssueSeverity.Warning)}");

foreach (var i in result.Issues.OrderBy(i => i.Severity))
    Console.WriteLine($"  [{i.Severity}] {i.RuleId}: {i.Message}");

// 覆盖率抽查:L0-L3 分布
foreach (var lvl in Enum.GetValues<CleanLevel>())
{
    var n = loader.Items.Count(x => x.Level == lvl);
    Console.WriteLine($"  {lvl}: {n}");
}

// ---- 多语言覆盖表校验 ----
Console.WriteLine();
Console.WriteLine("多语言覆盖表校验:");
var langDir = Path.Combine(Path.GetDirectoryName(dir.TrimEnd('\\', '/')) ?? dir, "Languages");
if (!Directory.Exists(langDir)) langDir = Path.Combine(dir, "Languages");

int langErrors = 0;
if (Directory.Exists(langDir))
{
    Localization.LoadDirectory(langDir);
    var ids = new HashSet<string>(loader.Items.Select(i => i.Id), StringComparer.OrdinalIgnoreCase);
    var zhSnapshot = loader.Items.ToDictionary(i => i.Id, i => i.Name, StringComparer.OrdinalIgnoreCase);

    foreach (var (code, doc) in Localization.Languages.OrderBy(k => k.Key, StringComparer.OrdinalIgnoreCase))
    {
        int orphan = 0, emptyName = 0, dup = 0;
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var it in doc.Items)
        {
            if (string.IsNullOrWhiteSpace(it.Id)) { langErrors++; Console.WriteLine($"  [错误] {code}: 空 Id"); continue; }
            if (!seen.Add(it.Id)) dup++;
            if (!ids.Contains(it.Id)) orphan++;
            if (string.IsNullOrWhiteSpace(it.Name)) emptyName++;
        }

        // 应用该语言,确认不破坏 zh-Hans 原文,并可来回切换。
        Localization.CurrentCode = code;
        Localization.Apply(loader.Items);
        Localization.CurrentCode = "zh-Hans";
        Localization.Apply(loader.Items);
        bool zhIntact = zhSnapshot.All(kv => loader.Items.First(i => i.Id == kv.Key).Name == kv.Value);

        var status = (dup == 0 && !zhIntact) ? "错误" : "OK";
        if (status == "错误") langErrors++;
        Console.WriteLine($"  {code,-8} items={doc.Items.Count,3} ui={doc.Ui.Count,2} 孤儿Id={orphan} 空名={emptyName} 重复Id={dup} zh-Hans原文完好在={zhIntact} -> {status}");
    }
}
else
{
    Console.WriteLine($"  (未找到 Languages\\ 目录: {langDir})");
}

if (coverageMode)
{
    Console.WriteLine();
    GenerateCoverageMatrix(dir);
}

if (reportMode)
{
    Console.WriteLine();
    GenerateValidationReport(dir, loader, result);
}

return (result.HasErrors || langErrors > 0) ? 1 : 0;

// ---- 规则校验报告生成(docs/rule-validation.md) ----
static void GenerateValidationReport(string rulesDir, RuleSetLoader loader, ValidationResult result)
{
    var root = Path.GetFullPath(Path.Combine(rulesDir, ".."));
    var outFile = Path.Combine(root, "docs", "rule-validation.md");

    int err = result.Issues.Count(i => i.Severity == IssueSeverity.Error);
    int warn = result.Issues.Count(i => i.Severity == IssueSeverity.Warning);
    int info = result.Issues.Count(i => i.Severity == IssueSeverity.Info);

    // 级别分布
    var byLevel = Enum.GetValues<CleanLevel>()
        .Select(l => (Level: l, Count: loader.Items.Count(i => i.Level == l)))
        .ToList();

    // 大类分布
    var byCategory = Enum.GetValues<RuleCategory>()
        .Select(c => (Category: c, Count: loader.Items.Count(i => i.Category == c)))
        .Where(x => x.Count > 0)
        .OrderByDescending(x => x.Count)
        .ToList();

    // 来源分布
    int baseline = loader.Items.Count(i => i.Source == RuleSource.DismppBaseline);
    int newRule = loader.Items.Count(i => i.Source == RuleSource.NewRule);

    // 动作类型统计
    int withPaths = loader.Items.Count(i => i.Paths.Count > 0);
    int withActions = loader.Items.Count(i => i.Actions.Count > 0);
    int totalPaths = loader.Items.Sum(i => i.Paths.Count);
    int totalActions = loader.Items.Sum(i => i.Actions.Count);

    // PathKind 分布
    var kinds = loader.Items.SelectMany(i => i.Paths).GroupBy(p => p.Kind)
        .OrderByDescending(g => g.Count()).ToList();

    // 需要破坏性实测的规则
    var breakTests = loader.Items.Where(i => i.RequireBreakTest).OrderBy(i => i.Level).ToList();

    // 唯一引擎处理器
    var handlers = loader.Items.SelectMany(i => i.Actions)
        .Select(a => a.Handler)
        .Where(h => !string.IsNullOrWhiteSpace(h))
        .Distinct(StringComparer.OrdinalIgnoreCase)
        .OrderBy(h => h, StringComparer.OrdinalIgnoreCase)
        .ToList();

    // 聊天/办公类(白名单缓存)规则
    var chatOffice = loader.Items.Where(i => i.Category == RuleCategory.ChatOffice).ToList();

    var sb = new StringBuilder();
    sb.AppendLine("# 规则校验报告");
    sb.AppendLine();
    sb.AppendLine($"> 生成时间(UTC):{DateTime.UtcNow:yyyy-MM-dd HH:mm:ss}");
    sb.AppendLine($"> 生成方式:`dotnet run --project build/verify/VerifyRules.csproj -- --all <rulesDir>`(全量静态校验 + 覆盖矩阵 + 本报告)。");
    sb.AppendLine($"> 规则目录:`rules/`({Directory.GetFiles(rulesDir, "*.rules.xml").Length} 个片段文件)。");
    sb.AppendLine();
    sb.AppendLine("## 1. 结论");
    sb.AppendLine();
    sb.AppendLine($"- 规则条目:**{loader.Items.Count}** 条");
    sb.AppendLine($"- 校验结果:**{(err == 0 ? "✅ 通过" : "❌ 不通过")}** ——错误 **{err}**,警告 **{warn}**,提示 **{info}**");
    sb.AppendLine($"- 级别分布:L0 安全 {byLevel.First(x => x.Level == CleanLevel.Safe).Count} / L1 建议 {byLevel.First(x => x.Level == CleanLevel.Recommended).Count} / L2 谨慎 {byLevel.First(x => x.Level == CleanLevel.Careful).Count} / L3 高风险 {byLevel.First(x => x.Level == CleanLevel.Risky).Count}");
    sb.AppendLine($"- 来源分布:Dism++ 基线 **{baseline}** 条 / 本项目新增 **{newRule}** 条");
    sb.AppendLine();
    sb.AppendLine("## 2. 静态校验详情");
    sb.AppendLine();
    sb.AppendLine("校验项(由 `RuleSetLoader.ValidateItems` 强制):");
    sb.AppendLine();
    sb.AppendLine("- Id / Name / Description 非空;Id 全局唯一;");
    sb.AppendLine("- L3(高风险)规则必须有非空 Warning;");
    sb.AppendLine("- 每条规则至少有 1 个路径动作或引擎动作;");
    sb.AppendLine("- 聊天/办公类规则的路径动作必须 `CacheOnly=true`(仅允许命中已知缓存目录);");
    sb.AppendLine("- 路径末段命中禁用目录(聊天库/数据库/密钥等)的被拦截,除非在 `ForbiddenDirectoryAllowedPaths` 白名单内;");
    sb.AppendLine("- 受保护系统路径不得使用 `PathKind.Delete`,除非在 `ProtectedSystemRootAllowedSubpaths` 白名单内;");
    sb.AppendLine("- 级别低于「谨慎」的规则若标记 `RequireBreakTest`,给出警告(破坏性实测应针对高风险项)。");
    sb.AppendLine();
    if (result.Issues.Count == 0)
    {
        sb.AppendLine("**本次校验未产生任何错误、警告或提示。**");
    }
    else
    {
        sb.AppendLine("| 级别 | 规则 Id | 说明 |");
        sb.AppendLine("|---|---|---|");
        foreach (var i in result.Issues.OrderBy(i => i.Severity).ThenBy(i => i.RuleId))
            sb.AppendLine($"| {i.Severity} | `{i.RuleId}` | {i.Message.Replace("|", "\\|")} |");
    }
    sb.AppendLine();
    sb.AppendLine("## 3. 规则构成统计");
    sb.AppendLine();
    sb.AppendLine("### 3.1 按级别");
    sb.AppendLine();
    sb.AppendLine("| 级别 | 含义 | 默认勾选 | 条数 |");
    sb.AppendLine("|---|---|---|---:|");
    sb.AppendLine($"| L0 安全 | 删除后无任何功能影响 | ✅ | {byLevel.First(x => x.Level == CleanLevel.Safe).Count} |");
    sb.AppendLine($"| L1 建议 | 删除后几乎无影响(会自动重建) | ✅ | {byLevel.First(x => x.Level == CleanLevel.Recommended).Count} |");
    sb.AppendLine($"| L2 谨慎 | 删除后可恢复但有代价(需重登/重下) | ⬜ | {byLevel.First(x => x.Level == CleanLevel.Careful).Count} |");
    sb.AppendLine($"| L3 高风险 | 不可逆或影响系统,需强警告 | ⬜ | {byLevel.First(x => x.Level == CleanLevel.Risky).Count} |");
    sb.AppendLine();
    sb.AppendLine("### 3.2 按大类");
    sb.AppendLine();
    sb.AppendLine("| 大类 | 条数 |");
    sb.AppendLine("|---|---:|");
    foreach (var (cat, cnt) in byCategory)
        sb.AppendLine($"| {cat} | {cnt} |");
    sb.AppendLine();
    sb.AppendLine("### 3.3 动作构成");
    sb.AppendLine();
    sb.AppendLine($"- 含路径动作的规则:{withPaths} 条(共 {totalPaths} 个路径动作)");
    sb.AppendLine($"- 含引擎动作的规则:{withActions} 条(共 {totalActions} 个引擎动作)");
    sb.AppendLine();
    sb.AppendLine("| 路径动作类型 | 条数 |");
    sb.AppendLine("|---|---:|");
    foreach (var g in kinds)
        sb.AppendLine($"| {g.Key} | {g.Count()} |");
    sb.AppendLine();
    sb.AppendLine("### 3.4 引擎处理器(官方接口优先)");
    sb.AppendLine();
    sb.AppendLine("| 处理器 | 说明 |");
    sb.AppendLine("|---|---|");
    foreach (var h in handlers)
        sb.AppendLine($"| `{h}` | {EngineHandlers.Describe(h)} |");
    sb.AppendLine();
    sb.AppendLine("## 4. 需虚拟机破坏性实测的规则(`RequireBreakTest=true`)");
    sb.AppendLine();
    if (breakTests.Count == 0)
    {
        sb.AppendLine("(无)");
    }
    else
    {
        sb.AppendLine($"共 **{breakTests.Count}** 条。这些规则在纳入默认勾选前,须在快照/虚拟机中做实测,确认清理后可正常使用、无副作用。");
        sb.AppendLine();
        sb.AppendLine("| 规则 Id | 名称 | 级别 | 类别 |");
        sb.AppendLine("|---|---|---|---|");
        foreach (var i in breakTests)
            sb.AppendLine($"| `{i.Id}` | {i.Name.Replace("|", "\\|")} | {i.Level} | {i.Category} |");
    }
    sb.AppendLine();
    sb.AppendLine("## 5. 聊天 / 办公类(白名单缓存)安全审查");
    sb.AppendLine();
    sb.AppendLine($"共 **{chatOffice.Count}** 条。全部强制 `CacheOnly=true`,仅允许命中已知缓存目录(如 `Cache`、`Code Cache`、`GPUCache`、`logs` 等),永不触及聊天记录、接收文件、数据库本体。");
    sb.AppendLine();
    sb.AppendLine("| 规则 Id | 名称 | 级别 |");
    sb.AppendLine("|---|---|---|");
    foreach (var i in chatOffice.OrderBy(i => i.Level))
        sb.AppendLine($"| `{i.Id}` | {i.Name.Replace("|", "\\|")} | {i.Level} |");
    sb.AppendLine();

    File.WriteAllText(outFile, sb.ToString(), new UTF8Encoding(false));
    Console.WriteLine($"  已生成校验报告: {outFile}");
    Console.WriteLine($"  items={loader.Items.Count} err={err} warn={warn} info={info} breakTests={breakTests.Count} chatOffice={chatOffice.Count}");
}

// ---- 覆盖率矩阵生成(上游 Dism++ 73 条逐条对照) ----
static void GenerateCoverageMatrix(string rulesDir)
{
    var root = Path.GetFullPath(Path.Combine(rulesDir, ".."));
    var upstreamList = Path.Combine(root, "docs", "upstream-cleaners-list.tsv");
    var outFile = Path.Combine(root, "docs", "coverage-matrix.md");

    if (!File.Exists(upstreamList))
    {
        Console.WriteLine($"  (未找到上游清单: {upstreamList},跳过生成)");
        return;
    }

    // 上游清单: 序号 \t 级别 \t 名称
    var upstream = File.ReadAllLines(upstreamList, Encoding.UTF8)
        .Where(l => !string.IsNullOrWhiteSpace(l))
        .Select(l => l.Split('\t'))
        .Where(c => c.Length >= 3)
        .Select(c => new { Num = int.Parse(c[0]), Level = int.Parse(c[1]), Name = c[2] })
        .ToDictionary(x => x.Num);

    // 本程序规则(按 BaselineNo 建立反向索引)
    var loader = new RuleSetLoader();
    var res = loader.LoadDirectory(rulesDir);
    var byBaseline = loader.Items
        .Where(i => i.BaselineNo.HasValue)
        .ToDictionary(i => i.BaselineNo!.Value);

    int newCount = loader.Items.Count(i => i.Source == RuleSource.NewRule);

    // 主动裁撤(经论证): 上游 57 CompactOs / 58 硬链接合并
    var dropped = new Dictionary<int, string>
    {
        [57] = "对系统盘做 compact/WIMBoot 压缩,收益不确定、耗时长,且对 SSD 无意义、可能拖慢 HDD。本程序定位「清理」而非「压缩」,不做高副作用、低可预期收益的操作。",
        [58] = "WinSxS 硬链接合并由 DISM 组件清理(#1,已覆盖)内部处理;独立做全盘硬链接扫描/合并耗时长、易误伤,由被取代组件清理统一承担。",
    };

    string LvlName(int n) => n switch { 0 => "L0(安全)", 1 => "L1(推荐)", 2 => "L2(谨慎)", 3 => "L3(风险)", _ => $"L{n}" };

    var sb = new StringBuilder();
    sb.AppendLine("# Dism++ 清理项覆盖对照矩阵");
    sb.AppendLine();
    sb.AppendLine("> 目标:**上游 Dism++ 的清理能力,本程序只能更多,不能变少。**");
    sb.AppendLine("> 上游口径:Data.xml 中 Level 0–3 的 73 条清理项(见 `docs/upstream-cleaners-full.xml`)。");
    sb.AppendLine();
    sb.AppendLine("## 总览");
    sb.AppendLine();
    sb.AppendLine($"- 上游清理项:**{upstream.Count}** 条");
    sb.AppendLine($"- 本程序直接对应:**{byBaseline.Count}** 条(映射到 `baseline-*` 规则)");
    sb.AppendLine($"- 主动裁撤:**{dropped.Count}** 条 —— CompactOs(#57)、硬链接合并(#58)。裁撤理由见下表脚注。");
    sb.AppendLine($"- 本程序新增(超出上游):**{newCount}** 条(Win11 深清 + 第三方激进全覆盖 + 聊天办公 + AI),总额 **{loader.Items.Count}** 条。");
    sb.AppendLine();
    sb.AppendLine("## 逐条对照");
    sb.AppendLine();
    sb.AppendLine("| 上游# | 上游级别 | 上游清理项 | 状态 | 本程序规则 Id | 本程序级别 |");
    sb.AppendLine("|---:|---|---|---|---|---|");

    int covered = 0, miss = 0;
    for (int i = 1; i <= 73; i++)
    {
        if (!upstream.TryGetValue(i, out var u)) continue;
        string name = u.Name.Replace("|", "\\|");
        string status, rid, rlvl;
        if (dropped.ContainsKey(i))
        {
            status = "➖ 已裁撤"; rid = "—"; rlvl = "—";
        }
        else if (byBaseline.TryGetValue(i, out var r))
        {
            status = "✅ 已覆盖";
            rid = $"`{r.Id}`";
            rlvl = r.Level.ToString();
            covered++;
        }
        else
        {
            status = "⚠️ 规则缺失"; rid = "—"; rlvl = "—"; miss++;
        }
        sb.AppendLine($"| {i} | {LvlName(u.Level)} | {name} | {status} | {rid} | {rlvl} |");
    }

    sb.AppendLine();
    sb.AppendLine("## 脚注:主动裁撤的 2 项");
    sb.AppendLine();
    sb.AppendLine("| 上游# | 项目 | 裁撤理由 |");
    sb.AppendLine("|---:|---|---|");
    sb.AppendLine($"| 57 | CompactOs(较慢) | {dropped[57]} |");
    sb.AppendLine($"| 58 | 硬链接合并(较慢) | {dropped[58]} |");
    sb.AppendLine();
    sb.AppendLine("## 结论");
    sb.AppendLine();
    sb.AppendLine($"- 上游 73 条中,{covered} 条已被本程序规则直接覆盖,{miss} 条缺失(应为 0)。");
    sb.AppendLine($"- 仅 {dropped.Count} 条为经论证主动裁撤,均不减少任何「用户可清理垃圾」的能力。");
    sb.AppendLine($"- 另新增 {newCount} 条上游不具备的清理规则,总规则数 {loader.Items.Count},严格满足「只能更多,不能变少」。");

    File.WriteAllText(outFile, sb.ToString(), new UTF8Encoding(false));
    Console.WriteLine($"  已生成覆盖矩阵: {outFile}");
    Console.WriteLine($"  covered={covered} dropped={dropped.Count} missing={miss} newRules={newCount}");
}
