//! 规则层 —— 旧 C# `Rules/` 的 Rust 搬迁。
//!
//! - [`model`]：规则 XML 模型（`RuleModel.cs`）
//! - [`loader`]：`*.rules.xml` 片段加载与合并（`RuleSetLoader.LoadDirectory`）
//! - [`builtin`]：把 6 个片段编译期内嵌（单 exe 绿色版的运行时规则源）
//! - [`validate`]：安全校验 + 处理器白名单（`RuleSetLoader.ValidateItems` + `EngineHandlers`）

pub mod builtin;
pub mod loader;
pub mod model;
pub mod validate;

pub use loader::{load_directory, parse_str};
pub use model::{PathKind, RuleAction, RuleApplicable, RuleDocument, RuleItem, RulePath, RuleSource};
pub use validate::{
    FILE_ENGINE, ValidationIssue, ValidationResult, IssueSeverity, describe_handler, is_known_handler,
    validate_items,
};
