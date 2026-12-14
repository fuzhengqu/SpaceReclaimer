//! 假数据源。
//!
//! MVP 阶段界面所需的全部数据都在这里，**不读磁盘、不读规则 XML、不碰注册表**。
//! P1 引擎（`sr-core`）落地后，本 crate 被替换，`sr-ui` 无需改动。
//!
//! 同时提供最小的 i18n：`i18n::t(lang, key)` 读 6 语言字典（zh-Hans 为权威，
//! 其余语言缺失键自动回落 zh-Hans）。

pub mod i18n;
pub mod open_path;
pub mod rules;
pub mod store;
pub mod types;

pub use open_path::resolve_open_target;
pub use rules::{items as rule_items, is_available as rules_available, rows as rule_rows};
pub use store::{
    ScanOutcome, apply_outcome, demo_state, rule_count, scan_now, scan_now_with_progress,
};
pub use types::{
    AppState, Category, IconRef, Lang, Level, Phase, RuleRow, ScanResult, TriState, format_bytes,
};
