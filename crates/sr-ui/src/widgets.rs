//! 自绘绘制原语 —— 三态勾选框、风险标记、截断文本。
//!
//! 这些是三个主题共用的**绘制**层，颜色全部来自 `Theme`，因此换主题
//! 不影响这里的一行逻辑。

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    BorderStyle, Bounds, InteractiveElement, IntoElement, LineCap, LineJoin, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, PathBuilder, PathStyle, Pixels,
    Point, ScrollHandle, SharedString, StrokeOptions, Styled, canvas, div, point, px, quad, size,
    transparent_black,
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
// 滚动条（gpui 不内建，自绘轨道 + 滑块 + 拖动）
// ---------------------------------------------------------------------------

/// 滚动条列的宽度（覆盖在滚动区右侧的留白带，也是鼠标命中区宽度）。
pub const SCROLLBAR_GUTTER: f32 = 10.0;
/// 滑块宽度。
const SCROLLBAR_THUMB_W: f32 = 6.0;
/// 滑块与滚动区右边缘的间距。
const SCROLLBAR_RIGHT: f32 = 2.0;
/// 滑块最小高度（内容再长也不缩成一条缝）。
const SCROLLBAR_MIN_H: f32 = 30.0;

/// 一个滚动区的滚动句柄 + 自绘滚动条跨帧拖动状态。
///
/// 由调用方（`AppView`）持有，每帧传给滚动区（[`handle`](Self::handle)）与
/// [`v_scrollbar`]；`Clone` 共享同一份底层状态。
#[derive(Clone)]
pub struct ScrollControl {
    handle: ScrollHandle,
    /// `Some(grab)` 表示正在拖动滑块，值是按下时鼠标相对滑块顶部的偏移（px）。
    grab: Rc<Cell<Option<Pixels>>>,
}

impl ScrollControl {
    pub fn new() -> Self {
        Self {
            handle: ScrollHandle::new(),
            grab: Rc::new(Cell::new(None)),
        }
    }

    /// 传给 `overflow_y_scroll` 容器的 `.track_scroll(...)`。
    pub fn handle(&self) -> &ScrollHandle {
        &self.handle
    }
}

impl Default for ScrollControl {
    fn default() -> Self {
        Self::new()
    }
}

/// 由滚动区几何计算滑块的 `(top, height)`（相对滚动区顶部，px）。
///
/// 返回 `None` 表示不需要滚动条（没有内容溢出或尺寸尚未布局）。
///
/// - `viewport_h`：滚动区可见高度；
/// - `max_offset`：`ScrollHandle::max_offset().y`（正值，最大可滚动距离）；
/// - `scroll_offset_y`：`ScrollHandle::offset().y`（向下滚动为负）。
///
/// 滑块高度与「可见高度 / 内容总高」成正比，最矮 [`SCROLLBAR_MIN_H`] 且不超过可见区；
/// 滑块在剩余行程内按滚动进度线性移动，偏移越界时夹在两端。
pub fn scrollbar_thumb(viewport_h: f32, max_offset: f32, scroll_offset_y: f32) -> Option<(f32, f32)> {
    if !viewport_h.is_finite() || !max_offset.is_finite() || viewport_h <= 0.0 || max_offset <= 0.0 {
        return None;
    }
    let fraction = if scroll_offset_y.is_finite() {
        (-scroll_offset_y / max_offset).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let total = viewport_h + max_offset;
    let thumb_h = (viewport_h * viewport_h / total)
        .max(SCROLLBAR_MIN_H)
        .min(viewport_h);
    let travel = viewport_h - thumb_h;
    Some((travel * fraction, thumb_h))
}

/// 一条竖直滚动条：轨道高亮 + 滑块绘制 + 拖动 + 点击轨道定位。
///
/// 调用方把它放进 `relative()` 容器里，绝对定位覆盖在滚动区右侧（列宽
/// [`SCROLLBAR_GUTTER`]），并与 `overflow_y_scroll` + `.track_scroll(handle)` 配对。
/// 滑块几何每帧从 `scroll_handle` 实时读取：`max_offset <= 0` 时既不绘制也不响应；
/// 拖动 / 点击轨道通过 `window.on_mouse_event` 写回 `scroll_handle` 并触发重绘。
pub fn v_scrollbar(theme: &Theme, scroll: &ScrollControl) -> impl IntoElement {
    let handle = scroll.handle.clone();
    let grab = scroll.grab.clone();
    let thumb_color = theme.text_faint;
    let hover_track = theme.text_faint.opacity(0.18);

    div()
        .absolute()
        .top_0()
        .right_0()
        .w(px(SCROLLBAR_GUTTER))
        .h_full()
        // 挡住滚动条列下方的行点击，但放行滚轮（滚轮仍由滚动区处理）。
        .block_mouse_except_scroll()
        .hover(move |s| s.bg(hover_track))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _cx| {
                    let viewport_h = f32::from(bounds.size.height);
                    let Some((thumb_top, thumb_h)) = scrollbar_thumb(
                        viewport_h,
                        f32::from(handle.max_offset().y),
                        f32::from(handle.offset().y),
                    ) else {
                        return;
                    };

                    let thumb = Bounds {
                        origin: point(
                            bounds.origin.x + bounds.size.width
                                - px(SCROLLBAR_RIGHT + SCROLLBAR_THUMB_W),
                            bounds.origin.y + px(thumb_top),
                        ),
                        size: size(px(SCROLLBAR_THUMB_W), px(thumb_h)),
                    };
                    window.paint_quad(quad(
                        thumb,
                        px(SCROLLBAR_THUMB_W * 0.5),
                        thumb_color,
                        px(0.0),
                        transparent_black(),
                        BorderStyle::Solid,
                    ));

                    // 事件监听只存活到下一帧：每次 paint 都要重新注册。
                    // `current_view` 只能在 paint/prepaint 阶段取，先取出再移入回调。
                    let view = window.current_view();

                    // 按下：滑块上 → 记录抓取点；轨道上 → 滑块中心跳到点击处。
                    window.on_mouse_event({
                        let handle = handle.clone();
                        let grab = grab.clone();
                        move |ev: &MouseDownEvent, _, _, cx| {
                            if ev.button != MouseButton::Left || !bounds.contains(&ev.position) {
                                return;
                            }
                            let viewport_h = f32::from(bounds.size.height);
                            let max_offset = f32::from(handle.max_offset().y);
                            let Some((thumb_top, thumb_h)) = scrollbar_thumb(
                                viewport_h,
                                max_offset,
                                f32::from(handle.offset().y),
                            ) else {
                                return;
                            };
                            let local_y = f32::from(ev.position.y - bounds.origin.y);
                            let travel = viewport_h - thumb_h;
                            if local_y >= thumb_top && local_y <= thumb_top + thumb_h {
                                grab.set(Some(px(local_y - thumb_top)));
                                return;
                            }
                            if travel <= 0.0 {
                                return;
                            }
                            let target_top = (local_y - thumb_h * 0.5).clamp(0.0, travel);
                            let fraction = target_top / travel;
                            handle.set_offset(point(px(0.0), px(-(fraction * max_offset))));
                            // 点击后直接把抓取点设在滑块中心，按住拖动可无缝接续。
                            grab.set(Some(px(thumb_h * 0.5)));
                            cx.notify(view);
                        }
                    });

                    // 松开：结束拖动（不校验位置，窗口外松开也能复位）。
                    window.on_mouse_event({
                        let grab = grab.clone();
                        move |_: &MouseUpEvent, _, _, _| {
                            grab.set(None);
                        }
                    });

                    // 拖动：把鼠标 y 映射为滚动偏移并写回句柄。
                    window.on_mouse_event({
                        let handle = handle.clone();
                        let grab = grab.clone();
                        move |ev: &MouseMoveEvent, _, _, cx| {
                            if !ev.dragging() {
                                grab.set(None);
                                return;
                            }
                            let Some(offset_px) = grab.get() else {
                                return;
                            };
                            let viewport_h = f32::from(bounds.size.height);
                            let max_offset = f32::from(handle.max_offset().y);
                            let Some((_, thumb_h)) = scrollbar_thumb(
                                viewport_h,
                                max_offset,
                                f32::from(handle.offset().y),
                            ) else {
                                grab.set(None);
                                return;
                            };
                            let travel = viewport_h - thumb_h;
                            if travel <= 0.0 {
                                return;
                            }
                            let local_y = f32::from(ev.position.y - bounds.origin.y);
                            let top = (local_y - f32::from(offset_px)).clamp(0.0, travel);
                            let fraction = top / travel;
                            handle.set_offset(point(px(0.0), px(-(fraction * max_offset))));
                            cx.notify(view);
                        }
                    });
                },
            )
            .size_full(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_overflow_hides_scrollbar() {
        assert_eq!(scrollbar_thumb(200.0, 0.0, 0.0), None);
        assert_eq!(scrollbar_thumb(200.0, -1.0, 0.0), None);
        assert_eq!(scrollbar_thumb(0.0, 100.0, 0.0), None);
        assert_eq!(scrollbar_thumb(200.0, f32::NAN, 0.0), None);
        assert_eq!(scrollbar_thumb(f32::NAN, 100.0, 0.0), None);
    }

    #[test]
    fn thumb_proportional_to_viewport() {
        // 可视 100 / 可滚动 200（内容总高 300）：滑块高 = 100² / 300
        let (top, h) = scrollbar_thumb(100.0, 200.0, 0.0).unwrap();
        assert!((h - 100.0 * 100.0 / 300.0).abs() < 1e-4);
        assert!(top.abs() < 1e-4);
    }

    #[test]
    fn thumb_has_minimum_height_and_tracks_progress() {
        let (top_start, h) = scrollbar_thumb(200.0, 10_000.0, 0.0).unwrap();
        assert_eq!(h, 30.0);
        assert_eq!(top_start, 0.0);

        let (top_half, _) = scrollbar_thumb(200.0, 10_000.0, -5_000.0).unwrap();
        assert!((top_half - (200.0 - 30.0) * 0.5).abs() < 1e-3);

        let (top_end, _) = scrollbar_thumb(200.0, 10_000.0, -10_000.0).unwrap();
        assert!((top_end - (200.0 - 30.0)).abs() < 1e-3);
    }

    #[test]
    fn thumb_offset_is_clamped() {
        let (top_lo, _) = scrollbar_thumb(200.0, 10_000.0, 500.0).unwrap();
        assert_eq!(top_lo, 0.0);
        let (top_hi, _) = scrollbar_thumb(200.0, 10_000.0, -20_000.0).unwrap();
        assert!((top_hi - 170.0).abs() < 1e-3);
    }

    #[test]
    fn tiny_viewport_clamps_thumb_height() {
        let (top, h) = scrollbar_thumb(20.0, 100.0, -50.0).unwrap();
        assert_eq!(h, 20.0);
        assert_eq!(top, 0.0);
    }
}
