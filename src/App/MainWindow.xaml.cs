using System.Diagnostics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using SpaceReclaimer.App.ViewModels;
using SpaceReclaimer.Rules;

namespace SpaceReclaimer.App;

/// <summary>
/// 主窗口：单页三栏（左分类导航 / 中清理项列表 / 右详情 + 底部进度）。
/// #4/#9 三栏尺寸均可拖拽；#5 打开所在路径；#7 扫描总览；#11 Mica 背景。
/// </summary>
public sealed partial class MainWindow : Window
{
    private readonly MainViewModel _vm = new();
    private string _rulesDirectory = string.Empty;

    public MainWindow()
    {
        InitializeComponent();

        // #11 Windows 11 设计规范：Mica 背景 + 沉浸式标题栏。
        TryEnableMica();

        _rulesDirectory = ResolveRulesDirectory();
        _vm.LoadRules(_rulesDirectory);

        CategoryTree.ItemsSource = _vm.NavTree;
        RuleList.ItemsSource = _vm.VisibleRules;

        // #10 顶部等级筛选下拉。
        LevelFilterCombo.ItemsSource = _vm.LevelFilters;
        LevelFilterCombo.DisplayMemberPath = nameof(LevelFilterOption.Display);
        LevelFilterCombo.SelectedItem = _vm.SelectedLevelFilter;

        // 语言下拉：填充并预选（本地化在 LoadRules 中已加载）。
        LanguageCombo.ItemsSource = _vm.Languages;
        LanguageCombo.DisplayMemberPath = nameof(LanguageOption.Display);
        LanguageCombo.SelectedItem = _vm.SelectedLanguage;
        ApplyUiText();

        _vm.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(MainViewModel.StatusText))
                StatusLabel.Text = _vm.StatusText;
            if (e.PropertyName == nameof(MainViewModel.ProgressValue))
                Progress.Value = _vm.ProgressValue;
            if (e.PropertyName is nameof(MainViewModel.CheckedCount) or nameof(MainViewModel.CheckedBytes))
                UpdateSelectedSummary();
            if (e.PropertyName is nameof(MainViewModel.IsBusy))
                UpdateBusyState();
            if (e.PropertyName is nameof(MainViewModel.ScanSummary))
                OverviewLabel.Text = _vm.ScanSummary;
        };

        UpdateSelectedSummary();
        OverviewLabel.Text = _vm.ScanSummary;
        StatusLabel.Text = _vm.StatusText;

        if (_vm.StartupMessages.Count > 0)
            _ = ShowRuleIssuesAsync(_vm.StartupMessages);
    }

    /// <summary>#11 尝试启用 Mica 背景（系统不支持时静默回退）。</summary>
    private void TryEnableMica()
    {
        try
        {
            ExtendsContentIntoTitleBar = true;
            SystemBackdrop = new MicaBackdrop();
        }
        catch
        {
            // 旧版系统或远程桌面等场景：忽略，保留默认背景。
        }
    }

    /// <summary>定位 rules\ 目录：优先程序目录下 rules\，回退到源码树相对路径。</summary>
    private static string ResolveRulesDirectory()
    {
        var baseDir = AppContext.BaseDirectory;
        var candidate = Path.Combine(baseDir, "rules");
        if (Directory.Exists(candidate)) return candidate;

        // 开发期回退：从 bin 目录向上找 rules\
        var dir = new DirectoryInfo(baseDir);
        while (dir is not null)
        {
            var r = Path.Combine(dir.FullName, "rules");
            if (Directory.Exists(r) && Directory.GetFiles(r, "*.rules.xml").Length > 0)
                return r;
            dir = dir.Parent;
        }
        return candidate;
    }

    private void UpdateSelectedSummary()
    {
        SelectedSummaryLabel.Text = $"已选 {_vm.CheckedCount} 项 · 预计可清理 {RuleRow.FormatBytes(_vm.CheckedBytes)}";
    }

    private void UpdateBusyState()
    {
        ScanButton.IsEnabled = _vm.CanScan;
        CleanButton.IsEnabled = _vm.CanClean;
        CancelButton.IsEnabled = _vm.IsBusy;
        ScopeToggle.IsEnabled = !_vm.IsBusy;
    }

    private void ScopeToggle_Toggled(object sender, RoutedEventArgs e)
        => _vm.CurrentUserOnly = ScopeToggle.IsOn;

    // ---------- #10 分类树 / 等级筛选 ----------

    private void LevelFilterCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (LevelFilterCombo.SelectedItem is not LevelFilterOption opt) return;
        _vm.SelectedLevelFilter = opt;
        RefreshListHeaders();
    }

    private void CategoryTree_SelectionChanged(object sender, TreeViewSelectionChangedEventArgs e)
    {
        var node = CategoryTree.SelectedItem as NavNode;
        _vm.SelectedCategory = node;
        RefreshListHeaders();
    }

    private void CategoryTree_ItemInvoked(TreeView sender, TreeViewItemInvokedEventArgs args)
    {
        if (args.InvokedItem is NavNode node)
            _vm.SelectedCategory = node;
        RefreshListHeaders();
    }

    private void ShowAll_Click(object sender, RoutedEventArgs e)
    {
        CategoryTree.SelectedItem = null;
        _vm.SelectedCategory = null;
        RefreshListHeaders();
    }

    private void RefreshListHeaders()
    {
        var cat = _vm.SelectedCategory;
        var filter = _vm.SelectedLevelFilter?.Level;
        var scope = cat is null ? "全部" : cat.Title;
        var lvTxt = filter is null ? "全部等级" : LevelFilterOptionText(filter.Value);
        ListHeader.Text = $"清理项 · {scope} · {lvTxt}（{_vm.VisibleRules.Count}）";
    }

    private static string LevelFilterOptionText(CleanLevel level) => level switch
    {
        CleanLevel.Safe => "L0 · 安全",
        CleanLevel.Recommended => "L1 · 建议",
        CleanLevel.Careful => "L2 · 谨慎",
        CleanLevel.Risky => "L3 · 高风险",
        _ => "全部等级",
    };

    /// <summary>语言切换：更新 VM 覆盖并刷新界面文案 + 规则列表。</summary>
    private void LanguageCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (LanguageCombo.SelectedItem is not LanguageOption opt) return;
        _vm.SelectedLanguage = opt;
        ApplyUiText();

        // 语言切换会就地改写规则文本，需重建列表/详情以刷新绑定。
        RefreshListHeaders();
        if (_vm.SelectedRule is not null) ShowDetail(_vm.SelectedRule);
        UpdateSelectedSummary();
    }

    /// <summary>把当前语言的界面固定文案应用到各控件。</summary>
    private void ApplyUiText()
    {
        static string S(string key, string fallback) => SpaceReclaimer.Rules.Localization.Ui(key, fallback);

        Title = S("App.Subtitle", "SpaceReclaimer — Windows 空间回收大师");
        ScanButton.Content = S("Btn.Scan", "扫描");
        CleanButton.Content = S("Btn.Clean", "清理");
        CancelButton.Content = S("Btn.Cancel", "取消");

        ScopeToggle.OffContent = S("Scope.All", "整机");
        ScopeToggle.OnContent = S("Scope.CurrentUser", "仅当前用户");
    }

    // ---------- 详情 / 打开路径 ----------

    private void RuleList_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (RuleList.SelectedItem is RuleRow row)
            ShowDetail(row);
    }

    private void ShowDetail(RuleRow row)
    {
        _vm.SelectedRule = row;
        DetailPlaceholder.Visibility = Visibility.Collapsed;
        DetailContent.Visibility = Visibility.Visible;

        DetailName.Text = row.Name;
        DetailLevel.Text = row.LevelDisplay;
        DetailGroup.Text = row.Group;
        DetailDesc.Text = row.Description;
        DetailPaths.Text = row.PathsText;

        if (string.IsNullOrWhiteSpace(row.Warning))
        {
            DetailWarningBox.Visibility = Visibility.Collapsed;
        }
        else
        {
            DetailWarningBox.Visibility = Visibility.Visible;
            DetailWarning.Text = row.Warning;
        }

        DetailBreakTestBox.Visibility = row.RequireBreakTest ? Visibility.Visible : Visibility.Collapsed;

        // #5 打开所在路径：仅当规则含文件系统路径且解析后目录存在。
        OpenPathButton.Visibility = ResolveFirstExistingDirectory(row) is null
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void OpenPath_Click(object sender, RoutedEventArgs e)
    {
        if (_vm.SelectedRule is not { } row) return;
        var dir = ResolveFirstExistingDirectory(row);
        if (dir is null)
        {
            StatusLabel.Text = "该项没有可定位的本地目录";
            return;
        }

        try
        {
            Process.Start(new ProcessStartInfo
            {
                FileName = "explorer.exe",
                Arguments = $"\"{dir}\"",
                UseShellExecute = true,
            });
        }
        catch (Exception ex)
        {
            StatusLabel.Text = "无法打开路径：" + ex.Message;
        }
    }

    /// <summary>#5 从规则路径中解析出第一个存在的目录（向上回溯到最近存在的祖先）。</summary>
    private static string? ResolveFirstExistingDirectory(RuleRow row)
    {
        foreach (var p in row.Item.Paths)
        {
            if (string.IsNullOrWhiteSpace(p.RootPath)) continue;
            string expanded;
            try { expanded = Environment.ExpandEnvironmentVariables(p.RootPath); }
            catch { continue; }
            if (expanded.IndexOfAny(new[] { '%', '*' }) >= 0) continue;

            var path = expanded;
            if (File.Exists(path)) path = Path.GetDirectoryName(path) ?? path;

            var dir = new DirectoryInfo(path);
            while (dir is not null && !dir.Exists) dir = dir.Parent;
            if (dir is not null && dir.Exists) return dir.FullName;
        }
        return null;
    }

    // ---------- 勾选 ----------

    private void SelectAll_Click(object sender, RoutedEventArgs e)
    {
        // #2：优先对左侧选中的分类整类全选；否则勾选当前可见列表。
        if (_vm.SelectedCategory is { } cat)
        {
            cat.CheckedState = true;
        }
        else
        {
            foreach (var r in _vm.VisibleRules) r.Checked = true;
        }
        _vm.RefreshNavStates();
        UpdateSelectedSummary();
    }

    private void SelectNone_Click(object sender, RoutedEventArgs e)
    {
        if (_vm.SelectedCategory is { } cat)
            cat.CheckedState = false;
        else
            foreach (var r in _vm.VisibleRules) r.Checked = false;
        _vm.RefreshNavStates();
        UpdateSelectedSummary();
    }

    // ---------- #4 / #9 三栏拖拽 ----------

    private void LeftSplitter_DragDelta(object sender, DragDeltaEventArgs e)
    {
        var newWidth = LeftColumn.ActualWidth + e.HorizontalChange;
        newWidth = Math.Max(LeftColumn.MinWidth, Math.Min(newWidth, RootGrid.ActualWidth - 480));
        LeftColumn.Width = new GridLength(newWidth);
    }

    private void RightSplitter_DragDelta(object sender, DragDeltaEventArgs e)
    {
        var newWidth = RightColumn.ActualWidth - e.HorizontalChange;
        newWidth = Math.Max(RightColumn.MinWidth, Math.Min(newWidth, RootGrid.ActualWidth - 480));
        RightColumn.Width = new GridLength(newWidth);
    }

    // ---------- 扫描 / 清理 ----------

    private async void Scan_Click(object sender, RoutedEventArgs e)
    {
        await _vm.ScanAsync(_rulesDirectory);
        RefreshListHeaders();
        UpdateSelectedSummary();
        OverviewLabel.Text = _vm.ScanSummary;
    }

    private async void Clean_Click(object sender, RoutedEventArgs e)
    {
        var checkedRows = _vm.Levels.SelectMany(l => l.Rules).Where(r => r.Checked).ToList();
        var l3 = checkedRows.Where(r => r.Level == Rules.CleanLevel.Risky).ToList();

        var summary = $"即将清理 {checkedRows.Count} 项，预计释放 {RuleRow.FormatBytes(_vm.CheckedBytes)}。\n\n" +
                      "· 所有删除的文件将进入回收站（可恢复）。\n" +
                      "· 聊天记录、接收文件、办公文档、AI 模型与作品均不在清理范围内。";
        if (l3.Count > 0)
            summary += $"\n\n⚠ 你勾选了 {l3.Count} 项 L3 高风险规则，删除后可能不可逆，请确认已了解风险。";

        var dialog = new ContentDialog
        {
            Title = "确认清理",
            Content = new TextBlock { Text = summary, TextWrapping = TextWrapping.Wrap },
            PrimaryButtonText = "开始清理",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close,
            XamlRoot = RootGrid.XamlRoot,
        };

        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;

        await _vm.CleanAsync(_rulesDirectory);
        _vm.RefreshNavStates();
        UpdateSelectedSummary();
        OverviewLabel.Text = _vm.ScanSummary;
    }

    private void Cancel_Click(object sender, RoutedEventArgs e) => _vm.Cancel();

    private async void ExportReport_Click(object sender, RoutedEventArgs e)
    {
        var report = _vm.BuildSessionReport();
        var dialog = new ContentDialog
        {
            Title = "清理报告（可复制）",
            Content = new ScrollViewer
            {
                MaxHeight = 420,
                Content = new TextBlock { Text = report, TextWrapping = TextWrapping.Wrap, FontFamily = new FontFamily("Consolas, monospace"), FontSize = 11 },
            },
            CloseButtonText = "关闭",
            XamlRoot = RootGrid.XamlRoot,
        };
        await dialog.ShowAsync();
    }

    private async Task ShowRuleIssuesAsync(IEnumerable<string> messages)
    {
        var text = string.Join("\n", messages.Take(40));
        var dialog = new ContentDialog
        {
            Title = "规则校验提示",
            Content = new ScrollViewer
            {
                MaxHeight = 360,
                Content = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, FontSize = 12 },
            },
            CloseButtonText = "知道了",
            XamlRoot = RootGrid.XamlRoot,
        };
        await dialog.ShowAsync();
    }
}
