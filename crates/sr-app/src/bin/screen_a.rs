//! 视觉方向 A —— 紧凑工具型（Dense Tool）。
//!
//! 信息密度优先：28px 行高、12px 字号、2px 圆角、#F3F3F3 底、系统蓝强调色。
//! 适合长时间盯着看、一次看很多条目的场景。

fn main() {
    sr_app::run(sr_ui::ThemeId::DenseTool);
}
