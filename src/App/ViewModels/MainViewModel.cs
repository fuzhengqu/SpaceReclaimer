using System.Collections.ObjectModel;
using SpaceReclaimer.Engine;
using SpaceReclaimer.Rules;

namespace SpaceReclaimer.App.ViewModels;

/// <summary>
/// 主视图模型：加载规则、组织级别树、驱动只读扫描与清理。
/// 红线：默认只勾选中低风险（L0/L1），L2/L3 默认不勾；清理默认进回收站。
/// </summary>
public sealed class MainViewModel : ObservableObject
{
    private readonly RuleSetLoader _loader = new();
    private SessionResult? _lastSession;
    private CancellationTokenSource? _cts;
    private string _rulesDirectory = string.Empty;

    private RuleRow? _selectedRule;
    private bool _currentUserOnly;
    private bool _isBusy;
    private double _progressValue;
    private string _statusText = "就绪";
    private long _totalFoundBytes;
    private LanguageOption? _selectedLanguage;

    public MainViewModel()
    {
        Levels = new ObservableCollection<LevelNode>
        {
            new(CleanLevel.Safe),
            new(CleanLevel.Recommended),
            new(CleanLevel.Careful),
            new(CleanLevel.Risky),
        };
        foreach (var lv in Levels) lv.Rules.CollectionChanged += (_, __) => RecomputeTotal();

        LevelFilters = new ObservableCollection<LevelFilterOption>
        {
            new(null, "全部等级"),
            new(CleanLevel.Safe, "L0 · 安全"),
            new(CleanLevel.Recommended, "L1 · 建议"),
            new(CleanLevel.Careful, "L2 · 谨慎"),
            new(CleanLevel.Risky, "L3 · 高风险"),
        };
        _selectedLevelFilter = LevelFilters[0];
    }

    public ObservableCollection<LevelNode> Levels { get; }

    /// <summary>#10 左侧两栏分类树（系统 / 应用 → 用途子类）。</summary>
    public ObservableCollection<NavNode> NavTree { get; } = new();

    /// <summary>#10 顶部「等级筛选」下拉项。</summary>
    public ObservableCollection<LevelFilterOption> LevelFilters { get; }

    private LevelFilterOption _selectedLevelFilter;
    public LevelFilterOption SelectedLevelFilter
    {
        get => _selectedLevelFilter;
        set { if (Set(ref _selectedLevelFilter, value)) RebuildVisibleRules(); }
    }

    private NavNode? _selectedCategory;
    /// <summary>左侧树当前选中的分类节点（null = 全部）。</summary>
    public NavNode? SelectedCategory
    {
        get => _selectedCategory;
        set { if (Set(ref _selectedCategory, value)) RebuildVisibleRules(); }
    }

    /// <summary>中间列表当前显示的规则（受分类 + 等级筛选约束）。</summary>
    public ObservableCollection<RuleRow> VisibleRules { get; } = new();

    /// <summary>#7 扫描后总览：可清理总字节 / 命中条目总数 / 状态。</summary>
    public int TotalFoundItems { get; private set; }
    public string ScanSummary => TotalFoundBytes <= 0
        ? "尚未扫描"
        : $"可清理 {RuleRow.FormatBytes(TotalFoundBytes)} · {TotalFoundItems} 项";

    /// <summary>可选语言（来自 Languages\ 目录；始终包含简体中文）。</summary>
    public ObservableCollection<LanguageOption> Languages { get; } = new();

    /// <summary>当前所选语言；变更时对已加载规则重新应用覆盖。</summary>
    public LanguageOption? SelectedLanguage
    {
        get => _selectedLanguage;
        set
        {
            if (Set(ref _selectedLanguage, value) && value is not null)
            {
                Localization.CurrentCode = value.Code;
                if (_loader.Items.Count > 0) ReloadFromLoader();
            }
        }
    }

    public ObservableCollection<string> StartupMessages { get; } = new();

    public RuleRow? SelectedRule
    {
        get => _selectedRule;
        set => Set(ref _selectedRule, value);
    }

    /// <summary>Q11=C：默认为整机清理；开启后仅清理当前用户。</summary>
    public bool CurrentUserOnly
    {
        get => _currentUserOnly;
        set => Set(ref _currentUserOnly, value);
    }

    public bool IsBusy
    {
        get => _isBusy;
        private set
        {
            if (Set(ref _isBusy, value))
            {
                OnPropertyChanged(nameof(CanScan));
                OnPropertyChanged(nameof(CanClean));
            }
        }
    }

    public bool CanScan => !IsBusy;
    public bool CanClean => !IsBusy;

    public double ProgressValue
    {
        get => _progressValue;
        set => Set(ref _progressValue, value);
    }

    public string StatusText
    {
        get => _statusText;
        set => Set(ref _statusText, value);
    }

    public long TotalFoundBytes
    {
        get => _totalFoundBytes;
        set
        {
            if (Set(ref _totalFoundBytes, value)) OnPropertyChanged(nameof(TotalFoundDisplay));
        }
    }

    public string TotalFoundDisplay => RuleRow.FormatBytes(TotalFoundBytes);

    public int CheckedCount => AllRows().Count(r => r.Checked);
    public long CheckedBytes => AllRows().Where(r => r.Checked).Sum(r => r.FoundBytes);

    /// <summary>加载 rules\ 目录下的所有片段，填充级别树。</summary>
    public void LoadRules(string rulesDirectory)
    {
        _rulesDirectory = rulesDirectory;
        StartupMessages.Clear();

        // 优先加载 Languages\ 覆盖表（与 rules\ 同级）。
        var languagesDir = Path.Combine(Path.GetDirectoryName(rulesDirectory.TrimEnd('\\', '/')) ?? rulesDirectory, "Languages");
        if (!Directory.Exists(languagesDir))
            languagesDir = Path.Combine(rulesDirectory, "Languages");
        Localization.LoadDirectory(languagesDir);
        BuildLanguageOptions();

        var result = _loader.LoadDirectory(rulesDirectory);
        foreach (var issue in result.Issues)
            StartupMessages.Add($"[{issue.Severity}] {issue.RuleId}: {issue.Message}");

        ReloadFromLoader();
        StatusText = $"已加载 {_loader.Items.Count} 条规则" +
                     (result.HasErrors ? $"（{result.Issues.Count(i => i.Severity == IssueSeverity.Error)} 个错误）" : string.Empty);
    }

    /// <summary>把（已本地化）加载结果填充到级别树。</summary>
    private void ReloadFromLoader()
    {
        foreach (var lv in Levels) lv.Rules.Clear();

        // 应用当前语言覆盖（就地修改 Name/Description/Warning/Group）。
        Localization.Apply(_loader.Items);

        var byLevel = _loader.Items.GroupBy(i => i.Level);
        foreach (var grp in byLevel)
        {
            var node = Levels.FirstOrDefault(l => l.Level == grp.Key);
            if (node is null) continue;
            foreach (var item in grp.OrderBy(i => i.Category).ThenBy(i => i.Name))
                node.Rules.Add(new RuleRow(item));
        }

        BuildNavTree();
        RecomputeTotal();
    }

    /// <summary>#10 构建「系统 / 应用 → 用途子类」两栏分类树。</summary>
    private void BuildNavTree()
    {
        NavTree.Clear();

        // 按顶层 + 子类分组，保持 CategoryInfo 的稳定顺序。
        var rules = AllRows().ToList();
        foreach (var top in new[] { RuleTopCategory.System, RuleTopCategory.Application })
        {
            var topNode = NavNode.CreateTop(top);
            var cats = rules
                .Where(r => CategoryInfo.Top(r.Category) == top)
                .GroupBy(r => r.Category)
                .OrderBy(g => (int)g.Key);

            foreach (var g in cats)
            {
                var catNode = NavNode.CreateCategory(g.Key);
                foreach (var row in g.OrderBy(r => (int)r.Level).ThenBy(r => r.Name))
                    catNode.Rules.Add(row);
                catNode.RefreshCheckedFromRules();
                topNode.Children.Add(catNode);
            }

            if (topNode.Children.Count > 0)
            {
                topNode.Expanded = top == RuleTopCategory.System ? false : true;
                NavTree.Add(topNode);
            }
        }

        _selectedCategory = null;
        OnPropertyChanged(nameof(SelectedCategory));
        RebuildVisibleRules();
    }

    /// <summary>按「选中分类 + 等级筛选」重建中间列表。</summary>
    private void RebuildVisibleRules()
    {
        IEnumerable<RuleRow> src = SelectedCategory is { } cat
            ? cat.AllRules()
            : AllRows();
        if (SelectedLevelFilter?.Level is { } lv)
            src = src.Where(r => r.Level == lv);
        src = src.OrderBy(r => CategoryInfo.Top(r.Category))
                 .ThenBy(r => (int)r.Category)
                 .ThenBy(r => (int)r.Level)
                 .ThenBy(r => r.Name);

        VisibleRules.Clear();
        foreach (var r in src) VisibleRules.Add(r);
    }

    /// <summary>刷新所有分类节点的三态与体积（扫描后 / 勾选变更后调用）。</summary>
    public void RefreshNavStates()
    {
        foreach (var top in NavTree)
            foreach (var cat in top.Children)
                cat.RefreshCheckedFromRules();
    }

    /// <summary>枚举可用语言（zh-Hans 恒可用），并按系统语言预选。</summary>
    private void BuildLanguageOptions()
    {
        Languages.Clear();

        // 简体中文为内置原文，永远可选。
        Languages.Add(new LanguageOption("zh-Hans", "简体中文"));

        foreach (var code in Localization.Languages.Keys
                     .Where(c => !string.Equals(c, "zh-Hans", StringComparison.OrdinalIgnoreCase))
                     .OrderBy(c => c, StringComparer.OrdinalIgnoreCase))
        {
            var display = Localization.Languages[code].DisplayName;
            Languages.Add(new LanguageOption(code, string.IsNullOrWhiteSpace(display) ? code : display));
        }

        // 预选：系统语言精确匹配 -> 主语言匹配 -> zh-Hans。
        var sys = System.Globalization.CultureInfo.CurrentUICulture.Name;
        var pick = Languages.FirstOrDefault(l => string.Equals(l.Code, sys, StringComparison.OrdinalIgnoreCase))
                   ?? Languages.FirstOrDefault(l => string.Equals(l.Code, System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName, StringComparison.OrdinalIgnoreCase))
                   ?? Languages[0];

        _selectedLanguage = pick;
        Localization.CurrentCode = pick.Code;
        OnPropertyChanged(nameof(SelectedLanguage));
    }

    private IEnumerable<RuleRow> AllRows() => Levels.SelectMany(l => l.Rules);

    private void RecomputeTotal() => OnPropertyChanged(nameof(CheckedCount));

    /// <summary>只读扫描：不删除任何东西。</summary>
    public async Task ScanAsync(string rulesDirectory)
    {
        if (IsBusy) return;
        IsBusy = true;
        ProgressValue = 0;
        StatusText = "正在扫描…";
        _cts = new CancellationTokenSource();

        var items = AllRows().Select(r => r.Item).ToList();
        var scope = CurrentUserOnly ? ScanScope.CurrentUser : ScanScope.Machine;
        var progress = new Progress<ProgressReport>(p =>
        {
            ProgressValue = p.TotalRules == 0 ? 0 : p.CompletedRules * 100.0 / p.TotalRules;
            StatusText = $"扫描中：{p.CurrentRule}";
        });

        try
        {
            var orchestrator = new CleanOrchestrator(scope);
            var session = await Task.Run(() => orchestrator.Scan(items, progress, _cts.Token));
            _lastSession = session;

            var byId = session.Rules.ToDictionary(r => r.RuleId, r => r);
            long total = 0;
            foreach (var row in AllRows())
            {
                if (byId.TryGetValue(row.Id, out var rr))
                {
                    row.FoundBytes = rr.FoundBytes;
                    row.FoundItems = rr.FoundItems;
                    row.Status = rr.FoundBytes > 0 ? "可清理" : "无内容";
                    total += rr.FoundBytes;
                }
                else
                {
                    row.FoundBytes = 0;
                    row.FoundItems = 0;
                    row.Status = "不适用";
                }
            }
            foreach (var lv in Levels)
                lv.FoundBytes = lv.Rules.Sum(r => r.FoundBytes);

            TotalFoundBytes = total;
            TotalFoundItems = AllRows().Sum(r => r.FoundItems);
            RefreshNavStates();
            OnPropertyChanged(nameof(ScanSummary));
            ProgressValue = 100;
            StatusText = $"扫描完成：共发现 {RuleRow.FormatBytes(total)} · {TotalFoundItems} 项";
        }
        catch (OperationCanceledException)
        {
            StatusText = "扫描已取消";
        }
        catch (Exception ex)
        {
            StatusText = "扫描失败：" + ex.Message;
        }
        finally
        {
            IsBusy = false;
        }
    }

    /// <summary>清理：勾选项进回收站；官方动作经官方 CLI 执行。</summary>
    public async Task CleanAsync(string rulesDirectory)
    {
        if (IsBusy) return;

        var checkedRows = AllRows().Where(r => r.Checked).ToList();
        if (checkedRows.Count == 0)
        {
            StatusText = "没有勾选任何规则";
            return;
        }

        IsBusy = true;
        ProgressValue = 0;
        StatusText = "正在清理…";
        _cts = new CancellationTokenSource();

        var items = checkedRows.Select(r => r.Item).ToList();
        var scope = CurrentUserOnly ? ScanScope.CurrentUser : ScanScope.Machine;
        var progress = new Progress<ProgressReport>(p =>
        {
            ProgressValue = p.TotalRules == 0 ? 0 : p.CompletedRules * 100.0 / p.TotalRules;
            StatusText = $"清理中：{p.CurrentRule}";
        });

        try
        {
            var orchestrator = new CleanOrchestrator(scope);
            var session = await Task.Run(() => orchestrator.Clean(items, progress, _cts.Token));
            _lastSession = session;

            var byId = session.Rules.ToDictionary(r => r.RuleId, r => r);
            foreach (var row in checkedRows)
            {
                if (byId.TryGetValue(row.Id, out var rr))
                {
                    row.Status = rr.Succeeded
                        ? $"已清理 {RuleRow.FormatBytes(rr.CleanedBytes)}"
                        : $"部分失败：{rr.Error}";
                    row.FoundBytes = 0;
                }
            }
            ProgressValue = 100;
            StatusText = $"清理完成：共清理 {RuleRow.FormatBytes(session.TotalCleanedBytes)}，文件已进回收站";
        }
        catch (OperationCanceledException)
        {
            StatusText = "清理已取消";
        }
        catch (Exception ex)
        {
            StatusText = "清理失败：" + ex.Message;
        }
        finally
        {
            IsBusy = false;
        }
    }

    public void Cancel()
    {
        _cts?.Cancel();
    }

    public string BuildSessionReport()
    {
        if (_lastSession is null) return "（尚无扫描/清理记录）";
        return SessionReporter.ToMarkdown(_lastSession);
    }
}
