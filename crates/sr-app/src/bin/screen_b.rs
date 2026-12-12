//! 视觉方向 B —— 现代卡片（Modern Card）。
//!
//! 观感优先：40px 行高、14px 字号、8px 圆角、行间 12px 留白、浅色 Mica 底。
//! 每行像一张小卡片，宽松好读，适合偶尔打开看一眼的用户。

fn main() {
    sr_app::run(sr_ui::ThemeId::ModernCard);
}
