//! 自绘绘制原语 —— 三态勾选框、风险标记、截断文本。
//!
//! 这些是三个主题共用的**绘制**层，颜色全部来自 `Theme`，因此换主题
//! 不影响这里的一行逻辑。

use gpui::{
    IntoElement, LineCap, LineJoin, ParentElement, PathBuilder, PathStyle, Pixels, Point,
    SharedString, StrokeOptions, Styled, div, point, px,
};
use crate::types::{Category, IconRef, TriState};

use crate::theme::Theme;

/// 三态勾选框的边长。
pub const BOX_SIZE: f32 = 14.0;

/// 分类 / 程序图标的边长（导航行与列表行共用，保证列对齐）。
pub const ICON_SIZE: f32 = 16.0;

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

    let marker: gpui::AnyElement = match state {
        TriState::Unchecked => div().into_any_element(),
        TriState::Indeterminate => div()
            .absolute()
            .left(px(3.0))
            .top(px(BOX_SIZE / 2.0 - 1.0))
            .w(px(BOX_SIZE - 6.0))
            .h(px(2.0))
            .rounded_full()
            .bg(theme.accent)
            .into_any_element(),
        // 实心底上画一个白色对勾（短撇 + 长捺），与 Indeterminate 的横杠区分开。
        TriState::Checked => check_mark(theme.row_bg).into_any_element(),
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

/// 对勾笔迹：在 `BOX_SIZE` 见方的坐标系里画一条短撇 + 长捺，
/// 用 `gpui::canvas` 手工 `paint_path`（与分类图标同一套绘制路径）。
///
/// 颜色传勾选框实心底色（`theme.row_bg`），因此在强调色方块上呈白勾。
fn check_mark(color: gpui::Hsla) -> impl IntoElement {
    let s = BOX_SIZE;
    let stroke_w = (s / 7.0).max(1.5);
    gpui::canvas(
        move |bounds, _, _| bounds.origin,
        move |_bounds, origin, window, _| {
            let mut b = PathBuilder::stroke(px(stroke_w)).with_style(PathStyle::Stroke(StrokeOptions {
                line_width: stroke_w,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                miter_limit: 4.0,
            }));
            // 短撇：左下 → 谷底；长捺：谷底 → 右上。
            b.move_to(point(origin.x + px(s * 0.24), origin.y + px(s * 0.52)));
            b.line_to(point(origin.x + px(s * 0.42), origin.y + px(s * 0.70)));
            b.line_to(point(origin.x + px(s * 0.76), origin.y + px(s * 0.30)));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .left(px(0.0))
    .top(px(0.0))
    .size(px(s))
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
// 分类图标 / 程序图标（自绘线条，不引入任何图片资源）
// ---------------------------------------------------------------------------

/// 图标的设计坐标系是 16×16，绘制时按目标尺寸等比放大。
const ICON_UNIT: f32 = 16.0;

/// 五个分类各一个自绘线条图标（导航栏与列表行共用）。
///
/// - 系统垃圾：垃圾桶
/// - 应用缓存：分层方块
/// - 日志文件：带横线的文档
/// - 旧版本备份：带盖子的归档箱
/// - 临时文件：时钟
pub fn category_icon(cat: Category, theme: &Theme, size: f32) -> impl IntoElement {
    let color = theme.category_color(cat);
    icon_canvas(color, size, move |b, origin, s| {
        let pt = |x: f32, y: f32| point(origin.x + px(x * s), origin.y + px(y * s));
        match cat {
            // 垃圾桶
            Category::SystemJunk => {
                b.move_to(pt(3.6, 4.4));
                b.line_to(pt(12.4, 4.4));
                b.move_to(pt(6.2, 4.4));
                b.line_to(pt(6.2, 2.6));
                b.line_to(pt(9.8, 2.6));
                b.line_to(pt(9.8, 4.4));
                b.move_to(pt(5.0, 4.4));
                b.line_to(pt(5.9, 13.4));
                b.line_to(pt(10.1, 13.4));
                b.line_to(pt(11.0, 4.4));
                b.move_to(pt(6.9, 7.0));
                b.line_to(pt(7.1, 11.4));
                b.move_to(pt(9.1, 7.0));
                b.line_to(pt(8.9, 11.4));
            }
            // 分层方块
            Category::AppCache => {
                b.move_to(pt(8.0, 2.4));
                b.line_to(pt(13.4, 5.3));
                b.line_to(pt(8.0, 8.2));
                b.line_to(pt(2.6, 5.3));
                b.close();
                b.move_to(pt(2.6, 8.3));
                b.line_to(pt(8.0, 11.2));
                b.line_to(pt(13.4, 8.3));
                b.move_to(pt(2.6, 11.1));
                b.line_to(pt(8.0, 14.0));
                b.line_to(pt(13.4, 11.1));
            }
            // 文档
            Category::Logs => {
                b.move_to(pt(4.2, 2.2));
                b.line_to(pt(9.6, 2.2));
                b.line_to(pt(11.8, 4.4));
                b.line_to(pt(11.8, 13.8));
                b.line_to(pt(4.2, 13.8));
                b.close();
                b.move_to(pt(9.6, 2.2));
                b.line_to(pt(9.6, 4.4));
                b.line_to(pt(11.8, 4.4));
                b.move_to(pt(6.4, 7.0));
                b.line_to(pt(9.6, 7.0));
                b.move_to(pt(6.4, 9.6));
                b.line_to(pt(9.6, 9.6));
                b.move_to(pt(6.4, 12.2));
                b.line_to(pt(8.4, 12.2));
            }
            // 归档箱
            Category::OldVersions => {
                b.move_to(pt(2.4, 2.8));
                b.line_to(pt(13.6, 2.8));
                b.line_to(pt(13.6, 5.6));
                b.line_to(pt(2.4, 5.6));
                b.close();
                b.move_to(pt(3.8, 5.6));
                b.line_to(pt(3.8, 13.4));
                b.line_to(pt(12.2, 13.4));
                b.line_to(pt(12.2, 5.6));
                b.move_to(pt(6.4, 8.2));
                b.line_to(pt(9.6, 8.2));
            }
            // 时钟
            Category::Temp => {
                b.move_to(pt(8.0, 2.4));
                b.arc_to(
                    point(px(5.6 * s), px(5.6 * s)),
                    px(0.0),
                    false,
                    true,
                    pt(8.0, 13.6),
                );
                b.arc_to(
                    point(px(5.6 * s), px(5.6 * s)),
                    px(0.0),
                    false,
                    true,
                    pt(8.0, 2.4),
                );
                b.move_to(pt(8.0, 5.4));
                b.line_to(pt(8.0, 8.2));
                b.line_to(pt(10.4, 9.6));
            }
        }
    })
}

/// 导航栏「全部」行的小图标（2×2 方块）。
pub fn all_icon(theme: &Theme, size: f32) -> impl IntoElement {
    icon_canvas(theme.accent, size, move |b, origin, s| {
        let pt = |x: f32, y: f32| point(origin.x + px(x * s), origin.y + px(y * s));
        for (x, y) in [(3.0, 3.0), (9.4, 3.0), (3.0, 9.4), (9.4, 9.4)] {
            b.move_to(pt(x, y));
            b.line_to(pt(x + 3.6, y));
            b.line_to(pt(x + 3.6, y + 3.6));
            b.line_to(pt(x, y + 3.6));
            b.close();
        }
    })
}

/// 列表行前的图标。
///
/// 有程序图标引用时先画**占位**（分类色圆角方底 + 程序首字母）；真正从
/// exe 提取 16×16 位图是 `sr-core` 的事。没有程序图标时回落到分类线条图标。
pub fn row_icon(icon: &Option<IconRef>, cat: Category, theme: &Theme) -> impl IntoElement {
    match icon {
        Some(IconRef::AppIcon { exe_hint }) => {
            let color = theme.category_color(cat);
            let initial = exe_hint
                .chars()
                .next()
                .map(|c| c.to_ascii_uppercase())
                .unwrap_or('?');
            div()
                .flex_none()
                .size(px(ICON_SIZE))
                .rounded(px(4.0))
                .bg(color.opacity(0.16))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_color(color)
                        .text_size(px(ICON_SIZE * 0.62))
                        .child(SharedString::from(initial.to_string())),
                )
                .into_any_element()
        }
        None => category_icon(cat, theme, ICON_SIZE).into_any_element(),
    }
}

/// 共用的图标画布：`draw` 在 16×16 设计坐标系里描线，颜色统一由调用方给。
fn icon_canvas<F>(color: gpui::Hsla, size: f32, draw: F) -> impl IntoElement
where
    F: 'static + FnOnce(&mut PathBuilder, Point<Pixels>, f32),
{
    gpui::canvas(
        move |bounds, _, _| bounds.origin,
        move |_bounds, origin, window, _| {
            let mut builder = icon_brush(size);
            draw(&mut builder, origin, size / ICON_UNIT);
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(size))
}

/// 统一图标笔触：按设计稿 1.35/16 比例给线宽，圆头圆角。
fn icon_brush(size: f32) -> PathBuilder {
    let width = (size / ICON_UNIT * 1.35).max(1.0);
    PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
    }))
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
