//! 规则安全校验 —— 对合并后的规则集做安全与一致性检查。
//!
//! **红线**：校验不通过的规则不得进引擎。
//! 每条断言都自带注释说明它守的是哪一条约束。

use std::collections::HashSet;

use crate::category::RuleCategory;
use crate::guardrails;
use crate::level::Level;
use crate::residue;
use crate::rules::model::{PathKind, RuleItem};

/// 校验问题级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSeverity {
    Info,
    Warning,
    Error,
}

/// 一条校验问题。
#[derive(Debug, Clone)]
pub struct ValidationIssue {
    pub severity: IssueSeverity,
    /// 关联的规则 Id（文件级问题为空串）。
    pub rule_id: String,
    pub message: String,
}

/// 校验结果。
#[derive(Debug, Clone, Default)]
pub struct ValidationResult {
    pub issues: Vec<ValidationIssue>,
    /// 合并后的条目总数。
    pub item_count: usize,
}

impl ValidationResult {
    /// 是否存在 Error 级问题。
    pub fn has_errors(&self) -> bool {
        self.issues
            .iter()
            .any(|i| i.severity == IssueSeverity::Error)
    }

    /// 各严重级别的计数。
    pub fn count(&self, sev: IssueSeverity) -> usize {
        self.issues.iter().filter(|i| i.severity == sev).count()
    }
}

/// 对合并后的规则集执行安全与一致性校验。
pub fn validate_items(items: &[RuleItem]) -> ValidationResult {
    let mut result = ValidationResult {
        issues: Vec::new(),
        item_count: items.len(),
    };
    let mut ids: HashSet<&str> = HashSet::new();

    for item in items {
        let mut errors: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();

        // 必填 + Id 去重。
        if item.id.trim().is_empty() {
            errors.push("缺少 Id".into());
        } else if !ids.insert(item.id.as_str()) {
            errors.push(format!("Id 重复: {}", item.id));
        }
        if item.name.trim().is_empty() {
            errors.push("缺少 Name".into());
        }
        if item.description.trim().is_empty() {
            errors.push("缺少 Description".into());
        }

        // L3 必须有 Warning。
        if item.level == Level::L3 && is_blank(item.warning.as_deref()) {
            errors.push("L3 高风险规则必须填写 Warning".into());
        }

        // Paths 与 Actions 不得同时为空。
        if item.paths.is_empty() && item.actions.is_empty() {
            errors.push("规则既无 Paths 也无 Actions".into());
        }

        // 护栏校验。
        for p in &item.paths {
            if p.root_path.trim().is_empty() {
                errors.push("Path 缺少 RootPath".into());
                continue;
            }

            // 聊天/办公类规则必须 CacheOnly。
            if item.category == RuleCategory::ChatOffice && !p.cache_only {
                errors.push(format!(
                    "聊天/办公类规则的路径必须 CacheOnly=true: {}",
                    p.root_path
                ));
            }

            // KeepNewest 硬校验：老版本备份类规则 + 版本号通配查询，必须声明 KeepNewest=true，
            // 防止裸版本号通配把当前在用版本目录一并纳入删除。
            if item.category == RuleCategory::OldVersionBackup
                && p.query.iter().any(|q| q.contains("*.*"))
                && !p.keep_newest
            {
                errors.push(format!(
                    "老版本备份规则的版本通配路径必须 KeepNewest=true: {}",
                    p.root_path
                ));
            }

            // 显式路径不得整体指向用户数据根（粗判：最后一个目录段命中禁清目录）。
            let tail = p.root_path.trim_end_matches(['\\', '/']);
            let last_seg = tail.rsplit(['\\', '/']).next().unwrap_or(tail);
            if last_seg == "*" || last_seg.is_empty() {
                // 通配/空末段不做此判定。
            } else if guardrails::is_forbidden_directory(last_seg)
                && !guardrails::is_forbidden_directory_allowed_path(&p.root_path)
            {
                errors.push(format!("路径末段命中禁清目录: {}", p.root_path));
            }

            // 受保护系统路径必须走官方动作，不允许普通 Delete（明确安全的叶子子路径除外）。
            if p.kind == PathKind::Delete
                && guardrails::is_protected_system_path(&p.root_path)
                && !guardrails::is_protected_system_allowed_subpath(&p.root_path)
            {
                errors.push(format!(
                    "受保护系统路径不得直接文件删除,须走官方 API: {}",
                    p.root_path
                ));
            }

            // 安装源保护：命中「安装源」语义的路径，必须 ≥ L2 且填写 Warning。
            if guardrails::is_uninstall_source_path(&p.root_path) {
                if item.level < Level::L2 {
                    errors.push(format!(
                        "安装源保护:命中安装源的规则级别必须 ≥ L2 谨慎: {}",
                        p.root_path
                    ));
                }
                if is_blank(item.warning.as_deref()) {
                    errors.push(format!(
                        "安装源保护:命中安装源的规则必须填写 Warning(影响卸载): {}",
                        p.root_path
                    ));
                }
            }
        }

        // Action 校验。
        for a in &item.actions {
            if a.handler.trim().is_empty() {
                errors.push("Action 缺少 Handler".into());
            }
            if !is_known_handler(&a.handler) {
                errors.push(format!("未知引擎处理器: {}", a.handler));
            }
        }

        // RequireBreakTest 与级别一致性（仅告警）。
        if item.require_break_test && item.level < Level::L2 {
            warnings.push("标记了破坏性实测但级别低于 L2".into());
        }

        // 卸载残留：ResidueFor 规则必须 L2 及以上 + 填 Warning + 应用名已登记。
        if let Some(rf) = item.applicable.as_ref().and_then(|a| a.residue_for.as_deref())
            && !rf.trim().is_empty()
        {
            if !residue::is_known(rf) {
                errors.push(format!("卸载残留:ResidueFor 应用名未登记: {rf}"));
            }
            if item.level < Level::L2 {
                errors.push("卸载残留:ResidueFor 规则级别必须 ≥ L2 谨慎(默认不勾选)".into());
            }
            if is_blank(item.warning.as_deref()) {
                errors.push("卸载残留:ResidueFor 规则必须填写 Warning(残留清理风险提示)".into());
            }
        }

        for m in errors {
            result.issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                rule_id: item.id.clone(),
                message: m,
            });
        }
        for m in warnings {
            result.issues.push(ValidationIssue {
                severity: IssueSeverity::Warning,
                rule_id: item.id.clone(),
                message: m,
            });
        }
    }

    result
}

fn is_blank(s: Option<&str>) -> bool {
    s.map(|v| v.trim().is_empty()).unwrap_or(true)
}

// ---------------------------------------------------------------------------
// 已知引擎处理器白名单。
// ---------------------------------------------------------------------------

/// 纯文件引擎（按规则路径删除/清空）。
pub const FILE_ENGINE: &str = "FileEngine";

/// 处理器名是否已登记（大小写敏感）。
///
/// 名单**唯一来源**是 [`crate::official::NAMES`]（22 个官方处理器）加上
/// 纯文件引擎 [`FILE_ENGINE`]；校验层不再维护第二份常量，避免两份名单漂移。
pub fn is_known_handler(handler: &str) -> bool {
    handler == FILE_ENGINE || crate::official::is_known(handler)
}

/// 人类可读的处理器说明（用于文档/校验报告）；未知返回「(未登记)」。
pub fn describe_handler(handler: &str) -> &'static str {
    match handler {
        FILE_ENGINE => "纯文件引擎:按规则路径删除/清空(默认进回收站),三层护栏保护",
        "DismComponentCleanup" => "DISM 组件存储清理(官方接口,清理被取代的 WinSxS 组件)",
        "DismAppxsCleanup" => "DISM 应用包缓存清理(清理 AppX/MSIX 旧版本)",
        "DismDriverCleanup" => "pnputil 驱动包清理(清理未使用的第三方驱动)",
        "NCInstallerFolderCleanup" => "Windows\\Installer 孤立安装缓存清理(走 MSI 官方语义)",
        "NCSRPointOnlineCleanup" => "系统还原点清理(vssadmin 删除历史还原点)",
        "NCWinEventLogOnlineCleanup" => "Windows 事件日志清理(wevtutil 清空,保留日志本体)",
        "NCDOCacheOnlineCleanup" => "传递优化缓存清理(Delivery Optimization 官方接口)",
        "NCPackageCacheFolderCleanup" => "ProgramData\\Package Cache 安装源缓存清理",
        "NCVSPackageCacheCleanup" => "Visual Studio 包缓存清理",
        "NCCorruptedAppXOnlineCleanup" => "损坏的 AppX 包清理",
        "VssAdminCleanup" => "vssadmin 卷影副本清理",
        "WevtUtilCleanup" => "wevtutil 事件日志清理",
        "DeliveryOptimizationCleanup" => "传递优化(DO)缓存清理",
        "DismRestoreHealth" => "DISM /RestoreHealth 组件存储修复",
        "SfcScan" => "sfc /scannow 系统文件校验",
        "PnPUtilDriverCleanup" => "pnputil 驱动包枚举与清理",
        "MsiCacheOrphanCleanup" => "孤立 MSI 安装缓存清理",
        "RecycleBinEmpty" => "清空回收站",
        "RestorePointCreate" => "创建系统还原点(清理前回滚点)",
        "CrashDumpCleanup" => "崩溃转储文件清理",
        "WindowsOldCleanup" => "Windows.old 旧系统清理",
        "ExternalTool" => "外部工具桥接(调用规则指定的官方命令行)",
        _ => "(未登记)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::model::{RuleAction, RuleItem, RulePath};

    fn base_item() -> RuleItem {
        RuleItem {
            id: "x".into(),
            name: "X".into(),
            level: Level::L2,
            category: RuleCategory::System,
            description: "d".into(),
            paths: vec![RulePath {
                kind: PathKind::Delete,
                root_path: r"%TEMP%\sr-test".into(),
                query: vec!["*".into()],
                recursive: true,
                cache_only: false,
                excluded: vec![],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn valid_item_passes() {
        let r = validate_items(&[base_item()]);
        assert!(!r.has_errors(), "issues: {:?}", r.issues);
        assert_eq!(r.item_count, 1);
    }

    #[test]
    fn duplicate_id_is_error() {
        let a = base_item();
        let mut b = base_item();
        b.id = "x".into();
        let r = validate_items(&[a, b]);
        assert!(r.issues.iter().any(|i| i.message.contains("Id 重复")));
    }

    #[test]
    fn l3_needs_warning() {
        let mut it = base_item();
        it.level = Level::L3;
        it.warning = None;
        let r = validate_items(&[it]);
        assert!(r.issues.iter().any(|i| i.message.contains("L3 高风险规则必须填写 Warning")));
    }

    #[test]
    fn chat_office_requires_cache_only() {
        let mut it = base_item();
        it.category = RuleCategory::ChatOffice;
        it.paths[0].cache_only = false;
        let r = validate_items(&[it]);
        assert!(r.issues.iter().any(|i| i.message.contains("必须 CacheOnly=true")));
    }

    #[test]
    fn unknown_handler_is_error() {
        let mut it = base_item();
        it.actions = vec![RuleAction {
            handler: "NotAHandler".into(),
            ..Default::default()
        }];
        let r = validate_items(&[it]);
        assert!(r.issues.iter().any(|i| i.message.contains("未知引擎处理器")));
        assert!(is_known_handler("FileEngine"));
        assert!(!is_known_handler("fileengine")); // Ordinal
    }

    #[test]
    fn forbidden_tail_is_error() {
        let mut it = base_item();
        it.paths[0].root_path = r"%APPDATA%\Vendor\sessions".into();
        let r = validate_items(&[it]);
        assert!(r.issues.iter().any(|i| i.message.contains("路径末段命中禁清目录")));
    }

    #[test]
    fn oldver_version_wildcard_requires_keep_newest() {
        let mut it = base_item();
        it.category = RuleCategory::OldVersionBackup;
        it.paths[0].root_path = r"%ProgramFiles%\Google\Chrome\Application".into();
        it.paths[0].query = vec!["*.*.*.*".into()];
        it.paths[0].keep_newest = false;
        let r = validate_items(&[it.clone()]);
        assert!(
            r.issues
                .iter()
                .any(|i| i.message.contains("KeepNewest=true")),
            "issues: {:?}",
            r.issues
        );

        it.paths[0].keep_newest = true;
        let r = validate_items(&[it]);
        assert!(!r.has_errors(), "issues: {:?}", r.issues);
    }

    #[test]
    fn residue_rules_need_l2_and_warning() {
        let mut it = base_item();
        it.level = Level::L1;
        it.applicable = Some(crate::rules::model::RuleApplicable {
            residue_for: Some("Steam".into()),
            ..Default::default()
        });
        let r = validate_items(&[it]);
        assert!(r.issues.iter().any(|i| i.message.contains("≥ L2")));
        assert!(r.issues.iter().any(|i| i.message.contains("必须填写 Warning")));
    }

    #[test]
    fn residue_unknown_app_is_error() {
        let mut it = base_item();
        it.level = Level::L3;
        it.warning = Some("w".into());
        it.applicable = Some(crate::rules::model::RuleApplicable {
            residue_for: Some("NotAVendor".into()),
            ..Default::default()
        });
        let r = validate_items(&[it]);
        assert!(r.issues.iter().any(|i| i.message.contains("未登记")));
    }
}
