using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Runtime.CompilerServices;
using SpaceReclaimer.Rules;

namespace SpaceReclaimer.App.ViewModels;

/// <summary>可绑定的基类（轻量 INotifyPropertyChanged）。</summary>
public abstract class ObservableObject : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    protected void OnPropertyChanged([CallerMemberName] string? name = null)
        => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));

    protected bool Set<T>(ref T field, T value, [CallerMemberName] string? name = null)
    {
        if (EqualityComparer<T>.Default.Equals(field, value)) return false;
        field = value;
        OnPropertyChanged(name);
        return true;
    }
}

/// <summary>单条规则的界面行模型。</summary>
public sealed class RuleRow : ObservableObject
{
    private bool _checked;
    private long _foundBytes;
    private int _foundItems;
    private string _status = "未扫描";

    public RuleRow(RuleItem item)
    {
        Item = item;
        _checked = item.DefaultChecked;
    }

    public RuleItem Item { get; }

    public string Id => Item.Id;
    public string Name => Item.Name;
    public CleanLevel Level => Item.Level;
    public RuleCategory Category => Item.Category;
    public string Group => string.IsNullOrWhiteSpace(Item.Group) ? CategoryDisplay(Item.Category) : Item.Group!;
    public string Description => Item.Description;
    public string? Warning => Item.Warning;
    public bool RequireBreakTest => Item.RequireBreakTest;

    public string LevelDisplay => Level switch
    {
        CleanLevel.Safe => "L0 安全",
        CleanLevel.Recommended => "L1 建议",
        CleanLevel.Careful => "L2 谨慎",
        CleanLevel.Risky => "L3 高风险",
        _ => "未知",
    };

    public bool Checked
    {
        get => _checked;
        set => Set(ref _checked, value);
    }

    public long FoundBytes
    {
        get => _foundBytes;
        set
        {
            if (Set(ref _foundBytes, value)) OnPropertyChanged(nameof(FoundBytesDisplay));
        }
    }

    public int FoundItems
    {
        get => _foundItems;
        set => Set(ref _foundItems, value);
    }

    public string Status
    {
        get => _status;
        set => Set(ref _status, value);
    }

    public string FoundBytesDisplay => FoundBytes <= 0 ? "—" : FormatBytes(FoundBytes);

    /// <summary>#7 扫描后条目数（未扫描或为 0 时显示 —）。</summary>
    public string FoundItemsDisplay => FoundItems <= 0 ? "—" : $"{FoundItems} 项";

    /// <summary>#8 该类别对应的图标字形（Segoe Fluent Icons）。</summary>
    public string Glyph => CategoryGlyph(Item.Category);

    /// <summary>#8 关键软件的内嵌官方图标 Unicode 字形（无内嵌图标时回退到类别字形）。</summary>
    public string IconGlyph => AppIconGlyph(Id) ?? CategoryGlyph(Item.Category);

    public static string CategoryGlyph(RuleCategory c) => c switch
    {
        RuleCategory.Obsolete => "\uE74D",
        RuleCategory.System => "\uE770",
        RuleCategory.OldVersionBackup => "\uE7B8",
        RuleCategory.Win11 => "\uE7F4",
        RuleCategory.DriverCache => "\uE964",
        RuleCategory.ChatOffice => "\uE8BD",
        RuleCategory.AiAgent => "\uE99A",
        RuleCategory.DevTools => "\uE943",
        RuleCategory.Browser => "\uE774",
        RuleCategory.OfficeCollab => "\uE8A5",
        RuleCategory.Media => "\uE8B2",
        RuleCategory.Security => "\uE72E",
        RuleCategory.ThirdParty => "\uE8B7",
        _ => "\uE8B7",
    };

    /// <summary>#8 关键软件内嵌图标：按规则 Id 前缀匹配内置字形（自绘矢量近似官方图标）。</summary>
    private static string? AppIconGlyph(string id)
    {
        if (id.StartsWith("chat-wechat", StringComparison.OrdinalIgnoreCase) ||
            id.StartsWith("chat-wxwork", StringComparison.OrdinalIgnoreCase)) return "\uE8BD";
        if (id.StartsWith("chat-feishu", StringComparison.OrdinalIgnoreCase)) return "\uE8C8";
        if (id.StartsWith("chat-dingtalk", StringComparison.OrdinalIgnoreCase)) return "\uE717";
        if (id.StartsWith("chat-qq", StringComparison.OrdinalIgnoreCase)) return "\uE717";
        if (id.StartsWith("ai-", StringComparison.OrdinalIgnoreCase)) return "\uE99A";
        if (id.StartsWith("tp-chrome", StringComparison.OrdinalIgnoreCase) ||
            id.StartsWith("tp-edge", StringComparison.OrdinalIgnoreCase) ||
            id.StartsWith("tp-brave", StringComparison.OrdinalIgnoreCase)) return "\uE774";
        if (id.StartsWith("tp-firefox", StringComparison.OrdinalIgnoreCase)) return "\uE774";
        if (id.StartsWith("tp-vscode", StringComparison.OrdinalIgnoreCase) ||
            id.StartsWith("tp-jetbrains", StringComparison.OrdinalIgnoreCase)) return "\uE943";
        if (id.StartsWith("tp-office", StringComparison.OrdinalIgnoreCase) ||
            id.StartsWith("tp-wps", StringComparison.OrdinalIgnoreCase)) return "\uE8A5";
        if (id.StartsWith("tp-", StringComparison.OrdinalIgnoreCase)) return "\uE8B7";
        return null;
    }

    /// <summary>规则的路径 / 动作清单文本（右侧详情栏用）。</summary>
    public string PathsText
    {
        get
        {
            var lines = new List<string>();
            foreach (var p in Item.Paths)
            {
                var q = p.Query.Count > 0 ? "  →  " + string.Join(" / ", p.Query) : string.Empty;
                var cache = p.CacheOnly ? "  [缓存白名单]" : string.Empty;
                lines.Add($"[{p.Kind}] {p.RootPath}{q}{cache}");
            }
            foreach (var a in Item.Actions)
                lines.Add($"[官方] {a.Handler} {a.Arguments}".TrimEnd());
            return lines.Count == 0 ? "（无路径 / 动作）" : string.Join(Environment.NewLine, lines);
        }
    }

    public static string FormatBytes(long bytes)
    {
        if (bytes <= 0) return "0 B";
        string[] units = { "B", "KB", "MB", "GB", "TB" };
        double v = bytes;
        int u = 0;
        while (v >= 1024 && u < units.Length - 1) { v /= 1024; u++; }
        return $"{v:0.##} {units[u]}";
    }

    public static string CategoryDisplay(RuleCategory c) => CategoryInfo.Name(c);
}

/// <summary>
/// 扁平“级别”分组节点：仅作为扫描/清理的规则承载与按级别统计体积。
/// 左侧可视导航已改为 <see cref="NavNode"/>（#10）。
/// </summary>
public sealed class LevelNode : ObservableObject
{
    private bool _expanded = true;
    private long _foundBytes;

    public LevelNode(CleanLevel level)
    {
        Level = level;
        Rules = new ObservableCollection<RuleRow>();
        Rules.CollectionChanged += (_, __) =>
        {
            OnPropertyChanged(nameof(Count));
            OnPropertyChanged(nameof(Header));
        };
    }

    public CleanLevel Level { get; }
    public ObservableCollection<RuleRow> Rules { get; }

    public string Title => Level switch
    {
        CleanLevel.Safe => "L0 · 安全",
        CleanLevel.Recommended => "L1 · 建议",
        CleanLevel.Careful => "L2 · 谨慎",
        CleanLevel.Risky => "L3 · 高风险",
        _ => "未知",
    };

    public string Subtitle => Level switch
    {
        CleanLevel.Safe => "删除后无任何功能影响，默认勾选",
        CleanLevel.Recommended => "可自动重建，默认勾选",
        CleanLevel.Careful => "可恢复但有代价（需重登/重下），默认不勾",
        CleanLevel.Risky => "不可逆或影响卸载/修复，默认不勾",
        _ => string.Empty,
    };

    public bool Expanded
    {
        get => _expanded;
        set => Set(ref _expanded, value);
    }

    public int Count => Rules.Count;

    public long FoundBytes
    {
        get => _foundBytes;
        set
        {
            if (Set(ref _foundBytes, value)) OnPropertyChanged(nameof(SizeDisplay));
        }
    }

    public string SizeDisplay => FoundBytes <= 0 ? string.Empty : RuleRow.FormatBytes(FoundBytes);

    public string Header => $"{Title}（{Count}）";
}

/// <summary>语言选择项（下拉框用）。</summary>
public sealed class LanguageOption
{
    public LanguageOption(string code, string displayName)
    {
        Code = code;
        DisplayName = displayName;
    }

    public string Code { get; }
    public string DisplayName { get; }

    public string Display => $"{DisplayName} ({Code})";

    public override string ToString() => Display;
}
