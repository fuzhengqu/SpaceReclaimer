//! 中间规则列表 —— 自绘行 + 自绘滚动条。
//!
//! 设计要点：
//! - **界面密度**：行高、字号、留白全部来自 `Theme`（32px 行高 / 13px 字号）。
//! - **长文本不撑破布局**：标题与路径都用 `text_ellipsis` +
//!   `overflow_hidden` 截断，长标题只影响这一格。
//! - **逐项说明**：每行都有勾选框、风险标记、大小、文件数，
//!   点击行在右侧详情面板显示「产生原因 / 清理影响」。
//!
//! **滚动**：`body` 是 `overflow_y_scroll` 容器（`.track_scroll(handle)`），
//! 渲染**当前筛选下的全部行**，鼠标滚轮可驱动。gpui 不内建滚动条，
//! 右侧叠加 [`v_scrollbar`] 自绘轨道 + 滑块（可拖动 / 点击轨道定位）；
//! 内容不溢出（`max_offset <= 0`）时自动隐藏。
//! 规则量级（百级）很小，全量渲染无性能顾虑 —— 不做「只渲染可见行」的
//! 虚拟化截断，否则内容永远塞得进可见区、滚动条永不出现。

use gpui::{Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px};
use crate::i18n::t;
use crate::types::AppState;

use crate::app_view::AppView;
use crate::theme::{LIST_MIN_W, Theme};
use crate::widgets::{
    BOX_SIZE, ICON_SIZE, SCROLLBAR_GUTTER, ScrollControl, numeric_cell, risk_badge_tinted,
    row_icon_tinted, text_tooltip, tri_checkbox_tinted, v_scrollbar,
};

/// 大小列宽（右对齐）。
const SIZE_COL_W: f32 = 78.0;
/// 文件数列宽（右对齐）。
const COUNT_COL_W: f32 = 68.0;

pub fn rule_list(
    state: &AppState,
    theme: &Theme,
    scroll: &ScrollControl,
    remembered_auto: &std::collections::HashSet<String>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;
    let visible = state.visible_indices();
    let rows = visible.len();

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .h(px(30.0))
        // 右侧多留出滚动条列，表头列宽与行内容对齐。
        .pl(px(theme.row_pad_x))
        .pr(px(theme.row_pad_x + SCROLLBAR_GUTTER))
        .flex_none()
        .border_b_1()
        .border_color(theme.border_weak)
        .text_size(px(theme.font_small))
        .text_color(theme.text_faint)
        .child(div().w(px(BOX_SIZE)).flex_none())
        .child(div().w(px(ICON_SIZE)).flex_none())
        .child(div().w(px(14.0)).flex_none())
        .child(div().flex_1().child(t(lang, "list.column.name")))
        .child(numeric_cell(t(lang, "list.column.size"), SIZE_COL_W, theme, theme.text_faint))
        .child(numeric_cell(t(lang, "list.column.count"), COUNT_COL_W, theme, theme.text_faint));

    let mut body = div()
        .id("rule-list-body")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .track_scroll(scroll.handle())
        // 右侧让出一条滚动条列，行内容不会被滑块盖住。
        .pr(px(SCROLLBAR_GUTTER));

    if rows == 0 {
        body = body.child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme.text_faint)
                .child(t(lang, "list.empty")),
        );
    } else {
        for &idx in visible.iter() {
            body = body.child(row(state, theme, idx, remembered_auto, cx));
        }
    }

    // 指针进入 / 离开整个滚动区（含滚动条列）：写回悬停状态，驱动滚动条三态显示。
    let area_control = ScrollControl::clone(scroll);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(LIST_MIN_W))
        .h_full()
        .bg(theme.list_bg)
        .child(header)
        .child(
            // 滚动区与自绘滚动条叠放在同一 relative 容器里（只覆盖 body，不盖表头）。
            div()
                .id("rule-list-area")
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .on_hover(cx.listener(move |_this, hovered: &bool, _window, cx| {
                    area_control.set_area_hovered(*hovered);
                    cx.notify();
                }))
                .child(body)
                .child(v_scrollbar(theme, scroll)),
        )
}

/// 一行规则。
fn row(
    state: &AppState,
    theme: &Theme,
    idx: usize,
    remembered_auto: &std::collections::HashSet<String>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let r = &state.rules[idx];
    let focused = state.focused == Some(idx);
    let row_h = theme.line_height + theme.row_pad_y * 2.0;
    // 整行强调底色（Dism++ 风格）：**只有 L3** 给琥珀黄底 + 深字，
    // L0/L1/L2 一律走素净的 `row_bg`（连原来的 3px 绿/琥珀色带也去掉）。
    let tint = theme.row_tint(r.level);
    let bg = match tint {
        Some(c) => c,
        None if focused => theme.row_selected,
        None => theme.row_bg,
    };
    let fg = match tint {
        Some(_) => theme.row_tint_fg(),
        None => theme.text,
    };
    let muted_fg = match tint {
        Some(_) => theme.row_tint_fg_muted(),
        None => theme.text_muted,
    };
    let faint_fg = match tint {
        Some(_) => theme.row_tint_fg_muted(),
        None => theme.text_faint,
    };
    let title = r.title.clone();
    let checked = r.checked;
    let risky = r.risky;
    let size_label = r.size_label();
    let count_label = format!("{}", r.item_count);
    // 命中持久记忆的 L3：扫描后自动勾上，用一个小标注提示「这是按记忆选的」。
    let remembered_auto = tint.is_some() && checked.is_checked() && remembered_auto.contains(&r.id);
    let auto_tag = t(state.lang, "list.remembered_auto");

    div()
        .id(("rule-row", idx))
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        // 卡片主题：行间留白 + 圆角 + 轻微描边
        .when(theme.row_gap > 0.0, |d| {
            d.mx(px(theme.row_pad_x * 0.5))
                .my(px(theme.row_gap * 0.5))
                .rounded(px(theme.radius))
                .border_1()
                .border_color(match tint {
                    Some(c) => c,
                    None => theme.border_weak,
                })
        })
        .when(theme.row_gap == 0.0, |d| {
            d.border_b_1().border_color(theme.border_weak)
        })
        .h(px(row_h))
        .w_full()
        .px(px(theme.row_pad_x))
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        // 强调色行悬停保持强调色（略亮一点），避免悬停把底色洗掉。
        .hover(move |s| match tint {
            Some(c) => s.bg(c.opacity(0.88)),
            None => s.bg(theme.row_hover),
        })
        .on_click(cx.listener(move |this, _, _, cx| this.focus_row(idx, cx)))
        // 勾选框（点它 = 切换勾选，不改变详情焦点）
        .child(
            div()
                .id(("rule-check", idx))
                .flex_none()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_row(idx, cx);
                }))
                .child(tri_checkbox_tinted(checked, theme, tint.map(|_| fg))),
        )
        // 行前图标：程序图标占位 / 分类线条图标
        .child(row_icon_tinted(&r.icon, r.category, theme, tint.map(|_| fg)))
        // 风险标记位（占位保证列对齐）
        .child(if risky {
            risk_badge_tinted(theme, tint.map(|_| fg)).into_any_element()
        } else {
            div().flex_none().w(px(14.0)).into_any_element()
        })
        // 名称：单行截断，悬停气泡显示完整名称。
        .child(
            div()
                .id(("rule-name", idx))
                .flex_1()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .min_w(px(0.0))
                .overflow_hidden()
                .child(
                    div()
                        .id(("rule-name-text", idx))
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(px(theme.font_size))
                        .text_color(fg)
                        .tooltip(text_tooltip(title.clone(), theme))
                        .child(SharedString::from(title)),
                )
                .when(remembered_auto, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .rounded_full()
                            .px(px(6.0))
                            .py(px(1.0))
                            .bg(gpui::hsla(0.09, 0.79, 0.30, 0.18))
                            .text_color(fg)
                            .text_size(px(theme.font_size - 2.0))
                            .child(SharedString::from(auto_tag)),
                    )
                }),
        )
        // 大小：右对齐
        .child(numeric_cell(size_label, SIZE_COL_W, theme, muted_fg))
        // 文件数：右对齐
        .child(numeric_cell(count_label, COUNT_COL_W, theme, faint_fg))
}
