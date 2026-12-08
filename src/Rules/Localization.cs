using System.Xml.Serialization;

namespace SpaceReclaimer.Rules;

/// <summary>
/// 多语言覆盖表:以规则 Id 为键,覆盖 Name / Description / Warning / Group。
/// 对应 Dism++ 的多语言机制(zh-Hans 为内置原文,其它语言为覆盖层)。
/// </summary>
[XmlRoot("Language")]
public sealed class LanguageDocument
{
    /// <summary>语言代码,如 zh-Hans / zh-Hant / en / ja / ru / fr。</summary>
    [XmlAttribute]
    public string Code { get; set; } = string.Empty;

    /// <summary>语言显示名(母语书写)。</summary>
    [XmlAttribute]
    public string DisplayName { get; set; } = string.Empty;

    /// <summary>界面固定文案(非规则 Id 键),如标题、按钮。</summary>
    [XmlArrayItem("String")]
    public List<UiString> Ui { get; set; } = new();

    /// <summary>逐规则的覆盖项。</summary>
    [XmlArrayItem("Item")]
    public List<LocalizedItem> Items { get; set; } = new();
}

/// <summary>界面固定文案键值对。</summary>
public sealed class UiString
{
    [XmlAttribute] public string Key { get; set; } = string.Empty;
    [XmlAttribute] public string Value { get; set; } = string.Empty;
}

/// <summary>单条规则的多语言覆盖。</summary>
public sealed class LocalizedItem
{
    [XmlAttribute] public string Id { get; set; } = string.Empty;
    [XmlAttribute] public string? Name { get; set; }
    [XmlElement("Description")] public string? Description { get; set; }
    [XmlElement("Warning")] public string? Warning { get; set; }
    [XmlAttribute] public string? Group { get; set; }
}

/// <summary>
/// 多语言目录:从 Languages\ 目录加载各语言覆盖表,并把覆盖应用到规则项。
/// </summary>
public static class Localization
{
    private static readonly XmlSerializer Serializer = new(typeof(LanguageDocument));

    /// <summary>已加载的语言(Code → 文档)。</summary>
    public static IReadOnlyDictionary<string, LanguageDocument> Languages { get; private set; }
        = new Dictionary<string, LanguageDocument>(StringComparer.OrdinalIgnoreCase);

    /// <summary>当前语言代码(默认跟随系统,回退 zh-Hans)。</summary>
    public static string CurrentCode { get; set; } = "zh-Hans";

    /// <summary>加载 Languages\ 目录下所有 *.xml 覆盖表。</summary>
    public static void LoadDirectory(string languagesDirectory)
    {
        var map = new Dictionary<string, LanguageDocument>(StringComparer.OrdinalIgnoreCase);
        if (Directory.Exists(languagesDirectory))
        {
            foreach (var file in Directory.EnumerateFiles(languagesDirectory, "*.xml", SearchOption.TopDirectoryOnly))
            {
                try
                {
                    using var fs = File.OpenRead(file);
                    if (Serializer.Deserialize(fs) is LanguageDocument doc && !string.IsNullOrWhiteSpace(doc.Code))
                        map[doc.Code] = doc;
                }
                catch
                {
                    // 单个语言文件损坏不应阻断启动;忽略该语言。
                }
            }
        }
        Languages = map;
    }

    /// <summary>简体中文原文快照(Id → 原文)。首次 Apply 时捕获,确保语言可来回切换。</summary>
    private static readonly Dictionary<string, (string Name, string Description, string? Warning, string? Group)> Originals
        = new(StringComparer.OrdinalIgnoreCase);

    /// <summary>把指定语言的覆盖应用到规则集(就地修改 Name/Description/Warning/Group)。</summary>
    /// <remarks>
    /// 覆盖层只改被翻译的字段,其余字段保持简体中文原文;每次 Apply 前先还原快照,
    /// 因此 zh-Hans / 其它语言可反复切换而不丢原文。
    /// </remarks>
    public static void Apply(IReadOnlyList<RuleItem> items, string? code = null)
    {
        // 1) 首次调用时捕获简体中文原文(此时 items 尚未被任何覆盖修改)。
        if (Originals.Count == 0)
        {
            foreach (var i in items)
                Originals[i.Id] = (i.Name, i.Description, i.Warning, i.Group);
        }

        // 2) 还原全部字段为原文,再套用目标语言覆盖。
        foreach (var i in items)
        {
            if (Originals.TryGetValue(i.Id, out var o))
            {
                i.Name = o.Name;
                i.Description = o.Description;
                i.Warning = o.Warning;
                i.Group = o.Group;
            }
        }

        code ??= CurrentCode;
        if (string.Equals(code, "zh-Hans", StringComparison.OrdinalIgnoreCase)) return;
        if (!Languages.TryGetValue(code, out var doc)) return;

        var byId = items.ToDictionary(i => i.Id, i => i, StringComparer.OrdinalIgnoreCase);
        foreach (var loc in doc.Items)
        {
            if (!byId.TryGetValue(loc.Id, out var item)) continue;
            if (!string.IsNullOrWhiteSpace(loc.Name)) item.Name = loc.Name!;
            if (!string.IsNullOrWhiteSpace(loc.Description)) item.Description = loc.Description!;
            if (loc.Warning is not null) item.Warning = string.IsNullOrWhiteSpace(loc.Warning) ? null : loc.Warning;
            if (!string.IsNullOrWhiteSpace(loc.Group)) item.Group = loc.Group;
        }
    }

    /// <summary>取界面固定文案;缺失时返回 fallback。</summary>
    public static string Ui(string key, string fallback)
    {
        if (Languages.TryGetValue(CurrentCode, out var doc))
        {
            var hit = doc.Ui.FirstOrDefault(u => string.Equals(u.Key, key, StringComparison.Ordinal));
            if (hit is not null) return hit.Value;
        }
        return fallback;
    }
}
