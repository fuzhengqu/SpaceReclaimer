//! SpaceReclaimer 界面层 —— 三个视觉方向共用同一套布局与交互。
//!
//! 设计原则：
//! - **可复用**：布局、导航树、列表、详情、进度面板全部与主题无关；
//!   换主题只改 `theme.rs` 里的一处参数。
//! - **自绘**：导航树与规则列表都是自己画的 div 树，不走系统控件，
//!   选中态完全由自身状态驱动，单击即切换，不受系统控件绑定行为影响。
//! - **数据源直连**：所有数据来自本 crate 的 `data` 模块（`sr_core` 内嵌的
//!   真实规则 + 真实只读扫描），UI 契约（`types`）形状保持稳定。

pub mod app_view;
pub mod confirm_dialog;
pub mod confirm_memory;
pub mod data;
pub mod detail;
pub mod i18n;
pub mod nav;
pub mod open_path;
pub mod progress;
pub mod rule_list;
pub mod settings;
pub mod theme;
pub mod types;
pub mod widgets;

pub use app_view::AppView;
pub use confirm_dialog::{ConfirmFlow, ConfirmStep};
pub use confirm_memory::ConfirmMemory;
pub use data::{
    CleanGate, CleanSummary, ScanOutcome, apply_clean_outcome, apply_outcome, clean_gate,
    clean_ids_with_progress, initial_state, rule_count, rules_available, scan_now,
    scan_now_with_progress, shell_recycler,
};
pub use open_path::resolve_open_target;
pub use theme::Theme;
pub use types::{
    AppState, Category, IconRef, Lang, Level, Phase, RuleRow, ScanResult, TriState, format_bytes,
};
