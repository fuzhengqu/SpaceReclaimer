//! 自绘绘制原语 —— 三态勾选框、风险标记、截断文本。
//!
//! 这些是三个主题共用的**绘制**层，颜色全部来自 `Theme`，因此换主题
//! 不影响这里的一行逻辑。

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyView, App, AppContext, BorderStyle, Bounds, Context, Hsla, InteractiveElement, IntoElement,
    LineCap, LineJoin, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PathBuilder, PathStyle, Pixels, Point, Render, ScrollHandle, SharedString,
    StrokeOptions, Styled, Window, canvas, div, point, px, quad, size, transparent_black,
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
    tri_checkbox_tinted(state, theme, None)
}

/// 带整行强调底色的勾选框（L3 琥珀强调底色行用）。
///
/// `on_tint = Some(fg)` 时：未勾选框改用浅描边（在强调色底上可见），已勾选的实心
/// 方块改用 `fg`（深琥珀）底 + 浅勾（在强调色底上形成反差）。`None` 时与 [`tri_checkbox`] 一致。
pub fn tri_checkbox_tinted(state: TriState, theme: &Theme, on_tint: Option<gpui::Hsla>) -> impl IntoElement {
    let size = px(BOX_SIZE);
    let radius = px((theme.radius * 0.5).clamp(1.0, 4.0));
    let fill_accent = state.is_checked();
    let (bg, border) = match on_tint {
        Some(fg) => {
            if fill_accent {
                (fg, fg)
            } else {
                (gpui::hsla(0.0, 0.0, 1.0, 0.18), fg)
            }
        }
        None => {
            if fill_accent {
                (theme.accent, theme.accent)
            } else {
                (theme.row_bg, theme.text_faint)
            }
        }
    };
    // 勾/横杠的颜色随底色切换（见下）。
    let marker: gpui::AnyElement = match state {
        TriState::Unchecked => div().into_any_element(),
        TriState::Indeterminate => {
            let bar = on_tint.unwrap_or(theme.accent);
            div()
                .absolute()
                .left(px(3.0))
                .top(px(BOX_SIZE / 2.0 - 1.0))
                .w(px(BOX_SIZE - 6.0))
                .h(px(2.0))
                .rounded_full()
                .bg(bar)
                .into_any_element()
        }
        // 实心底上画一个对勾（短撇 + 长捺），与 Indeterminate 的横杠区分开。
        TriState::Checked => {
            // 深琥珀实心方块上画浅勾（底色），反差清晰。
            check_mark(theme.row_bg).into_any_element()
        }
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

/// 行尾风险标记（可指定底色上的前景色）。`color = None` 时同 [`risk_badge`]。
pub fn risk_badge_tinted(theme: &Theme, color: Option<gpui::Hsla>) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(14.0))
        .text_center()
        .text_color(color.unwrap_or(theme.warn))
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
    category_icon_tinted(cat, theme, size, theme.category_color(cat))
}

/// 分类线条图标（可指定颜色）：L3 强调底色行要跟随前景色时走这里。
pub fn category_icon_tinted(
    cat: Category,
    _theme: &Theme,
    size: f32,
    color: gpui::Hsla,
) -> impl IntoElement {
    icon_canvas(color, size, move |b, origin, s| {
        let pt = |x: f32, y: f32| point(origin.x + px(x * s), origin.y + px(y * s));
        // 13 个细分类共用一个「形状族」：按用途挑选最贴切的线条图标。
        match cat {
            // 垃圾桶：过期文件 / 系统文件 / 其他软件（兜底）
            Category::Obsolete | Category::System | Category::ThirdParty => {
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
            // 分层方块：AI Agent / 开发工具 / 办公协作
            Category::AiAgent | Category::DevTools | Category::OfficeCollab => {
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
            // 文档：驱动缓存 / 影音下载
            Category::DriverCache | Category::Media => {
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
            // 归档箱：老版本备份 / Win11 扩展
            Category::OldVersionBackup | Category::Win11 => {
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
            // 时钟：社交聊天 / 安全软件（用时钟占位，保持形状族简单）
            Category::ChatOffice | Category::Security => {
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
            // 地球/浏览器：浏览器
            Category::Browser => {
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
                b.move_to(pt(2.6, 8.0));
                b.line_to(pt(13.4, 8.0));
                b.move_to(pt(8.0, 2.4));
                b.line_to(pt(8.0, 13.6));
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
    row_icon_tinted(icon, cat, theme, None)
}

/// 列表行前图标（可指定整行强调底色上的前景色）。
///
/// `on_tint = Some(fg)` 时（L3 强调色行），程序图标占位底改用半透明浅色、
/// 首字母与线条图标改用 `fg`（深琥珀），在强调色底上保持可读。`None` 时同 [`row_icon`]。
pub fn row_icon_tinted(
    icon: &Option<IconRef>,
    cat: Category,
    theme: &Theme,
    on_tint: Option<gpui::Hsla>,
) -> impl IntoElement {
    match icon {
        Some(IconRef::AppIcon { exe_hint }) => {
            let color = on_tint.unwrap_or_else(|| theme.category_color(cat));
            let plate = match on_tint {
                Some(_) => gpui::hsla(0.0, 0.0, 1.0, 0.22),
                None => theme.category_color(cat).opacity(0.16),
            };
            let initial = exe_hint
                .chars()
                .next()
                .map(|c| c.to_ascii_uppercase())
                .unwrap_or('?');
            div()
                .flex_none()
                .size(px(ICON_SIZE))
                .rounded(px(4.0))
                .bg(plate)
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
        None => match on_tint {
            Some(fg) => category_icon_tinted(cat, theme, ICON_SIZE, fg).into_any_element(),
            None => category_icon(cat, theme, ICON_SIZE).into_any_element(),
        },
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
/// 细条宽度：指针在滚动区内但不在滚动条列上时的静默态。
const SCROLLBAR_THIN_W: f32 = 3.0;
/// 粗条宽度：指针在滚动条列上、按在滑块上或正在拖动时。
const SCROLLBAR_THICK_W: f32 = 6.0;
/// 滑块与滚动区右边缘的间距。
const SCROLLBAR_RIGHT: f32 = 2.0;
/// 滑块最小高度：短胶囊，不随视口比例拉成一条细缝。
pub const SCROLLBAR_MIN_H: f32 = 28.0;
/// 滑块最大高度：内容再短滑块也只有这么长。
pub const SCROLLBAR_MAX_H: f32 = 56.0;
/// 滑块最大高度占可见高度的比例（可见区很矮时按比例收缩，不顶满）。
pub const SCROLLBAR_MAX_RATIO: f32 = 0.28;

/// 滚动条的三种视觉状态（每帧由指针位置与拖动状态推导，不保留额外动画状态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarVisual {
    /// 指针不在滚动区内且未拖动：完全不绘制。
    Hidden,
    /// 指针在滚动区内但不在滚动条列上：细的半透明灰条。
    Thin,
    /// 指针在滚动条列上、按在滑块上或正在拖动：粗的深色短胶囊。
    ///
    /// 拖动中即使指针移出滚动区也保持粗条（`dragging` 优先）。
    Thick,
}

impl ScrollbarVisual {
    /// 由 `(area_hovered, column_hovered, dragging)` 推导视觉状态。
    pub fn derive(area_hovered: bool, column_hovered: bool, dragging: bool) -> Self {
        if dragging || column_hovered {
            Self::Thick
        } else if area_hovered {
            Self::Thin
        } else {
            Self::Hidden
        }
    }

    /// 滑块宽度（px）；`Hidden` 不绘制，返回 `None`。
    pub fn width(self) -> Option<f32> {
        match self {
            Self::Hidden => None,
            Self::Thin => Some(SCROLLBAR_THIN_W),
            Self::Thick => Some(SCROLLBAR_THICK_W),
        }
    }
}

/// 一个滚动区的滚动句柄 + 自绘滚动条跨帧状态（拖动抓取点 / 指针悬停）。
///
/// 由调用方（`AppView`）持有，每帧传给滚动区（[`handle`](Self::handle)）与
/// [`v_scrollbar`]；`Clone` 共享同一份底层状态。
#[derive(Clone)]
pub struct ScrollControl {
    handle: ScrollHandle,
    /// `Some(grab)` 表示正在拖动滑块，值是按下时鼠标相对滑块顶部的偏移（px）。
    grab: Rc<Cell<Option<Pixels>>>,
    /// 指针当前是否在滚动区内容区内（由滚动区容器的 `on_hover` 回调写入）。
    area_hovered: Rc<Cell<bool>>,
    /// 指针当前是否在右侧滚动条列上（由 [`v_scrollbar`] 的鼠标事件维护）。
    column_hovered: Rc<Cell<bool>>,
}

impl ScrollControl {
    pub fn new() -> Self {
        Self {
            handle: ScrollHandle::new(),
            grab: Rc::new(Cell::new(None)),
            area_hovered: Rc::new(Cell::new(false)),
            column_hovered: Rc::new(Cell::new(false)),
        }
    }

    /// 传给 `overflow_y_scroll` 容器的 `.track_scroll(...)`。
    pub fn handle(&self) -> &ScrollHandle {
        &self.handle
    }

    /// 由滚动区容器的 `on_hover` 回调写入：指针进入 / 离开整个滚动区。
    pub fn set_area_hovered(&self, hovered: bool) {
        self.area_hovered.set(hovered);
    }

    /// 当前是否正在拖动滑块。
    pub fn is_dragging(&self) -> bool {
        self.grab.get().is_some()
    }

    /// 当前应采用的滚动条视觉状态。
    pub fn visual(&self) -> ScrollbarVisual {
        ScrollbarVisual::derive(
            self.area_hovered.get(),
            self.column_hovered.get(),
            self.grab.get().is_some(),
        )
    }
}

impl Default for ScrollControl {
    fn default() -> Self {
        Self::new()
    }
}

/// 滑块高度的取值范围 `(min, max)`（px），由可见高度决定。
///
/// - 下限 [`SCROLLBAR_MIN_H`]（28px），可见区不足 28px 时退化为可见高度；
/// - 上限取 [`SCROLLBAR_MAX_H`]（56px）与 `可见高度 × SCROLLBAR_MAX_RATIO`
///   （28%）中的较小者，且不低于下限。
///
/// 两个滚动条出现位置（细条 / 粗条）和拖动命中测试共用同一组常量，
/// 滑块长度不随视口比例被拉长。
pub fn thumb_height_range(viewport_h: f32) -> (f32, f32) {
    if !viewport_h.is_finite() || viewport_h <= 0.0 {
        return (0.0, 0.0);
    }
    let lo = SCROLLBAR_MIN_H.min(viewport_h);
    let hi = (viewport_h * SCROLLBAR_MAX_RATIO)
        .min(SCROLLBAR_MAX_H)
        .min(viewport_h)
        .max(lo);
    (lo, hi)
}

/// 由滚动区几何计算滑块的 `(top, height)`（相对滚动区顶部，px）。
///
/// 返回 `None` 表示不需要滚动条（没有内容溢出或尺寸尚未布局）。
///
/// - `viewport_h`：滚动区可见高度；
/// - `max_offset`：`ScrollHandle::max_offset().y`（正值，最大可滚动距离）；
/// - `scroll_offset_y`：`ScrollHandle::offset().y`（向下滚动为负）。
///
/// 滑块是固定范围内的短胶囊：按「可见高度 / 内容总高」比例算出的高度
/// 夹在 [`thumb_height_range`] 的 `[min, max]` 内，不再随视口比例拉长；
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
    let (lo, hi) = thumb_height_range(viewport_h);
    let total = viewport_h + max_offset;
    let thumb_h = (viewport_h * viewport_h / total).clamp(lo, hi);
    let travel = viewport_h - thumb_h;
    Some((travel * fraction, thumb_h))
}

/// 一条竖直滚动条：三态显示 + 拖动 + 点击轨道定位。
///
/// 调用方把它放进 `relative()` 容器里，绝对定位覆盖在滚动区右侧（列宽
/// [`SCROLLBAR_GUTTER`]），并与 `overflow_y_scroll` + `.track_scroll(handle)` 配对；
/// 滚动区容器的 `on_hover` 回调需把悬停状态写回 [`ScrollControl::set_area_hovered`]。
///
/// 视觉状态每帧在 paint 中推导（[`ScrollbarVisual`]）：
/// - 指针不在滚动区内且未拖动：不绘制（不占视觉空间）；
/// - 指针进入滚动区：细的 3px 半透明灰条；
/// - 指针移到右侧滚动条列上 / 按在滑块上 / 正在拖动：6px 深色短胶囊。
///
/// 不画整列悬停底色，也不画轨道填充；滑块长度恒在 [`thumb_height_range`] 内。
/// 滑块几何每帧从 `scroll_handle` 实时读取：`max_offset <= 0` 时既不绘制也不响应；
/// 拖动 / 点击轨道通过 `window.on_mouse_event` 写回 `scroll_handle` 并触发重绘。
pub fn v_scrollbar(theme: &Theme, scroll: &ScrollControl) -> impl IntoElement {
    let handle = scroll.handle.clone();
    let grab = scroll.grab.clone();
    let area_hovered = scroll.area_hovered.clone();
    let column_hovered = scroll.column_hovered.clone();
    let thin_color = theme.text_faint.opacity(0.45);
    let thick_color = theme.text_muted;

    div()
        .absolute()
        .top_0()
        .right_0()
        .w(px(SCROLLBAR_GUTTER))
        .h_full()
        // 挡住滚动条列下方的行点击，但放行滚轮（滚轮仍由滚动区处理）。
        .block_mouse_except_scroll()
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
                        // 内容不溢出：清掉列悬停 / 抓取残留（paint 里不发 notify，避免空转）。
                        column_hovered.set(false);
                        grab.set(None);
                        return;
                    };

                    let visual = ScrollbarVisual::derive(
                        area_hovered.get(),
                        column_hovered.get(),
                        grab.get().is_some(),
                    );
                    if let Some(thumb_w) = visual.width() {
                        let color = match visual {
                            ScrollbarVisual::Thin => thin_color,
                            _ => thick_color,
                        };
                        let thumb = Bounds {
                            origin: point(
                                bounds.origin.x + bounds.size.width
                                    - px(SCROLLBAR_RIGHT + thumb_w),
                                bounds.origin.y + px(thumb_top),
                            ),
                            size: size(px(thumb_w), px(thumb_h)),
                        };
                        window.paint_quad(quad(
                            thumb,
                            px(thumb_w * 0.5),
                            color,
                            px(0.0),
                            transparent_black(),
                            BorderStyle::Solid,
                        ));
                    }

                    // 事件监听只存活到下一帧：每次 paint 都要重新注册。
                    // `current_view` 只能在 paint/prepaint 阶段取，先取出再移入回调。
                    let view = window.current_view();

                    // 按下：滑块上 → 记录抓取点；轨道上 → 滑块中心跳到点击处。
                    window.on_mouse_event({
                        let handle = handle.clone();
                        let grab = grab.clone();
                        let column_hovered = column_hovered.clone();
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
                                column_hovered.set(true);
                                cx.notify(view);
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
                            column_hovered.set(true);
                            cx.notify(view);
                        }
                    });

                    // 松开：结束拖动（不校验位置，窗口外松开也能复位），并刷新列悬停。
                    window.on_mouse_event({
                        let grab = grab.clone();
                        let column_hovered = column_hovered.clone();
                        move |ev: &MouseUpEvent, _, _, cx| {
                            let was_dragging = grab.replace(None).is_some();
                            let over_column = bounds.contains(&ev.position);
                            let hover_changed = column_hovered.replace(over_column) != over_column;
                            if was_dragging || hover_changed {
                                cx.notify(view);
                            }
                        }
                    });

                    // 移动：先刷新列悬停；未按键的移动在离开抓取时结束拖动；
                    // 拖动中把鼠标 y 映射为滚动偏移并写回句柄（拖出滚动区仍保持粗条）。
                    window.on_mouse_event({
                        let handle = handle.clone();
                        let grab = grab.clone();
                        let column_hovered = column_hovered.clone();
                        move |ev: &MouseMoveEvent, _, _, cx| {
                            let over_column = bounds.contains(&ev.position);
                            let mut dirty = column_hovered.replace(over_column) != over_column;
                            if !ev.dragging() {
                                if grab.replace(None).is_some() {
                                    dirty = true;
                                }
                                if dirty {
                                    cx.notify(view);
                                }
                                return;
                            }
                            let Some(offset_px) = grab.get() else {
                                if dirty {
                                    cx.notify(view);
                                }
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
                                cx.notify(view);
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

                    // 指针离开窗口：列悬停随之清零（不依赖下一次 MouseMove）。
                    window.on_mouse_event({
                        let column_hovered = column_hovered.clone();
                        move |_: &MouseExitEvent, _, _, cx| {
                            if column_hovered.replace(false) {
                                cx.notify(view);
                            }
                        }
                    });
                },
            )
            .size_full(),
        )
}

// ---------------------------------------------------------------------------
// 文本提示气泡（悬停显示被截断文本的完整内容）
// ---------------------------------------------------------------------------

/// 气泡最大宽度：内容超过后自动换行。
const TOOLTIP_MAX_W: f32 = 360.0;

/// 轻量文本提示气泡。
///
/// gpui 的 `.tooltip(...)` 以弹层方式绘制本视图并自动避让窗口边缘；布局按
/// `AvailableSpace::min_size()` 测量，因此气泡自己约束宽高（`max_w` + 换行）。
/// 用于「行名 / 详情标题」这类被单行截断的文本：悬停时显示完整内容。
#[derive(Clone)]
pub struct TextTooltip {
    text: SharedString,
    bg: Hsla,
    border: Hsla,
    fg: Hsla,
}

impl TextTooltip {
    pub fn new(text: impl Into<SharedString>, theme: &Theme) -> Self {
        Self {
            text: text.into(),
            bg: theme.text,
            border: theme.text_muted,
            fg: theme.row_bg,
        }
    }
}

impl Render for TextTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(TOOLTIP_MAX_W))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .bg(self.bg)
            .border_1()
            .border_color(self.border)
            .text_size(px(12.0))
            .line_height(px(12.0 * 1.45))
            .text_color(self.fg)
            .whitespace_normal()
            .child(self.text.clone())
    }
}

/// 构造 `.tooltip(...)` 用的回调：悬停时显示 `text` 的完整内容。
///
/// 用法：`.id("...").tooltip(text_tooltip(text, theme))`。
pub fn text_tooltip(
    text: impl Into<SharedString>,
    theme: &Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let tip = TextTooltip::new(text, theme);
    move |_window, cx| cx.new(|_| tip.clone()).into()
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
    fn thumb_height_range_is_short_capsule() {
        // 常规视口：下限 28、上限 56。
        assert_eq!(thumb_height_range(300.0), (28.0, 56.0));
        // 视口较矮：上限按 28% 收缩，但不低于下限。
        assert_eq!(thumb_height_range(100.0), (28.0, 28.0));
        assert_eq!(thumb_height_range(60.0), (28.0, 28.0));
        // 视口极矮：退化为可见高度。
        assert_eq!(thumb_height_range(20.0), (20.0, 20.0));
        // 非法输入。
        assert_eq!(thumb_height_range(0.0), (0.0, 0.0));
        assert_eq!(thumb_height_range(-5.0), (0.0, 0.0));
        assert_eq!(thumb_height_range(f32::NAN), (0.0, 0.0));
    }

    #[test]
    fn thumb_height_is_proportional_inside_range() {
        // 可视 300 / 可滚动 2000（内容总高 2300）：比例高 = 300² / 2300 ≈ 39.13，落在 [28, 56] 内。
        let (top, h) = scrollbar_thumb(300.0, 2000.0, 0.0).unwrap();
        assert!((h - 300.0 * 300.0 / 2300.0).abs() < 1e-3);
        assert!(top.abs() < 1e-4);
        // 可视 300 / 可滚动 10：比例高 290 远超上限 → 固定 56，不会被拉成长条。
        let (_, h) = scrollbar_thumb(300.0, 10.0, 0.0).unwrap();
        assert_eq!(h, 56.0);
        // 可视 800 / 可滚动 200：上限仍为 56。
        let (_, h) = scrollbar_thumb(800.0, 200.0, 0.0).unwrap();
        assert_eq!(h, 56.0);
    }

    #[test]
    fn thumb_has_minimum_height_and_tracks_progress() {
        // 长内容：比例高 < 下限 → 固定 28。
        let (top_start, h) = scrollbar_thumb(300.0, 10_000.0, 0.0).unwrap();
        assert_eq!(h, 28.0);
        assert_eq!(top_start, 0.0);

        let (top_half, _) = scrollbar_thumb(300.0, 10_000.0, -5_000.0).unwrap();
        assert!((top_half - (300.0 - 28.0) * 0.5).abs() < 1e-3);

        let (top_end, _) = scrollbar_thumb(300.0, 10_000.0, -10_000.0).unwrap();
        assert!((top_end - (300.0 - 28.0)).abs() < 1e-3);
    }

    #[test]
    fn thumb_offset_is_clamped() {
        let (top_lo, _) = scrollbar_thumb(300.0, 10_000.0, 500.0).unwrap();
        assert_eq!(top_lo, 0.0);
        let (top_hi, _) = scrollbar_thumb(300.0, 10_000.0, -20_000.0).unwrap();
        assert!((top_hi - (300.0 - 28.0)).abs() < 1e-3);
    }

    #[test]
    fn tiny_viewport_clamps_thumb_height() {
        let (top, h) = scrollbar_thumb(20.0, 100.0, -50.0).unwrap();
        assert_eq!(h, 20.0);
        assert_eq!(top, 0.0);
    }

    #[test]
    fn visual_state_is_derived_from_hover_and_drag() {
        // 指针不在滚动区：隐藏。
        assert_eq!(ScrollbarVisual::derive(false, false, false), ScrollbarVisual::Hidden);
        // 指针在滚动区但不在滚动条列：细条。
        assert_eq!(ScrollbarVisual::derive(true, false, false), ScrollbarVisual::Thin);
        // 指针在滚动条列上：粗条。
        assert_eq!(ScrollbarVisual::derive(true, true, false), ScrollbarVisual::Thick);
        // 拖动中拖出滚动区（area / column 都为 false）：仍保持粗条。
        assert_eq!(ScrollbarVisual::derive(false, false, true), ScrollbarVisual::Thick);
        // 宽度：隐藏不画，细 3px，粗 6px。
        assert_eq!(ScrollbarVisual::Hidden.width(), None);
        assert_eq!(ScrollbarVisual::Thin.width(), Some(SCROLLBAR_THIN_W));
        assert_eq!(ScrollbarVisual::Thick.width(), Some(SCROLLBAR_THICK_W));
        const {
            assert!(SCROLLBAR_THIN_W < SCROLLBAR_THICK_W);
            assert!(SCROLLBAR_MIN_H <= SCROLLBAR_MAX_H);
        }
    }

    #[test]
    fn control_starts_hidden_and_tracks_area_hover() {
        let control = ScrollControl::new();
        assert_eq!(control.visual(), ScrollbarVisual::Hidden);
        assert!(!control.is_dragging());
        control.set_area_hovered(true);
        assert_eq!(control.visual(), ScrollbarVisual::Thin);
        // 克隆共享同一份状态。
        let clone = control.clone();
        clone.set_area_hovered(false);
        assert_eq!(control.visual(), ScrollbarVisual::Hidden);
    }
}
