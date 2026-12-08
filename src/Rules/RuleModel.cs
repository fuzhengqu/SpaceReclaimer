using System.Xml.Serialization;

namespace SpaceReclaimer.Rules;

/// <summary>
/// 清理级别。命名与 Dism++ 的 Item/@Level 0-3 对齐,并扩展语义:
/// L0 安全(默认勾选)、L1 建议(默认勾选)、L2 谨慎(默认不勾)、L3 高风险(默认不勾+强警告)。
/// </summary>
public enum CleanLevel
{
    /// <summary>L0 安全:删除后无任何功能影响,默认勾选。</summary>
    Safe = 0,

    /// <summary>L1 建议:删除后几乎无影响(可自动重建),默认勾选。</summary>
    Recommended = 1,

    /// <summary>L2 谨慎:删除后可恢复但有代价(需重登/重下),默认不勾。</summary>
    Careful = 2,

    /// <summary>L3 高风险:不可逆或影响卸载/修复/取证,默认不勾+强警告。</summary>
    Risky = 3,
}

/// <summary>
/// 规则所属大类(#10 两级分类:顶层「系统 / 应用」;应用下按用途分子类)。
/// 顶层:obsolete/system/oldversionbackup/win11/drivercache → 系统;其余 → 应用。
/// </summary>
public enum RuleCategory
{
    // ===== 系统(顶层「系统」)=====
    /// <summary>过期文件 / 系统组件存储(对应 Dism++ #过期文件)。</summary>
    Obsolete = 0,

    /// <summary>系统自带 / 系统级清理(日志、还原点、更新缓存等)。</summary>
    System = 1,

    /// <summary>老版本备份(浏览器/输入法等残留的旧版本)。</summary>
    OldVersionBackup = 2,

    /// <summary>Windows 11 深度清理扩展。</summary>
    Win11 = 3,

    /// <summary>驱动安装源缓存。</summary>
    DriverCache = 8,

    // ===== 应用(顶层「应用」,按用途分子类)=====
    /// <summary>聊天 / 社交(白名单式,仅清缓存子目录)。</summary>
    ChatOffice = 5,

    /// <summary>AI Agent 相关应用(仅清缓存/临时,绝不动模型与输出)。</summary>
    AiAgent = 6,

    /// <summary>开发工具链缓存(NuGet/VS/Python 等)。</summary>
    DevTools = 7,

    /// <summary>浏览器(Chrome/Edge/Firefox 等)。</summary>
    Browser = 10,

    /// <summary>办公协作(Office/WPS/钉钉文档等,不含 IM 聊天)。</summary>
    OfficeCollab = 11,

    /// <summary>影音播放 / 下载(媒体库缓存,绝不动媒体文件本体)。</summary>
    Media = 12,

    /// <summary>安全软件(杀软/防护日志缓存)。</summary>
    Security = 13,

    /// <summary>其他第三方软件(含未归类缓存)。</summary>
    ThirdParty = 4,
}

/// <summary>#10 顶层分类:系统 / 应用。用于左侧两栏树的第一级。</summary>
public enum RuleTopCategory
{
    System = 0,
    Application = 1,
}

/// <summary>#10 分类辅助:把 <see cref="RuleCategory"/> 归入顶层并给出中文子类名。</summary>
public static class CategoryInfo
{
    /// <summary>系统类子分类(其余归「应用」)。</summary>
    private static readonly HashSet<RuleCategory> SystemCategories = new()
    {
        RuleCategory.Obsolete, RuleCategory.System, RuleCategory.OldVersionBackup,
        RuleCategory.Win11, RuleCategory.DriverCache,
    };

    /// <summary>顶层归属。</summary>
    public static RuleTopCategory Top(RuleCategory c) =>
        SystemCategories.Contains(c) ? RuleTopCategory.System : RuleTopCategory.Application;

    /// <summary>顶层中文名。</summary>
    public static string TopName(RuleTopCategory t) =>
        t == RuleTopCategory.System ? "系统" : "应用";

    /// <summary>应用子类的中文名(也用于系统子类)。</summary>
    public static string Name(RuleCategory c) => c switch
    {
        RuleCategory.Obsolete => "过期文件",
        RuleCategory.System => "系统文件",
        RuleCategory.OldVersionBackup => "老版本备份",
        RuleCategory.Win11 => "Win11 扩展",
        RuleCategory.DriverCache => "驱动缓存",
        RuleCategory.ChatOffice => "社交聊天",
        RuleCategory.AiAgent => "AI Agent",
        RuleCategory.DevTools => "开发工具",
        RuleCategory.Browser => "浏览器",
        RuleCategory.OfficeCollab => "办公协作",
        RuleCategory.Media => "影音下载",
        RuleCategory.Security => "安全软件",
        RuleCategory.ThirdParty => "其他软件",
        _ => c.ToString(),
    };
}

/// <summary>
/// 一条清理规则的「路径动作」:在 RootPath 下按 Query 匹配、按 Excluded 排除。
/// 是 Dism++ General 节点的超集(增加了 Kind/Recursive/CacheOnly 等显式字段)。
/// </summary>
public sealed class RulePath
{
    /// <summary>
    /// 路径动作类型。决定引擎如何处置匹配到的条目。
    /// </summary>
    [XmlAttribute]
    public PathKind Kind { get; set; } = PathKind.Delete;

    /// <summary>根路径。支持环境变量宏:%SystemRoot% %LOCALAPPDATA% %APPDATA% %ProgramData% %USERPROFILE% %Temp% %SystemDrive% 等,以及 * 通配。</summary>
    [XmlAttribute]
    public string RootPath { get; set; } = string.Empty;

    /// <summary>在 RootPath 下要命中的名称模式(可多个,支持 *)。为空表示处理 RootPath 自身。</summary>
    [XmlElement("Query")]
    public List<string> Query { get; set; } = new();

    /// <summary>在 RootPath 下要排除的名称(可多个,支持 *)。护栏:命中排除项的一律跳过。</summary>
    [XmlElement("Excluded")]
    public List<string> Excluded { get; set; } = new();

    /// <summary>是否递归;默认 true。</summary>
    [XmlAttribute]
    public bool Recursive { get; set; } = true;

    /// <summary>
    /// 缓存语义目录限制:为 true 时,引擎仅在该路径的最后一段名命中「已知缓存目录白名单」
    /// 时才清理(护栏之一)。聊天/办公类规则必须为 true。
    /// </summary>
    [XmlAttribute]
    public bool CacheOnly { get; set; }
}

/// <summary>路径动作类型。</summary>
public enum PathKind
{
    /// <summary>删除匹配到的文件/目录(进入回收站)。</summary>
    Delete = 0,

    /// <summary>清空目录内容但保留目录本身。</summary>
    EmptyDirectory = 1,

    /// <summary>仅安全截断文件内容(用于日志),保留文件句柄语义。</summary>
    TruncateFile = 2,
}

/// <summary>引擎动作:一个 <see cref="RuleItem"/> 可由多种方式执行,如调用官方 CLI。</summary>
public sealed class RuleAction
{
    /// <summary>引擎处理器名称,如 DismComponentCleanup / NCWinEventLogOnlineCleanup 等(见 EngineHandlers)。</summary>
    [XmlAttribute]
    public string Handler { get; set; } = string.Empty;

    /// <summary>传给处理器的参数(原样,由处理器自行解析)。</summary>
    [XmlAttribute]
    public string? Arguments { get; set; }

    /// <summary>该动作是否必须在提升权限下执行。</summary>
    [XmlAttribute]
    public bool RequireElevation { get; set; } = true;

    /// <summary>执行前是否需要备份/导出(如驱动导出)。</summary>
    [XmlAttribute]
    public bool BackupFirst { get; set; }
}

/// <summary>
/// 适用条件。仅当全部条件为真时规则才生效。是 Dism++ Applicable/Applicable_1/... 的超集。
/// </summary>
public sealed class RuleApplicable
{
    /// <summary>最低 OS 版本(如 "10.0.22000"),为空不限制。</summary>
    [XmlAttribute]
    public string? MinOsVersion { get; set; }

    /// <summary>最高 OS 版本(不含),为空不限制。</summary>
    [XmlAttribute]
    public string? MaxOsVersion { get; set; }

    /// <summary>必须存在的文件路径(存在才适用)。</summary>
    [XmlElement("FileExist")]
    public List<string> FileExist { get; set; } = new();

    /// <summary>必须存在的注册表键(存在才适用)。</summary>
    [XmlElement("RegExist")]
    public List<string> RegExist { get; set; } = new();

    /// <summary>
    /// #1 卸载残留判据:目标应用展示名(如 "Google Chrome")。
    /// 设置后,该规则仅在「该应用已卸载 + 目录久未写入 + 目录为缓存语义子目录」时才适用。
    /// 判定由引擎侧 <c>AppResidueCatalog</c> 完成,规则只声明应用名,不内含任何检测逻辑。
    /// </summary>
    [XmlAttribute]
    public string? ResidueFor { get; set; }

    /// <summary>为 true 时表示仅适用于「仅当前用户」模式;为 null 不限制。</summary>
    [XmlIgnore]
    public bool? PerUserOnly { get; set; }

    /// <summary>序列化代理:XmlSerializer 不支持可空值类型特性。</summary>
    [XmlAttribute("PerUserOnly")]
    public string? PerUserOnlyRaw
    {
        get => PerUserOnly?.ToString();
        set => PerUserOnly = string.IsNullOrWhiteSpace(value) ? null : bool.Parse(value);
    }

    /// <summary>该属性仅供序列化使用。</summary>
    public bool ShouldSerializePerUserOnlyRaw() => PerUserOnly.HasValue;

    /// <summary>为 true 时表示仅适用于「整机」模式;为 null 不限制。</summary>
    [XmlIgnore]
    public bool? MachineOnly { get; set; }

    /// <summary>序列化代理:XmlSerializer 不支持可空值类型特性。</summary>
    [XmlAttribute("MachineOnly")]
    public string? MachineOnlyRaw
    {
        get => MachineOnly?.ToString();
        set => MachineOnly = string.IsNullOrWhiteSpace(value) ? null : bool.Parse(value);
    }

    /// <summary>该属性仅供序列化使用。</summary>
    public bool ShouldSerializeMachineOnlyRaw() => MachineOnly.HasValue;
}

/// <summary>规则来源,用于覆盖率对照与统计。</summary>
public enum RuleSource
{
    /// <summary>来自 Dism++ 原规则(基线,必须全覆盖)。</summary>
    DismppBaseline = 0,

    /// <summary>本项目新增。</summary>
    NewRule = 1,
}

/// <summary>
/// 一条清理项。对应 Dism++ 的 Item 节点,是它的超集。
/// </summary>
public sealed class RuleItem
{
    /// <summary>内部稳定 ID(用于覆盖率对照,不随显示名变化)。</summary>
    [XmlAttribute]
    public string Id { get; set; } = string.Empty;

    /// <summary>显示名(中文,可被多语言覆盖)。</summary>
    [XmlAttribute]
    public string Name { get; set; } = string.Empty;

    /// <summary>级别。</summary>
    [XmlAttribute]
    public CleanLevel Level { get; set; }

    /// <summary>大类。</summary>
    [XmlAttribute]
    public RuleCategory Category { get; set; }

    /// <summary>来源(基线/新增)。</summary>
    [XmlAttribute]
    public RuleSource Source { get; set; } = RuleSource.NewRule;

    /// <summary>Dism++ 原条目编号(1-73);非基线规则为空。用于 coverage-matrix 对照。</summary>
    [XmlIgnore]
    public int? BaselineNo { get; set; }

    /// <summary>序列化代理:XmlSerializer 不支持可空值类型特性。</summary>
    [XmlAttribute("BaselineNo")]
    public string? BaselineNoRaw
    {
        get => BaselineNo?.ToString();
        set => BaselineNo = string.IsNullOrWhiteSpace(value) ? null : int.Parse(value);
    }

    /// <summary>该属性仅供序列化使用,不应出现在手写 XML 中。</summary>
    public bool ShouldSerializeBaselineNoRaw() => BaselineNo.HasValue;

    /// <summary>所属分组显示名(如「过期文件」「缓存文件」)。</summary>
    [XmlAttribute]
    public string? Group { get; set; }

    /// <summary>说明(清理什么、为什么安全)。</summary>
    public string Description { get; set; } = string.Empty;

    /// <summary>警告(风险提示);L3 规则必须非空。</summary>
    public string? Warning { get; set; }

    /// <summary>适用条件。</summary>
    public RuleApplicable? Applicable { get; set; }

    /// <summary>文件路径动作集合。</summary>
    [XmlArrayItem("RulePath")]
    public List<RulePath> Paths { get; set; } = new();

    /// <summary>引擎动作集合(调用官方接口)。</summary>
    [XmlArrayItem("RuleAction")]
    public List<RuleAction> Actions { get; set; } = new();

    /// <summary>
    /// 是否必须通过虚拟机破坏性实测后才允许纳入默认勾选。高风险项为 true。
    /// </summary>
    [XmlAttribute]
    public bool RequireBreakTest { get; set; }

    /// <summary>是否默认勾选。由级别决定,可由规则显式覆盖。</summary>
    [XmlIgnore]
    public bool? DefaultCheckedOverride { get; set; }

    /// <summary>序列化代理:XmlSerializer 不支持可空值类型特性。</summary>
    [XmlAttribute("DefaultCheckedOverride")]
    public string? DefaultCheckedOverrideRaw
    {
        get => DefaultCheckedOverride?.ToString();
        set => DefaultCheckedOverride = string.IsNullOrWhiteSpace(value) ? null : bool.Parse(value);
    }

    /// <summary>该属性仅供序列化使用,不应出现在手写 XML 中。</summary>
    public bool ShouldSerializeDefaultCheckedOverrideRaw() => DefaultCheckedOverride.HasValue;

    /// <summary>是否默认勾选(计算值)。</summary>
    [System.Xml.Serialization.XmlIgnore]
    public bool DefaultChecked =>
        DefaultCheckedOverride ?? (Level == CleanLevel.Safe || Level == CleanLevel.Recommended);
}

/// <summary>规则根文档(一个规则片段文件对应一个 RuleDocument)。根元素为 &lt;Rules&gt;。</summary>
[XmlRoot("Rules")]
public sealed class RuleDocument
{
    /// <summary>架构版本。</summary>
    public string SchemaVersion { get; set; } = "1.0";

    /// <summary>本片段来源文件(仅注释用)。</summary>
    public string? SourceFile { get; set; }

    [XmlElement("Item")]
    public List<RuleItem> Items { get; set; } = new();
}
