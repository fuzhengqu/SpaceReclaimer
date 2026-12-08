using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Runtime.CompilerServices;
using SpaceReclaimer.Rules;

namespace SpaceReclaimer.App.ViewModels;

/// <summary>
/// #10 分类导航节点（左侧两栏树的递归节点）。
/// 顶层：系统 / 应用；二级：用途子类（浏览器/影音/AI Agent…）。
/// 每个子类节点带三态勾选（#2「按类全选」）与安全色标（#10）。
/// </summary>
public sealed class NavNode : INotifyPropertyChanged
{
    private bool? _checkedState = false;
    private bool _expanded = true;
    private long _foundBytes;
    private bool _suppressChildSync;

    public event PropertyChangedEventHandler? PropertyChanged;

    private NavNode(string title, RuleCategory? category, RuleTopCategory? top)
    {
        Title = title;
        Category = category;
        Top = top;
        Rules = new ObservableCollection<RuleRow>();
        Children = new ObservableCollection<NavNode>();
        Rules.CollectionChanged += (_, e) =>
        {
            if (e.NewItems is not null)
                foreach (RuleRow r in e.NewItems) r.PropertyChanged += Rule_PropertyChanged;
            if (e.OldItems is not null)
                foreach (RuleRow r in e.OldItems) r.PropertyChanged -= Rule_PropertyChanged;
            Raise(nameof(Count));
            Raise(nameof(Header));
            SyncFromChildren();
        };
        Children.CollectionChanged += (_, __) =>
        {
            Raise(nameof(Count));
            Raise(nameof(Header));
            SyncFromChildren();
        };
    }

    public static NavNode CreateTop(RuleTopCategory top) =>
        new(CategoryInfo.TopName(top), null, top);

    public static NavNode CreateCategory(RuleCategory category) =>
        new(CategoryInfo.Name(category), category, null);

    public string Title { get; }

    /// <summary>二级子类节点拥有该值；顶层节点为 null。</summary>
    public RuleCategory? Category { get; }

    /// <summary>顶层节点拥有该值；二级节点为 null。</summary>
    public RuleTopCategory? Top { get; }

    /// <summary>是否为二级子类节点（顶层节点无勾选框/色标）。</summary>
    public Microsoft.UI.Xaml.Visibility HasCategory =>
        Category is not null ? Microsoft.UI.Xaml.Visibility.Visible : Microsoft.UI.Xaml.Visibility.Collapsed;

    /// <summary>#10 安全色标画刷（由 XAML 资源按 key 查找）。</summary>
    public Microsoft.UI.Xaml.Media.Brush LevelBrush =>
        (Microsoft.UI.Xaml.Media.Brush)Microsoft.UI.Xaml.Application.Current.Resources[LevelColorKey];

    public ObservableCollection<NavNode> Children { get; }
    public ObservableCollection<RuleRow> Rules { get; }

    public bool Expanded
    {
        get => _expanded;
        set { if (_expanded != value) { _expanded = value; Raise(); } }
    }

    /// <summary>#2 三态勾选：true 全选 / false 全不选 / null 部分。</summary>
    public bool? CheckedState
    {
        get => _checkedState;
        set
        {
            if (_checkedState == value) return;
            _checkedState = value;
            Raise();
            if (_suppressChildSync || value is null) return;
            _suppressChildSync = true;
            foreach (var r in AllRules()) r.Checked = value.Value;
            foreach (var c in Children) c.SetCheckedSilently(value.Value);
            _suppressChildSync = false;
            Raise(nameof(CheckedCountDisplay));
        }
    }

    /// <summary>从子规则的实际勾选状态刷新三态（不向下传播）。</summary>
    public void RefreshCheckedFromRules()
    {
        var all = AllRules().ToList();
        bool? state = all.Count == 0
            ? false
            : all.All(r => r.Checked) ? true
            : all.All(r => !r.Checked) ? false
            : null;
        if (_checkedState == state) return;
        _checkedState = state;
        Raise(nameof(CheckedState));
        Raise(nameof(CheckedCountDisplay));
    }

    internal void SetCheckedSilently(bool value)
    {
        _checkedState = value;
        Raise(nameof(CheckedState));
        Raise(nameof(CheckedCountDisplay));
    }

    public IEnumerable<RuleRow> AllRules()
    {
        foreach (var r in Rules) yield return r;
        foreach (var c in Children)
            foreach (var r in c.AllRules()) yield return r;
    }

    public int Count => AllRules().Count();

    public string Header => Category is not null ? $"{Title}（{Count}）" : Title;

    public int CheckedCount => AllRules().Count(r => r.Checked);
    public string CheckedCountDisplay => CheckedCount > 0 && Count > 0 ? $"已选 {CheckedCount}" : string.Empty;

    public long FoundBytes
    {
        get => _foundBytes;
        set { if (_foundBytes != value) { _foundBytes = value; Raise(); Raise(nameof(SizeDisplay)); } }
    }

    public string SizeDisplay => FoundBytes <= 0 ? string.Empty : RuleRow.FormatBytes(FoundBytes);

    /// <summary>#10 安全色标：取该类中最低安全等级（最保守者）对应颜色。</summary>
    public string LevelColorKey
    {
        get
        {
            var rules = AllRules().ToList();
            if (rules.Count == 0) return "LevelColorL1";
            var level = rules.Max(r => (int)r.Level); // 数字越大越危险
            return "LevelColorL" + level;
        }
    }

    /// <summary>#8 图标字形（Segoe Fluent Icons / MDL2）。</summary>
    public string Glyph => Category is { } c ? GlyphFor(c) : Top switch
    {
        RuleTopCategory.System => "\uE770",       // 系统：设置
        RuleTopCategory.Application => "\uE71D",  // 应用：全部应用
        _ => "\uE8B7",
    };

    private static string GlyphFor(RuleCategory c) => c switch
    {
        RuleCategory.Obsolete => "\uE74D",                             // 删除
        RuleCategory.System => "\uE770",                              // 设置
        RuleCategory.OldVersionBackup => "\uE7B8",                    // 回退/旧版
        RuleCategory.Win11 => "\uE7F4",                              // Windows
        RuleCategory.DriverCache => "\uE964",                        // 驱动
        RuleCategory.ChatOffice => "\uE8BD",                         // 聊天
        RuleCategory.AiAgent => "\uE99A",                           // 智能
        RuleCategory.DevTools => "\uE943",                          // 代码
        RuleCategory.Browser => "\uE774",                           // 地球
        RuleCategory.OfficeCollab => "\uE8A5",                      // 文档
        RuleCategory.Media => "\uE8B2",                             // 影音
        RuleCategory.Security => "\uE72E",                          // 防护盾
        RuleCategory.ThirdParty => "\uE8B7",                        // 应用
        _ => "\uE8B7",
    };

    private void Rule_PropertyChanged(object? s, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(RuleRow.Checked)) SyncFromChildren();
    }

    private void SyncFromChildren()
    {
        if (_suppressChildSync) return;
        RefreshCheckedFromRules();
        FoundBytes = AllRules().Sum(r => r.FoundBytes);
    }

    private void Raise([CallerMemberName] string? name = null)
        => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}

/// <summary>#10 顶部等级筛选下拉项（Level=null 表示全部等级）。</summary>
public sealed class LevelFilterOption
{
    public LevelFilterOption(CleanLevel? level, string display)
    {
        Level = level;
        Display = display;
    }

    public CleanLevel? Level { get; }
    public string Display { get; }

    public override string ToString() => Display;
}
