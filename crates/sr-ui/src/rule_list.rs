//! 中间规则列表 —— 自绘 + 简单虚拟化。
//!
//! 针对原 C# 版本的三个问题：
//! - **#3 界面密度**：行高、字号、留白全部来自 `Theme`，第四轮起只用
//!   一档（32px 行高 / 13px 字号）。
//! - **#1 长文本撑破布局**：标题与路径都用 `text_ellipsis` +
//!   `overflow_hidden` 截断，长标题只影响这一格。
//! - **#5 逐项说明缺失**：每行都有勾选框、风险标记、大小、文件数，
//!   点击行在右侧详情面板显示「产生原因 / 清理影响」。
//!
//! 虚拟化：只渲染 `viewport_rows` 行（MVP 数据量小，但接口按虚拟化写，
//! P1 接真实扫描结果时直接传大数即可）。

use gpui::{
    Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};
use crate::i18n::t;
use crate::types::{AppState, TriState};

use crate::app_view::AppView;
use crate::theme::{LIST_MIN_W, Theme};
use crate::widgets::{BOX_SIZE, ICON_SIZE, numeric_cell, risk_badge, row_icon, tri_checkbox};

/// 大小列宽（右对齐）。
const SIZE_COL_W: f32 = 78.0;
/// 文件数列宽（右对齐）。
const COUNT_COL_W: f32 = 68.0;

pub fn rule_list(
    state: &AppState,
    theme: &Theme,
    viewport_rows: usize,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;
    let visible = state.visible_indices();
    let rows = visible.len().min(viewport_rows);

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .h(px(30.0))
        .px(px(theme.row_pad_x))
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

    let mut body = div().flex().flex_col().flex_1().min_h(px(0.0)).overflow_hidden();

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
        for &idx in visible.iter().take(rows) {
            body = body.child(row(state, theme, idx, cx));
        }
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(LIST_MIN_W))
        .h_full()
        .bg(theme.list_bg)
        .child(header)
        .child(body)
}

/// 一行规则。
fn row(state: &AppState, theme: &Theme, idx: usize, cx: &mut Context<AppView>) -> impl IntoElement {
    let r = &state.rules[idx];
    let focused = state.focused == Some(idx);
    let row_h = theme.line_height + theme.row_pad_y * 2.0;
    let bg = if focused { theme.row_selected } else { theme.row_bg };
    let fg = theme.text;
    let title = r.title.clone();
    let checked = r.checked;
    let risky = r.risky;
    let size_label = r.size_label();
    let count_label = format!("{}", r.item_count);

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
                .border_color(theme.border_weak)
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
        .hover(move |s| s.bg(theme.row_hover))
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
                .child(tri_checkbox(checked, theme)),
        )
        // 行前图标：程序图标占位 / 分类线条图标
        .child(row_icon(&r.icon, r.category, theme))
        // 风险标记位（占位保证列对齐）
        .child(if risky {
            risk_badge(theme).into_any_element()
        } else {
            div().flex_none().w(px(14.0)).into_any_element()
        })
        // 名称：截断
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_size(px(theme.font_size))
                .text_color(fg)
                .child(SharedString::from(title)),
        )
        // 大小：右对齐
        .child(numeric_cell(size_label, SIZE_COL_W, theme, theme.text_muted))
        // 文件数：右对齐
        .child(numeric_cell(count_label, COUNT_COL_W, theme, theme.text_faint))
}

/// 供其它模块复用：某行的三态（目前只用于测试）。
#[allow(dead_code)]
pub fn _row_tri(state: &AppState, idx: usize) -> TriState {
    state.rules.get(idx).map(|r| r.checked).unwrap_or(TriState::Unchecked)
}
