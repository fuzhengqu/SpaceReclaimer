//! 自绘绘制原语 —— 三态勾选框、风险标记、截断文本。
//!
//! 这些是三个主题共用的**绘制**层，颜色全部来自 `Theme`，因此换主题
//! 不影响这里的一行逻辑。

use gpui::{IntoElement, ParentElement, Styled, div, px};
use sr_mock::TriState;

use crate::theme::Theme;

/// 三态勾选框的边长。
pub const BOX_SIZE: f32 = 14.0;

/// 自绘三态勾选框。
///
/// - `Unchecked`：空心方框
/// - `Indeterminate`：方框内一条横杠
/// - `Checked`：实心方框 + 对勾（用两条斜线近似）
pub fn tri_checkbox(state: TriState, theme: &Theme) -> impl IntoElement {
    let size = px(BOX_SIZE);
    let radius = px((theme.radius * 0.5).clamp(1.0, 4.0));
    let fill_accent = state.is_checked();
    let bg = if fill_accent {
        theme.accent
    } else {
        theme.row_bg
    };
    let border = if fill_accent {
        theme.accent
    } else {
        theme.text_faint
    };

    let marker = match state {
        TriState::Unchecked => div(),
        TriState::Indeterminate => div()
            .absolute()
            .left(px(3.0))
            .top(px(BOX_SIZE / 2.0 - 1.0))
            .w(px(BOX_SIZE - 6.0))
            .h(px(2.0))
            .rounded_full()
            .bg(theme.accent),
        TriState::Checked => div()
            .absolute()
            .left(px(3.0))
            .top(px(BOX_SIZE / 2.0 - 1.0))
            .w(px(BOX_SIZE - 6.0))
            .h(px(2.0))
            .rounded_full()
            .bg(theme.row_bg),
    };

    div()
        .relative()
        .flex_none()
        .size(size)
        .rounded(radius)
        .border_1()
        .border_color(border)
        .bg(bg)
        .child(marker)
}

/// 行尾风险标记。用文字 ⚠ 而非图标资源，避免引入额外资产。
pub fn risk_badge(theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(14.0))
        .text_center()
        .text_color(theme.warn)
        .child("!")
}

/// 单行截断文本。
///
/// gpui 的 `text_ellipsis` 会在溢出时加省略号；配合 `overflow_hidden`
/// 保证长标题/长路径不撑破布局。
pub fn truncated<S>(text: S, theme: &Theme, color_gp: gpui::Hsla) -> impl IntoElement
where
    S: Into<gpui::SharedString>,
{
    div()
        .w_full()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .text_color(color_gp)
        .child(text.into())
        .text_size(px(theme.font_size))
}

/// 一个固定宽的右对齐数值单元（大小 / 文件数）。
///
/// 用等宽外观 + 右对齐，让不同量级的数字小数点对齐。
pub fn numeric_cell<S>(text: S, width: f32, theme: &Theme, color_gp: gpui::Hsla) -> impl IntoElement
where
    S: Into<gpui::SharedString>,
{
    div()
        .flex_none()
        .w(px(width))
        .text_right()
        .whitespace_nowrap()
        .text_color(color_gp)
        .text_size(px(theme.font_size))
        .child(text.into())
}

/// 空的占位元素（用于 `match` 分支需要返回同类型时的兜底）。
pub fn empty() -> impl IntoElement {
    div()
}

// ---------------------------------------------------------------------------
// 手动画布（画滚动条 / 左侧指示条等）
// ---------------------------------------------------------------------------

/// 一条竖直滚动条。
pub fn v_scrollbar(theme: &Theme, track_h: f32, thumb_top: f32, thumb_h: f32, width: f32) -> impl IntoElement {
    let _ = (track_h, width);
    div()
        .absolute()
        .right(px(2.0))
        .top(px(thumb_top))
        .w(px(6.0))
        .h(px(thumb_h.max(24.0)))
        .rounded_full()
        .bg(theme.text_faint)
}
