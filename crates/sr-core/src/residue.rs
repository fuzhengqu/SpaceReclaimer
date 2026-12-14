//! 卸载残留「已知应用」登记表 —— `src/Rules/ResidueRegistry.cs` 的 1:1 搬迁。
//!
//! 仅登记「厂商 + 产品」的稳定安装检测关键字（注册表 `DisplayName` / 目录名 / Appx Name
//! 包含其一即视为已安装）。**绝不包含任何凭据 / 路径隐私。**
//!
//! 放置在 `sr-core`（而非规则层之外的别处）是为了让校验器可校验
//! `RuleApplicable.ResidueFor` 的应用名合法性。

/// 登记项：展示名 + 安装检测关键字。
pub struct ResidueEntry {
    pub app: &'static str,
    pub install_keys: &'static [&'static str],
}

/// 全部登记项（顺序与旧版一致）。
pub const KNOWN: &[ResidueEntry] = &[
    ResidueEntry {
        app: "Adobe Creative Cloud",
        install_keys: &["Adobe Creative Cloud", "AdobeGCClient"],
    },
    ResidueEntry {
        app: "Adobe Acrobat Reader",
        install_keys: &["Adobe Acrobat", "Adobe Acrobat Reader"],
    },
    ResidueEntry {
        app: "Google Chrome",
        install_keys: &["Google Chrome"],
    },
    ResidueEntry {
        app: "Mozilla Firefox",
        install_keys: &["Mozilla Firefox"],
    },
    ResidueEntry {
        app: "Microsoft Edge",
        install_keys: &["Microsoft Edge"],
    },
    ResidueEntry {
        app: "Brave",
        install_keys: &["BraveSoftware"],
    },
    ResidueEntry {
        app: "JetBrains Toolbox",
        install_keys: &["JetBrains Toolbox"],
    },
    ResidueEntry {
        app: "Zoom",
        install_keys: &["Zoom Workplace"],
    },
    ResidueEntry {
        app: "Tencent QQ",
        install_keys: &["Tencent QQ", "QQNT"],
    },
    ResidueEntry {
        app: "WeChat",
        install_keys: &["WeChat", "Weixin"],
    },
    ResidueEntry {
        app: "WPS Office",
        install_keys: &["WPS Office", "Kingsoft"],
    },
    ResidueEntry {
        app: "Steam",
        install_keys: &["Valve"],
    },
    ResidueEntry {
        app: "Discord",
        install_keys: &["Discord"],
    },
    ResidueEntry {
        app: "Slack",
        install_keys: &["Slack"],
    },
    ResidueEntry {
        app: "Telegram",
        install_keys: &["Telegram Desktop"],
    },
    ResidueEntry {
        app: "Thunder",
        install_keys: &["迅雷", "XunLei"],
    },
    ResidueEntry {
        app: "Baidu Netdisk",
        install_keys: &["百度网盘", "BaiduNetdisk"],
    },
    ResidueEntry {
        app: "Aliyun Drive",
        install_keys: &["阿里云盘", "AliyunDrive"],
    },
    ResidueEntry {
        app: "PotPlayer",
        install_keys: &["PotPlayer"],
    },
    ResidueEntry {
        app: "VLC",
        install_keys: &["VideoLAN"],
    },
];

/// 全部已知应用展示名。
pub fn app_names() -> impl Iterator<Item = &'static str> {
    KNOWN.iter().map(|e| e.app)
}

/// 是否为已知应用展示名（大小写不敏感，先 trim）。
pub fn is_known(app_name: &str) -> bool {
    let t = app_name.trim();
    !t.is_empty() && KNOWN.iter().any(|e| e.app.eq_ignore_ascii_case(t))
}

/// 取应用对应的安装检测关键字；未登记返回空切片。
pub fn keys_for(app_name: &str) -> &'static [&'static str] {
    let t = app_name.trim();
    KNOWN
        .iter()
        .find(|e| e.app.eq_ignore_ascii_case(t))
        .map(|e| e.install_keys)
        .unwrap_or(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_lookup_is_case_insensitive() {
        assert!(is_known("Google Chrome"));
        assert!(is_known("google chrome"));
        assert!(is_known("  Brave  "));
        assert!(!is_known("NotAVendor"));
        assert!(!is_known(""));
    }

    #[test]
    fn keys_for_known_and_unknown() {
        assert_eq!(keys_for("Steam"), &["Valve"]);
        assert_eq!(keys_for("Telegram"), &["Telegram Desktop"]);
        assert_eq!(keys_for("Nope"), &[] as &[&str]);
    }

    #[test]
    fn twenty_entries() {
        assert_eq!(KNOWN.len(), 20);
        assert_eq!(app_names().count(), 20);
    }
}
