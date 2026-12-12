//! SpaceReclaimer 界面层 —— 三个视觉方向共用同一套布局与交互。
//!
//! 设计原则：
//! - **可复用**：布局、导航树、列表、详情、进度面板全部与主题无关；
//!   换主题只改 `theme.rs` 里的一处参数。
//! - **自绘**：导航树与规则列表都是自己画的 div 树，不走系统控件，
//!   因此原 C# 版本「TreeView 选中项不更新」一类问题从根上不存在。
//! - **数据源可换**：所有数据来自 `sr_mock`（当前为假数据）。
//!   P1 起把 `sr_mock` 换成 `sr_core`，本层一行不改。

pub mod app_view;
pub mod detail;
pub mod nav;
pub mod progress;
pub mod rule_list;
pub mod settings;
pub mod theme;
pub mod widgets;

pub use app_view::AppView;
pub use theme::{Theme, ThemeId};
