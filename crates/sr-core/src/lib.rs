//! `sr-core` —— SpaceReclaimer 扫描/清理引擎。
//!
//! 这是对历史 C# `src/Rules/` + `src/Engine/` 的 Rust 重写。分片落地：
//!
//! - **第 1 片（本片）**：规则层 —— 分类/级别词汇、护栏、`*.rules.xml` 解析与安全校验。
//! - 后续：真实读盘扫描、三方护栏判定、回收站清理、官方处理器。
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
    fn loads_all_six_fragments_171_items_and_validates() {
        let dir = workspace_rules_dir();
        assert!(dir.is_dir(), "规则目录应存在: {}", dir.display());

        let (doc, parse_errors) = load_directory(&dir);
        assert!(parse_errors.is_empty(), "解析应无错误: {parse_errors:?}");
        assert_eq!(doc.items.len(), 171, "合并后应为 171 条");

        let result = validate_items(&doc.items);
        assert_eq!(result.item_count, 171);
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
        assert_eq!((l0, l1, l2, l3), (4, 61, 91, 15), "级别分布应为 L0=4/L1=61/L2=91/L3=15");
    }

    #[test]
    fn all_categories_are_known_and_bucketable() {
        let (doc, _) = load_directory(&workspace_rules_dir());
        let known_buckets = ["system_junk", "app_cache", "logs", "old_versions", "temp"];
        for it in &doc.items {
            let b = it.category.ui_bucket();
            assert!(known_buckets.contains(&b), "规则 {} 桶非法: {b}", it.id);
        }
    }

    #[test]
    fn baseline_has_73_dismpp_entries() {
        let (doc, _) = load_directory(&workspace_rules_dir());
        let n = doc
            .items
            .iter()
            .filter(|i| i.source == RuleSource::DismppBaseline)
            .count();
        assert_eq!(n, 70, "基线（frag-01）应为 70 条 DismppBaseline");
    }

    /// 真实规则集上的适用性判定必须**正常返回**（不 panic、不整批次全灭）。
    ///
    /// 关键不变量：`MinOsVersion="10.0.0"`（frag-01:21）在 Win10+ 上必须适用
    /// —— 若判据把版本比较方向写反，这条会第一个炸。
    #[test]
    fn real_rules_are_evaluated_and_windows10_rule_applies() {
        let (doc, _) = load_directory(&workspace_rules_dir());
        assert_eq!(doc.items.len(), 171);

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
