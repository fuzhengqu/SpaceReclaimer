//! 左侧导航树 —— 自绘。
//!
//! 刻意不用系统 TreeView：选中态完全由我们自己的 `AppState::filter` 决定，
//! **单击即切换**，不存在系统控件绑定延迟。
//!
//! 结构（0.1 起两级分组）：
//! ```text
//! 清理分类
//! ────────────
//! ▣ 全部           12.4 GB
//! ▸ 系统
//!   ▣ 过期文件       1.1 GB
//!   ▣ 系统文件       3.0 GB
//!   ...
//! ▸ 应用
//!   ▣ 社交聊天       0.8 GB
//!   ...
//! ```

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div,
    prelude::*, px,
};
use crate::i18n::t;
use crate::types::{AppState, Category, TopCategory, TriState, format_bytes};

use crate::app_view::AppView;
use crate::theme::{NAV_MIN_W, Theme};
use crate::widgets::{ICON_SIZE, all_icon, category_icon, tri_checkbox};

/// 导航树的目标宽度（窗口缩小时可压到 `NAV_MIN_W`）。
const NAV_WIDTH: f32 = 208.0;

pub fn nav_tree(
    state: &AppState,
    theme: &Theme,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;

    let mut col = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(NAV_WIDTH))
        .min_w(px(NAV_MIN_W))
        .h_full()
        .bg(theme.surface)
        .border_r_1()
        .border_color(theme.border)
        // 小标题
        .child(
            div()
                .px(px(theme.row_pad_x))
                .pt(px(10.0))
                .pb(px(6.0))
                .text_size(px(theme.font_small))
                .text_color(theme.text_faint)
                .child(t(lang, "nav.title")),
        );

    // 「全部」行
    let all_active = state.filter.is_none();
    let all_bytes: u64 = state.rules.iter().map(|r| r.size_bytes).sum();
    col = col.child(nav_row(
        None,
        t(lang, "nav.all"),
        all_bytes,
        all_active,
        None,
        theme,
        cx,
    ));

    // 两级分组：系统 / 应用。
    for top in [TopCategory::System, TopCategory::Application] {
        // 组标题（不可点，纯分隔）。
        col = col.child(
            div()
                .px(px(theme.row_pad_x))
                .pt(px(10.0))
                .pb(px(4.0))
                .text_size(px(theme.font_small))
                .text_color(theme.text_faint)
                .child(t(lang, &format!("nav.group.{}", top.key()))),
        );

        for cat in top.categories() {
            let active = state.filter == Some(cat);
            let cat_bytes: u64 = state
                .rules
                .iter()
                .filter(|r| r.category == cat)
                .map(|r| r.size_bytes)
                .sum();
            let empty = state.rules.iter().all(|r| r.category != cat);
            let tri = state.category_tri_state(cat);
            col = col.child(nav_row(
                Some(cat),
                t(lang, &format!("nav.{}", cat.key())),
                cat_bytes,
                active,
                Some((tri, empty)),
                theme,
                cx,
            ));
        }
    }

    col
}

/// 一行导航项。
///
/// `tri` 为 `Some((三态, 是否空))` 时在行首画勾选框（分类行）；
/// `None` 时不画（「全部」行）。
#[allow(clippy::too_many_arguments)]
fn nav_row(
    cat: Option<Category>,
    label: &str,
    bytes: u64,
    active: bool,
    tri: Option<(TriState, bool)>,
    theme: &Theme,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let row_h = (theme.line_height + theme.row_pad_y * 2.0).max(26.0);
    let bg = if active { theme.row_selected } else { theme.surface };
    let fg = if active { theme.accent } else { theme.text };

    // 行首：勾选框 + 选中指示条
    let mut leading = div().flex().flex_row().items_center().gap(px(8.0)).flex_none();

    if let Some((t_state, empty)) = tri {
        if empty {
            // 空分类：隐藏勾选框，仅用等宽占位保持图标列对齐。
            leading = leading.child(div().w(px(crate::widgets::BOX_SIZE)));
        } else {
            // 勾选框可点：点击切换该分类下所有行的勾选
            let c = cat.expect("tri 只出现在分类行");
            leading = leading.child(
                div()
                    .id(SharedString::from(format!("cat-check:{}", c.key())))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_category_pub(c, cx)))
                    .child(tri_checkbox(t_state, theme)),
            );
        }
    } else {
        leading = leading.child(div().w(px(crate::widgets::BOX_SIZE)));
    }

    // 分类图标：分类行用各自的线条图标，「全部」行用 2×2 方块。
    leading = leading.child(match cat {
        Some(c) => category_icon(c, theme, ICON_SIZE).into_any_element(),
        None => all_icon(theme, ICON_SIZE).into_any_element(),
    });

    div()
        .id(cat.map(Category::key).unwrap_or("all"))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .h(px(row_h))
        .px(px(theme.row_pad_x))
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(if active { theme.row_selected } else { theme.row_hover }))
        .on_click(cx.listener(move |this, _, _, cx| this.select_category_pub(cat, cx)))
        // 选中态左侧竖条
        .when(active, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(0.0))
                    .w(px(3.0))
                    .h_full()
                    .bg(theme.accent),
            )
        })
        .child(leading)
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(theme.font_small))
                .text_color(if active { theme.accent } else { theme.text_faint })
                .child(format_bytes(bytes)),
        )
}
