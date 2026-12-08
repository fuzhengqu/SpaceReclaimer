namespace SpaceReclaimer.Rules;

/// <summary>
/// #1 卸载残留「已知应用」登记表(编译内置、只读)。
/// 放在 Rules 层是为了让规则校验器可校验 <c>RuleApplicable.ResidueFor</c> 的应用名合法性,
/// 引擎层 <c>AppResidueCatalog</c> 依赖此表做「未安装 + 久未写入」判定。
///
/// 红线:此表仅登记「厂商 + 产品」的稳定安装检测关键字,绝不包含任何凭据/路径隐私。
/// </summary>
public static class ResidueRegistry
{
    /// <summary>登记项:展示名 + 安装检测关键字(注册表 DisplayName / 目录名 / Appx Name 包含其一即视为已安装)。</summary>
    public static readonly IReadOnlyList<(string App, string[] InstallKeys)> Known =
        new (string, string[])[]
        {
            ("Adobe Creative Cloud", new[] { "Adobe Creative Cloud", "AdobeGCClient" }),
            ("Adobe Acrobat Reader", new[] { "Adobe Acrobat", "Adobe Acrobat Reader" }),
            ("Google Chrome", new[] { "Google Chrome" }),
            ("Mozilla Firefox", new[] { "Mozilla Firefox" }),
            ("Microsoft Edge", new[] { "Microsoft Edge" }),
            ("Brave", new[] { "BraveSoftware" }),
            ("JetBrains Toolbox", new[] { "JetBrains Toolbox" }),
            ("Zoom", new[] { "Zoom Workplace" }),
            ("Tencent QQ", new[] { "Tencent QQ", "QQNT" }),
            ("WeChat", new[] { "WeChat", "Weixin" }),
            ("WPS Office", new[] { "WPS Office", "Kingsoft" }),
            ("Steam", new[] { "Valve" }),
            ("Discord", new[] { "Discord" }),
            ("Slack", new[] { "Slack" }),
            ("Telegram", new[] { "Telegram Desktop" }),
            ("Thunder", new[] { "迅雷", "XunLei" }),
            ("Baidu Netdisk", new[] { "百度网盘", "BaiduNetdisk" }),
            ("Aliyun Drive", new[] { "阿里云盘", "AliyunDrive" }),
            ("PotPlayer", new[] { "PotPlayer" }),
            ("VLC", new[] { "VideoLAN" }),
        };

    /// <summary>全部已知应用展示名。</summary>
    public static IReadOnlyList<string> AppNames { get; } = Known.Select(t => t.App).ToArray();

    /// <summary>是否为已知应用展示名(大小写不敏感)。</summary>
    public static bool IsKnown(string appName)
    {
        if (string.IsNullOrWhiteSpace(appName)) return false;
        return Known.Any(t => t.App.Equals(appName.Trim(), StringComparison.OrdinalIgnoreCase));
    }

    /// <summary>取应用对应的安装检测关键字;未登记返回空数组。</summary>
    public static string[] KeysFor(string appName)
    {
        foreach (var (app, keys) in Known)
            if (app.Equals(appName?.Trim(), StringComparison.OrdinalIgnoreCase))
                return keys;
        return Array.Empty<string>();
    }
}
