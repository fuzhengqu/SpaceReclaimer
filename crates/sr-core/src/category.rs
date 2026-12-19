//! 规则分类 —— 12 个用途分类词汇与顶层分类聚合。
//!
//! `rules/*.xml` 实际使用 **12 个** `Category` 值。0.1 起 UI 契约
//! （`sr-ui::types::Category`）已**解冻为 13 个真实大类**（12 个 + 应用组里的
//! `Security` 归应用），由 [`RuleCategory::ui_category_key`] 一一对应投影。
//! 粗桶映射 [`RuleCategory::ui_bucket`] 保留以兼容旧调用方，不再用于界面。

/// 顶层分类：系统 / 应用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopCategory {
    System,
    Application,
}

/// 规则大类（12 值，与 XML 完全一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RuleCategory {
    /// 过期文件 / 系统组件存储。
    #[default]
    Obsolete,
    /// 系统自带 / 系统级清理（日志、还原点、更新缓存等）。
    System,
    /// 老版本备份。
    OldVersionBackup,
    /// Windows 11 深度清理扩展。
    Win11,
    /// 驱动安装源缓存。
    DriverCache,
    /// 聊天 / 社交（白名单式，仅清缓存子目录）。
    ChatOffice,
    /// AI Agent 相关应用（仅清缓存/临时，绝不动模型与输出）。
    AiAgent,
    /// 开发工具链缓存。
    DevTools,
    /// 浏览器。
    Browser,
    /// 办公协作。
    OfficeCollab,
    /// 影音播放 / 下载。
    Media,
    /// 安全软件。
    Security,
    /// 其他第三方软件。
    ThirdParty,
}

impl RuleCategory {
    /// 从 XML 属性值解析。未知值返回 `None`（由加载器上报为校验错误）。
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "Obsolete" => RuleCategory::Obsolete,
            "System" => RuleCategory::System,
            "OldVersionBackup" => RuleCategory::OldVersionBackup,
            "Win11" => RuleCategory::Win11,
            "DriverCache" => RuleCategory::DriverCache,
            "ChatOffice" => RuleCategory::ChatOffice,
            "AiAgent" => RuleCategory::AiAgent,
            "DevTools" => RuleCategory::DevTools,
            "Browser" => RuleCategory::Browser,
            "OfficeCollab" => RuleCategory::OfficeCollab,
            "Media" => RuleCategory::Media,
            "Security" => RuleCategory::Security,
            "ThirdParty" => RuleCategory::ThirdParty,
            _ => return None,
        })
    }

    /// 顶层归属：系统 or 应用。
    pub fn top(self) -> TopCategory {
        match self {
            RuleCategory::Obsolete
            | RuleCategory::System
            | RuleCategory::OldVersionBackup
            | RuleCategory::Win11
            | RuleCategory::DriverCache => TopCategory::System,
            _ => TopCategory::Application,
        }
    }

    /// 映射到 UI 契约（`sr-ui::types::Category`）的 5 个粗桶。
    ///
    /// 0.1 起 UI 契约已解冻为 12 个真实大类，新代码请用 [`Self::ui_category_key`]；
    /// 本方法保留以兼容旧调用方与测试。
    ///
    /// 映射规则（保持 UI 契约稳定）：
    /// - `SystemJunk`  ← Obsolete / System / Win11 / DriverCache / Security
    /// - `AppCache`    ← Browser / ChatOffice / OfficeCollab / AiAgent / DevTools / Media
    /// - `Logs`        ← 无直接对应（日志类条目由具体分组体现，这里不占用）
    /// - `OldVersions` ← OldVersionBackup
    /// - `Temp`        ← ThirdParty
    ///
    /// 返回 UI 契约的 key 字符串（避免 `sr-core` 直接依赖 `sr-ui` 类型）。
    pub fn ui_bucket(self) -> &'static str {
        match self {
            RuleCategory::Obsolete
            | RuleCategory::System
            | RuleCategory::Win11
            | RuleCategory::DriverCache
            | RuleCategory::Security => "system_junk",
            RuleCategory::OldVersionBackup => "old_versions",
            RuleCategory::ThirdParty => "temp",
            RuleCategory::Browser
            | RuleCategory::ChatOffice
            | RuleCategory::OfficeCollab
            | RuleCategory::AiAgent
            | RuleCategory::DevTools
            | RuleCategory::Media => "app_cache",
        }
    }

    /// 映射到 UI 契约的**细分类 key**（0.1 起：12 个真实大类，一一对应）。
    ///
    /// 与 `sr-ui::types::Category::key()` 的稳定字符串完全一致。
    pub fn ui_category_key(self) -> &'static str {
        match self {
            RuleCategory::Obsolete => "obsolete",
            RuleCategory::System => "system",
            RuleCategory::OldVersionBackup => "old_versions",
            RuleCategory::Win11 => "win11",
            RuleCategory::DriverCache => "driver_cache",
            RuleCategory::ChatOffice => "chat_office",
            RuleCategory::AiAgent => "ai_agent",
            RuleCategory::DevTools => "dev_tools",
            RuleCategory::Browser => "browser",
            RuleCategory::OfficeCollab => "office_collab",
            RuleCategory::Media => "media",
            RuleCategory::Security => "security",
            RuleCategory::ThirdParty => "third_party",
        }
    }

    /// 中文显示名。
    pub fn display_zh(self) -> &'static str {
        match self {
            RuleCategory::Obsolete => "过期文件",
            RuleCategory::System => "系统文件",
            RuleCategory::OldVersionBackup => "老版本备份",
            RuleCategory::Win11 => "Win11 扩展",
            RuleCategory::DriverCache => "驱动缓存",
            RuleCategory::ChatOffice => "社交聊天",
            RuleCategory::AiAgent => "AI Agent",
            RuleCategory::DevTools => "开发工具",
            RuleCategory::Browser => "浏览器",
            RuleCategory::OfficeCollab => "办公协作",
            RuleCategory::Media => "影音下载",
            RuleCategory::Security => "安全软件",
            RuleCategory::ThirdParty => "其他软件",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_12() {
        for (s, _) in [
            ("Obsolete", ()),
            ("System", ()),
            ("OldVersionBackup", ()),
            ("Win11", ()),
            ("DriverCache", ()),
            ("ChatOffice", ()),
            ("AiAgent", ()),
            ("DevTools", ()),
            ("Browser", ()),
            ("OfficeCollab", ()),
            ("Media", ()),
            ("Security", ()),
            ("ThirdParty", ()),
        ] {
            assert!(RuleCategory::parse(s).is_some(), "{s} 应能解析");
        }
        assert!(RuleCategory::parse("Nope").is_none());
    }

    #[test]
    fn buckets_are_known_ui_keys() {
        // UI 契约（sr_ui::Category::key）合法值集合。
        let known = ["system_junk", "app_cache", "logs", "old_versions", "temp"];
        for c in [
            RuleCategory::Obsolete,
            RuleCategory::System,
            RuleCategory::OldVersionBackup,
            RuleCategory::Win11,
            RuleCategory::DriverCache,
            RuleCategory::ChatOffice,
            RuleCategory::AiAgent,
            RuleCategory::DevTools,
            RuleCategory::Browser,
            RuleCategory::OfficeCollab,
            RuleCategory::Media,
            RuleCategory::Security,
            RuleCategory::ThirdParty,
        ] {
            assert!(known.contains(&c.ui_bucket()), "{c:?} 桶非法");
        }
    }

    #[test]
    fn category_keys_are_known_ui_keys() {
        // 0.1 起 UI 契约解冻为 13 个细分类 key，每个 RuleCategory 都有唯一 key。
        let known = [
            "obsolete",
            "system",
            "old_versions",
            "win11",
            "driver_cache",
            "chat_office",
            "ai_agent",
            "dev_tools",
            "browser",
            "office_collab",
            "media",
            "security",
            "third_party",
        ];
        let all = [
            RuleCategory::Obsolete,
            RuleCategory::System,
            RuleCategory::OldVersionBackup,
            RuleCategory::Win11,
            RuleCategory::DriverCache,
            RuleCategory::ChatOffice,
            RuleCategory::AiAgent,
            RuleCategory::DevTools,
            RuleCategory::Browser,
            RuleCategory::OfficeCollab,
            RuleCategory::Media,
            RuleCategory::Security,
            RuleCategory::ThirdParty,
        ];
        let mut seen = std::collections::HashSet::new();
        for c in all {
            let k = c.ui_category_key();
            assert!(known.contains(&k), "{c:?} 分类 key 非法: {k}");
            assert!(seen.insert(k), "{c:?} 分类 key 重复: {k}");
        }
        assert_eq!(seen.len(), 13);
    }
}
