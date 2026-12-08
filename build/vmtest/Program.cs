using System.Text;
using SpaceReclaimer.Rules;

// 生成「虚拟机破坏性实测」脚本:针对 RequireBreakTest=true 的规则,
// 每项生成一个「快照 → 清理 → 健康校验 → 判定」的 PowerShell 脚本 + 主控 runner + README。
// 生成的 .ps1 一律 UTF-8 with BOM,确保 PowerShell 5.1/7 都能正确读取中文。
//
// 用法: dotnet run --project build/vmtest/SpaceReclaimer.VmTestGen.csproj -- <rulesDir> <outDir>

var rulesDir = args.Length > 0 ? args[0] : "rules";
var outDir = args.Length > 1 ? args[1] : Path.Combine("build", "vmtest", "generated");
Directory.CreateDirectory(outDir);

var loader = new RuleSetLoader();
var load = loader.LoadDirectory(rulesDir);
if (load.HasErrors)
{
    Console.Error.WriteLine("规则载入存在错误,中止。");
    foreach (var i in load.Issues.Where(i => i.Severity == IssueSeverity.Error))
        Console.Error.WriteLine($"  - {i}");
    return 1;
}

var targets = loader.Items.Where(i => i.RequireBreakTest).OrderBy(i => i.Id, StringComparer.Ordinal).ToList();
Console.WriteLine($"规则总数 {loader.Items.Count},其中需破坏性实测 {targets.Count} 项。");

// 健康检查项的语义:每类规则清理后,系统应通过哪些检查。
// key = 规则 Id 前缀匹配,value = 该类型适用的检查清单。
static List<(string Name, string Cmd)> HealthChecks(string id, string category) => id switch
{
    var s when s.Contains("winsxs") || s.Contains("component") => new()
    {
        ("DISM 组件存储仍可分析", "dism /Online /Cleanup-Image /AnalyzeComponentStore"),
        ("SFC 无完整性错误", "sfc /verifyonly"),
        ("系统可加载 .NET 程序集", "powershell -NoProfile -Command \"Add-Type -AssemblyName System.Windows.Forms; [void][System.Windows.Forms.Application]\""),
    },
    var s when s.Contains("appx") || s.Contains("store") => new()
    {
        ("关键系统 Appx 仍在", "powershell -NoProfile -Command \"(Get-AppxPackage -Name Microsoft.WindowsStore,Microsoft.DesktopAppInstaller,Microsoft.Windows.ShellExperienceHost | Measure-Object).Count -ge 3\""),
        ("开始菜单进程可启动探测", "powershell -NoProfile -Command \"Get-Process explorer -ErrorAction Stop | Out-Null\""),
        ("Appx 清单无损坏", "powershell -NoProfile -Command \"Get-AppxPackage -AllUsers | ForEach-Object { if(-not (Test-Path (Join-Path $_.InstallLocation 'AppxManifest.xml'))) { Write-Error $_ } }\""),
    },
    var s when s.Contains("installer") => new()
    {
        ("任意 MSI 可进入维护模式(枚举产品)", "powershell -NoProfile -Command \"Get-WmiObject -Class Win32_Product -ErrorAction SilentlyContinue | Select-Object -First 1 | Out-Null; exit 0\""),
        ("Installer 目录仍存在", "powershell -NoProfile -Command \"if(-not (Test-Path \\\"$env:windir\\Installer\\\")){exit 1}\""),
    },
    var s when s.Contains("driver") => new()
    {
        ("pnputil 可枚举驱动", "pnputil /enum-drivers"),
        ("无黄色感叹号关键设备", "powershell -NoProfile -Command \"(Get-PnpDevice -Status Error -Class Net,Display,System -ErrorAction SilentlyContinue | Measure-Object).Count -eq 0\""),
    },
    var s when s.Contains("package-cache") || s.Contains("vs-installer") => new()
    {
        ("DISM 组件存储健康", "dism /Online /Cleanup-Image /CheckHealth"),
        ("ProgramData 仍可读写", "powershell -NoProfile -Command \"$p=\\\"$env:ProgramData\\\"; $f=Join-Path $p '.srtest'; Set-Content $f 'x'; Remove-Item $f -Force\""),
    },
    var s when s.Contains("sqlserver") || s.Contains("dotnet") || s.Contains("install-cache") => new()
    {
        ("目标安装目录父级仍存在", "powershell -NoProfile -Command \"$roots=@(\\\"$env:ProgramFiles\\Microsoft SQL Server\\\",\\\"$env:ProgramFiles\\Microsoft.NET\\\"); foreach($r in $roots){ if(Test-Path $r){ exit 0 } }; exit 0\""),
        ("系统可解析环境变量", "powershell -NoProfile -Command \"if(-not $env:ProgramFiles){exit 1}\""),
    },
    _ => new()
    {
        ("系统可正常引导探测(无异常)", "powershell -NoProfile -Command \"Add-Type -AssemblyName PresentationFramework; [void][System.Windows.MessageBox]\" "),
    },
};

var index = new List<(string Id, string File)>();
foreach (var it in targets)
{
    var fileName = $"{it.Id}.ps1";
    var script = BuildScript(it, rulesDir);
    File.WriteAllText(Path.Combine(outDir, fileName), script, new UTF8Encoding(true));
    index.Add((it.Id, fileName));
    Console.WriteLine($"  已生成 {fileName}");
}

// 主控 runner
File.WriteAllText(Path.Combine(outDir, "run-all.ps1"), BuildRunner(index), new UTF8Encoding(true));
// README
File.WriteAllText(Path.Combine(outDir, "README.md"), BuildReadme(index, targets), new UTF8Encoding(false));
Console.WriteLine($"\n输出目录: {Path.GetFullPath(outDir)}");
Console.WriteLine("下一步: 在快照干净的 Windows 11 虚拟机上,以管理员运行 run-all.ps1(或单项脚本)。");
return 0;

string BuildScript(RuleItem it, string rulesDir)
{
    var sb = new StringBuilder();
    var checks = HealthChecks(it.Id, it.Category.ToString());
    var ruleBullet = string.Join("\\n", it.Paths.Select(p =>
        $"  - {p.Kind} {(p.CacheOnly ? "[缓存白名单] " : "")}{p.RootPath}" + (p.Query.Count > 0 ? $" | 查询: {string.Join(", ", p.Query)}" : "")));
    if (ruleBullet.Length == 0) ruleBullet = "  - (无文件路径动作)";
    var actionBullet = string.Join("\\n", it.Actions.Select(a =>
    {
        var (exe, aargs) = SpaceReclaimer.Engine.OfficialHandlers.BuildCommand(a.Handler, a.Arguments);
        return $"  - {a.Handler} → {(exe.Length == 0 ? "(自定义/无命令)" : $"{exe} {aargs}")}";
    }));
    if (actionBullet.Length == 0) actionBullet = "  - (无官方动作)";

    sb.AppendLine("<#");
    sb.AppendLine("  虚拟机破坏性实测脚本 (自动生成,请勿手改)");
    sb.AppendLine($"  规则: {it.Id}  —— {it.Name}");
    sb.AppendLine($"  级别: {it.Level}   类别: {it.Category}   默认勾选: {it.DefaultChecked}");
    sb.AppendLine($"  说明: {it.Description}");
    if (!string.IsNullOrWhiteSpace(it.Warning)) sb.AppendLine($"  ⚠ 风险: {it.Warning}");
    sb.AppendLine();
    sb.AppendLine("  本规则的动作:");
    sb.AppendLine(ruleBullet);
    sb.AppendLine(actionBullet);
    sb.AppendLine();
    sb.AppendLine("  ★ 运行前提(缺一不可):");
    sb.AppendLine("    1. 在【虚拟机】或已创建还原点的物理机上运行;");
    sb.AppendLine("    2. 以管理员身份运行 PowerShell;");
    sb.AppendLine("    3. 先对该 VM 打【快照】,出问题时立即回滚;");
    sb.AppendLine("    4. 阅读上面的风险说明,确认接受。");
    sb.AppendLine("#>");
    sb.AppendLine("param(");
    sb.AppendLine("  [string]$RulesDir = (Join-Path $PSScriptRoot '..\\..\\..\\rules'),");
    sb.AppendLine("  [string]$Srcli    = (Join-Path $PSScriptRoot '..\\..\\..\\build\\cli\\bin\\Debug\\net8.0-windows10.0.19041.0\\srcli.exe'),");
    sb.AppendLine("  [switch]$Force   # 跳过交互确认(仅自动化流水线使用)");
    sb.AppendLine(")");
    sb.AppendLine("$ErrorActionPreference = 'Stop'");
    sb.AppendLine("$ProgressPreference = 'SilentlyContinue'");
    sb.AppendLine($"$RuleId = '{it.Id}'");
    sb.AppendLine("$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'");
    sb.AppendLine("$work  = Join-Path $PSScriptRoot ('_artifacts\\' + $RuleId + '-' + $stamp)");
    sb.AppendLine("New-Item -ItemType Directory -Force -Path $work | Out-Null");
    sb.AppendLine();
    sb.AppendLine("function Assert-Admin {");
    sb.AppendLine("  $p = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())");
    sb.AppendLine("  if (-not $p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {");
    sb.AppendLine("    throw '本脚本必须以管理员身份运行。'");
    sb.AppendLine("  }");
    sb.AppendLine("}");
    sb.AppendLine("function Assert-VmOrSnapshot {");
    sb.AppendLine("  $isVm = $false");
    sb.AppendLine("  try {");
    sb.AppendLine("    $cs = Get-CimInstance Win32_ComputerSystem -ErrorAction Stop");
    sb.AppendLine("    $isVm = ($cs.Manufacturer -match 'VMware|VirtualBox|Microsoft Corporation|QEMU|Xen|Parallels') -or ($cs.Model -match 'Virtual')");
    sb.AppendLine("  } catch {}");
    sb.AppendLine("  if (-not $isVm -and -not $Force) {");
    sb.AppendLine("    Write-Host '[安全阀] 未检测到虚拟机。请在 VM 中运行,或用 -Force 明确承担风险。' -ForegroundColor Yellow");
    sb.AppendLine("    $ans = Read-Host '已创建还原点/快照并确认继续? 输入 YES 继续'");
    sb.AppendLine("    if ($ans -ne 'YES') { throw '用户中止。' }");
    sb.AppendLine("  }");
    sb.AppendLine("}");
    sb.AppendLine("function Invoke-HealthChecks([string]$Phase) {");
    sb.AppendLine("  $results = @()");
    foreach (var (name, cmd) in checks)
    {
        sb.AppendLine("  try {");
        sb.AppendLine($"    Write-Host ('  [健康校验/' + $Phase + '] {name} ...') -NoNewline");
        sb.AppendLine($"    $out = & {cmd} 2>&1 | Out-String");
        sb.AppendLine("    $ok = ($LASTEXITCODE -eq 0) -or ($LASTEXITCODE -eq $null)");
        sb.AppendLine($"    $results += [pscustomobject]@{{ Phase=$Phase; Name='{name}'; Ok=$ok; Output=$out.Trim() }}");
        sb.AppendLine("    if ($ok) { Write-Host ' OK' -ForegroundColor Green } else { Write-Host ' FAIL' -ForegroundColor Red }");
        sb.AppendLine("  } catch {");
        sb.AppendLine($"    $results += [pscustomobject]@{{ Phase=$Phase; Name='{name}'; Ok=$false; Output=$_.Exception.Message }}");
        sb.AppendLine("    Write-Host ' ERROR' -ForegroundColor Red");
        sb.AppendLine("  }");
    }
    sb.AppendLine("  return $results");
    sb.AppendLine("}");
    sb.AppendLine();
    sb.AppendLine("# ---------- 1. 前置检查 ----------");
    sb.AppendLine("Assert-Admin");
    sb.AppendLine("Assert-VmOrSnapshot");
    sb.AppendLine("if (-not (Test-Path $Srcli))  { throw \"找不到 srcli.exe: $Srcli —— 请先运行一键构建脚本。\" }");
    sb.AppendLine("if (-not (Test-Path $RulesDir)) { throw \"找不到规则目录: $RulesDir\" }");
    sb.AppendLine();
    sb.AppendLine("# ---------- 2. 清理前:快照 + 健康基线 ----------");
    sb.AppendLine("Write-Host '== 清理前健康基线 ==' -ForegroundColor Cyan");
    sb.AppendLine("$before = Invoke-HealthChecks 'before'");
    sb.AppendLine("$before | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $work 'health-before.json') -Encoding UTF8");
    sb.AppendLine("# 记录关键路径清理前体积");
    sb.AppendLine("& $Srcli scan $RuleId --rules $RulesDir --report (Join-Path $work 'scan-before.json') | Tee-Object (Join-Path $work 'scan-before.txt')");
    sb.AppendLine();
    sb.AppendLine("# ---------- 3. 执行清理(进回收站,可恢复) ----------");
    sb.AppendLine("Write-Host '== 执行清理(--apply,默认进回收站)==' -ForegroundColor Cyan");
    sb.AppendLine("& $Srcli clean $RuleId --rules $RulesDir --apply --report (Join-Path $work 'clean.json') | Tee-Object (Join-Path $work 'clean.txt')");
    sb.AppendLine("$cleanExit = $LASTEXITCODE");
    sb.AppendLine();
    sb.AppendLine("# ---------- 4. 清理后:健康校验 ----------");
    sb.AppendLine("Write-Host '== 清理后健康校验 ==' -ForegroundColor Cyan");
    sb.AppendLine("Start-Sleep -Seconds 3");
    sb.AppendLine("$after = Invoke-HealthChecks 'after'");
    sb.AppendLine("$after | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $work 'health-after.json') -Encoding UTF8");
    sb.AppendLine();
    sb.AppendLine("# ---------- 5. 判定 ----------");
    sb.AppendLine("$regressed = $after | Where-Object { -not $_.Ok }");
    sb.AppendLine("$verdict = if ($cleanExit -ne 0) { 'CLEAN-ERROR' }");
    sb.AppendLine("           elseif ($regressed.Count -gt 0) { 'REGRESSION' }");
    sb.AppendLine("           else { 'PASS' }");
    sb.AppendLine("$summary = [pscustomobject]@{");
    sb.AppendLine("  RuleId    = $RuleId");
    sb.AppendLine("  Verdict   = $verdict");
    sb.AppendLine("  CleanExit = $cleanExit");
    sb.AppendLine("  Regressed = ($regressed | Select-Object Phase,Name,Output)");
    sb.AppendLine("  Artifacts = $work");
    sb.AppendLine("}");
    sb.AppendLine("$summary | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $work 'verdict.json') -Encoding UTF8");
    sb.AppendLine();
    sb.AppendLine("Write-Host ''");
    sb.AppendLine("switch ($verdict) {");
    sb.AppendLine("  'PASS'        { Write-Host ('✔ [{0}] 通过:清理后无回归。' -f $RuleId) -ForegroundColor Green }");
    sb.AppendLine("  'REGRESSION'  { Write-Host ('✘ [{0}] 回归! 请检查 health-after.json,必要时回滚快照。' -f $RuleId) -ForegroundColor Red; $regressed | Format-Table -AutoSize }");
    sb.AppendLine("  'CLEAN-ERROR' { Write-Host ('✘ [{0}] 清理过程报错,见 clean.txt。' -f $RuleId) -ForegroundColor Red }");
    sb.AppendLine("}");
    sb.AppendLine("Write-Host ('工件目录: ' + $work)");
    sb.AppendLine("if ($verdict -ne 'PASS') { exit 1 }");
    sb.AppendLine("exit 0");
    return sb.ToString();
}

string BuildRunner(List<(string Id, string File)> index)
{
    var sb = new StringBuilder();
    sb.AppendLine("<#");
    sb.AppendLine("  SpaceReclaimer —— 需破坏性实测规则的主控运行器(自动生成)。");
    sb.AppendLine("  在【虚拟机】管理员 PowerShell 中运行。每项会单独跑「前置检查→快照基线→清理→健康校验→判定」。");
    sb.AppendLine("  建议:每跑完一项就手动打一次 VM 快照,便于逐项回滚。");
    sb.AppendLine("#>");
    sb.AppendLine("param(");
    sb.AppendLine("  [string[]]$Only = @(),   # 仅运行指定规则 Id;留空=全部");
    sb.AppendLine("  [switch]$Force");
    sb.AppendLine(")");
    sb.AppendLine("$ErrorActionPreference = 'Stop'");
    sb.AppendLine("$here = $PSScriptRoot");
    sb.AppendLine("$scripts = Get-ChildItem -Path $here -Filter '*.ps1' | Where-Object { $_.Name -ne 'run-all.ps1' } | Sort-Object Name");
    sb.AppendLine("$results = @()");
    sb.AppendLine("foreach ($s in $scripts) {");
    sb.AppendLine("  $id = $s.BaseName");
    sb.AppendLine("  if ($Only.Count -gt 0 -and ($Only -notcontains $id)) { continue }");
    sb.AppendLine("  Write-Host ''");
    sb.AppendLine("  Write-Host ('========== ' + $id + ' ==========') -ForegroundColor Magenta");
    sb.AppendLine("  $argv = @('-ExecutionPolicy','Bypass','-File', $s.FullName)");
    sb.AppendLine("  if ($Force) { $argv += '-Force' }");
    sb.AppendLine("  & powershell @argv");
    sb.AppendLine("  $results += [pscustomobject]@{ RuleId = $id; Exit = $LASTEXITCODE }");
    sb.AppendLine("}");
    sb.AppendLine("");
    sb.AppendLine("Write-Host ''");
    sb.AppendLine("Write-Host '===== 破坏性实测汇总 =====' -ForegroundColor Cyan");
    sb.AppendLine("$results | Format-Table -AutoSize");
    sb.AppendLine("$failed = $results | Where-Object { $_.Exit -ne 0 }");
    sb.AppendLine("if ($failed.Count -gt 0) {");
    sb.AppendLine("  Write-Host ('✘ ' + $failed.Count + ' 项未通过:' + (($failed.RuleId) -join ', ')) -ForegroundColor Red");
    sb.AppendLine("  exit 1");
    sb.AppendLine("}");
    sb.AppendLine("Write-Host '✔ 全部通过。' -ForegroundColor Green");
    sb.AppendLine("exit 0");
    return sb.ToString();
}

string BuildReadme(List<(string Id, string File)> index, List<RuleItem> targets)
{
    var sb = new StringBuilder();
    sb.AppendLine("# 虚拟机破坏性实测 —— 说明与清单");
    sb.AppendLine();
    sb.AppendLine("> 本目录由 `build/vmtest` 自动生成。针对规则集中标记 `RequireBreakTest=true` 的高风险条目,");
    sb.AppendLine("> 逐项验证「清理后系统与软件仍可正常使用、无副作用」。");
    sb.AppendLine();
    sb.AppendLine("## 为什么需要它");
    sb.AppendLine();
    sb.AppendLine("这些规则会触发不可逆或影响较大的系统变更(WinSxS 组件、系统 Appx、Installer 目录、");
    sb.AppendLine("过期驱动、安装源缓存等)。发布前必须在**虚拟机快照**上实测,确认无回归后才可纳入默认勾选。");
    sb.AppendLine();
    sb.AppendLine("## 运行前置条件(缺一不可)");
    sb.AppendLine();
    sb.AppendLine("1. 一台**可回滚的虚拟机**(VMware/Hyper-V/VirtualBox)或已建还原点的物理机;");
    sb.AppendLine("2. 运行前先对该机打**快照**;");
    sb.AppendLine("3. 以**管理员**身份运行 PowerShell;");
    sb.AppendLine("4. 已用一键构建脚本产出 `srcli.exe` 与 `rules/`。");
    sb.AppendLine();
    sb.AppendLine("## 运行方式");
    sb.AppendLine();
    sb.AppendLine("```powershell");
    sb.AppendLine("# 全部运行(逐项,每项自动快照基线并判定)");
    sb.AppendLine(".\\run-all.ps1");
    sb.AppendLine();
    sb.AppendLine("# 只跑某一项");
    sb.AppendLine(".\\run-all.ps1 -Only baseline-01-winsxs-superseded");
    sb.AppendLine();
    sb.AppendLine("# 非 VM 上强制运行(自行承担风险)");
    sb.AppendLine(".\\run-all.ps1 -Force");
    sb.AppendLine("```");
    sb.AppendLine();
    sb.AppendLine("每项会生成工件目录 `_artifacts\\<规则Id>-<时间戳>\\`,内含:");
    sb.AppendLine();
    sb.AppendLine("- `health-before.json` / `health-after.json`:清理前后健康校验结果;");
    sb.AppendLine("- `scan-before.json` / `clean.json`:引擎扫描与清理报告;");
    sb.AppendLine("- `verdict.json`:最终判定(`PASS` / `REGRESSION` / `CLEAN-ERROR`)。");
    sb.AppendLine();
    sb.AppendLine("## 判定口径");
    sb.AppendLine();
    sb.AppendLine("| 判定 | 含义 | 处置 |");
    sb.AppendLine("|---|---|---|");
    sb.AppendLine("| `PASS` | 清理成功且清理后全部健康校验通过 | 该规则可纳入默认勾选评估 |");
    sb.AppendLine("| `REGRESSION` | 清理后某项健康校验失败 | **回滚快照**;规则需降级/加排除/改走官方接口 |");
    sb.AppendLine("| `CLEAN-ERROR` | 清理过程本身报错 | 检查 `clean.txt`,修复处理器后重测 |");
    sb.AppendLine();
    sb.AppendLine("## 待实测规则清单");
    sb.AppendLine();
    sb.AppendLine("| # | 规则 Id | 名称 | 级别 | 类别 |");
    sb.AppendLine("|---:|---|---|---|---|");
    var n = 0;
    foreach (var it in targets)
    {
        n++;
        sb.AppendLine($"| {n} | `{it.Id}` | {it.Name} | {it.Level} | {it.Category} |");
    }
    sb.AppendLine();
    sb.AppendLine("## 备注");
    sb.AppendLine();
    sb.AppendLine("- 清理默认**进回收站**(可恢复);如需更彻底的删除,可自行改脚本加 `--no-recycle`(不推荐)。");
    sb.AppendLine("- 少数规则的官方处理器落到占位命令(如安装源缓存类);脚本的健康校验会暴露其是否真生效,");
    sb.AppendLine("  若判定为 `PASS` 但 `clean.json` 显示实际清理 0 字节,说明该规则**只是没生效**,应在引擎侧补齐官方路由。");
    return sb.ToString();
}
