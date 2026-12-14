//! 规则层 —— `src/Rules/` 的 Rust 搬迁。
//!
//! - [`model`]：规则 XML 模型（`RuleModel.cs`）
//! - [`loader`]：`*.rules.xml` 片段加载与合并（`RuleSetLoader.LoadDirectory`）
//! - [`validate`]：安全校验 + 处理器白名单（`RuleSetLoader.ValidateItems` + `EngineHandlers`）

pub mod loader;
pub mod model;
pub mod validate;

pub use loader::{load_directory, parse_str};
pub use model::{PathKind, RuleAction, RuleApplicable, RuleDocument, RuleItem, RulePath, RuleSource};
pub use validate::{
    FILE_ENGINE, ValidationIssue, ValidationResult, IssueSeverity, describe_handler, is_known_handler,
    validate_items,
};
