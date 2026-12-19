//! `sr-core` —— SpaceReclaimer 扫描/清理引擎。
//!
//! 纯 Rust 实现：规则模型、路径解析、护栏判定、只读扫描、回收站清理、
//! 官方接口处理器。界面层（`sr-ui`）与单 exe（`sr-app`）都建立在这一层之上。
//!
//! 红线：只清垃圾文件与无用缓存；绝不动用户数据 —— 宁可漏清，绝不错清。

pub mod applicable;
pub mod category;
pub mod clean;
pub mod guard;
pub mod guardrails;
pub mod level;
pub mod official;
pub mod residue;
pub mod rules;
pub mod scan;
pub mod view;

pub use applicable::is_applicable;
pub use category::{RuleCategory, TopCategory};
pub use clean::{clean_rule, CleanOutcome, CleanReport, Recycler, ShellRecycler};
pub use guard::{guard_reason, DeletablePath};
pub use level::Level;
pub use official::{execute, ProcessOutcome};
pub use rules::{load_directory, validate_items, RuleDocument, RuleItem, ValidationResult};
pub use scan::{
    degree_of_parallelism, scan_batch_parallel, scan_batch_parallel_with_progress, scan_rule, Entry,
    RuleScanResult, ScanScope, Session,
};
pub use view::{rule_view, rule_views, scan_all, scan_all_with_progress, RuleView, ScanSummary};

/// 顶层错误类型。
#[derive(Debug)]
pub enum Error {
    /// 规则加载/解析失败。
    Rules(String),
    /// 读写失败。
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Rules(m) => write!(f, "规则错误: {m}"),
            Error::Io(e) => write!(f, "IO 错误: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::level::Level;
    use crate::rules::{IssueSeverity, RuleSource};
    use std::path::Path;

    /// 本仓库 `rules/` 目录（相对 `CARGO_MANIFEST_DIR` 上溯两级）。
    fn workspace_rules_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("rules")
    }

    #[test]
    fn loads_all_seven_fragments_167_items_and_validates() {
        let dir = workspace_rules_dir();
        assert!(dir.is_dir(), "规则目录应存在: {}", dir.display());

        let (doc, parse_errors) = load_directory(&dir);
        assert!(parse_errors.is_empty(), "解析应无错误: {parse_errors:?}");
        assert_eq!(doc.items.len(), 167, "合并后应为 167 条");

        let result = validate_items(&doc.items);
        assert_eq!(result.item_count, 167);
        assert!(
            !result.has_errors(),
            "校验不应有 Error，实际: {:?}",
            result
                .issues
                .iter()
                .filter(|i| i.severity == IssueSeverity::Error)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn level_distribution_matches_baseline() {
        let (doc, _) = load_directory(&workspace_rules_dir());
        let mut l0 = 0;
        let mut l1 = 0;
        let mut l2 = 0;
        let mut l3 = 0;
        for it in &doc.items {
            match it.level {
                Level::L0 => l0 += 1,
                Level::L1 => l1 += 1,
                Level::L2 => l2 += 1,
                Level::L3 => l3 += 1,
            }
        }
        assert_eq!((l0, l1, l2, l3), (2, 64, 85, 16), "级别分布应为 L0=2/L1=64/L2=85/L3=16");
    }

    #[test]
    fn all_categories_are_known_and_bucketable() {
        let (doc, _) = load_directory(&workspace_rules_dir());
        // 0.1 起 UI 契约解冻为 13 个真实大类（细分类 key）。
        let known_keys = [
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
        for it in &doc.items {
            let k = it.category.ui_category_key();
            assert!(known_keys.contains(&k), "规则 {} 分类 key 非法: {k}", it.id);
        }
    }

    #[test]
    fn baseline_has_55_dismpp_entries() {
        let (doc, _) = load_directory(&workspace_rules_dir());
        let n = doc
            .items
            .iter()
            .filter(|i| i.source == RuleSource::DismppBaseline)
            .count();
        assert_eq!(
            n, 55,
            "基线（frag-01）应为 55 条 DismppBaseline（原 70，红线移除 iTunes 备份 1 条 + 0.07 需求 2 安装源保护 14 条）"
        );
    }

    /// 真实规则集上的适用性判定必须**正常返回**（不 panic、不整批次全灭）。
    ///
    /// 关键不变量：`MinOsVersion="10.0.0"`（frag-01:21）在 Win10+ 上必须适用
    /// —— 若判据把版本比较方向写反，这条会第一个炸。
    #[test]
    fn real_rules_are_evaluated_and_windows10_rule_applies() {
        let (doc, _) = load_directory(&workspace_rules_dir());
        assert_eq!(doc.items.len(), 167);

        let mut applicable = 0usize;
        for it in &doc.items {
            if is_applicable(it) {
                applicable += 1;
            }
        }
        assert!(applicable > 0, "至少应有部分规则适用");

        // frag-01:21 的 `MinOsVersion="10.0.0"`：Win10+ 上必须适用。
        let min10: Vec<_> = doc
            .items
            .iter()
            .filter(|i| {
                i.applicable
                    .as_ref()
                    .and_then(|a| a.min_os_version.as_deref())
                    == Some("10.0.0")
            })
            .collect();
        assert!(!min10.is_empty(), "规则集应包含 MinOsVersion=10.0.0 的条目");
        for it in min10 {
            assert!(
                is_applicable(it),
                "Win10+ 上 MinOsVersion=10.0.0 的规则 {} 必须适用",
                it.id
            );
        }
    }
}
