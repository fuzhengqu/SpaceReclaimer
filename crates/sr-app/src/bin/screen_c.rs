//! 视觉方向 C —— 深色亚克力（Dark Acrylic）。
//!
//! 个性优先：32px 行高、13px 字号、6px 圆角、#1A1A1A 深底、青绿 #00D9A3 强调色。
//! 视觉冲击强，与 Windows 深色主题一致；亚克力感（Mica/Acrylic）后续可在
//! 窗口层面叠加，MVP 先给纯色底以验证布局与对比度。

fn main() {
    sr_app::run(sr_ui::ThemeId::DarkAcrylic);
}
