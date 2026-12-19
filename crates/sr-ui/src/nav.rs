//! 左侧导航树 —— 自绘。
//!
//! 刻意不用系统 TreeView：选中态完全由我们自己的 `AppState::filter` 决定，
//! **单击即切换**，不存在系统控件绑定延迟。
//!
//! 结构：
//! ```text
//! 分类
//! ────────────
//! ▣ 全部           12.4 GB
//! ▣ 系统垃圾        3.1 GB
//! ▣ 应用缓存        5.2 GB
//! ▣ 日志文件        0.4 GB
//! ▣ 旧版本备份      3.6 GB
//! ▣ 临时文件        0.1 GB
//! ```

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div,
    prelude::*, px,
};
use crate::i18n::t;
use crate::types::{AppState, Category, TriState, format_bytes};

use crate::app_view::AppView;
use crate::theme::{NAV_MIN_W, Theme};
use crate::widgets::{ICON_SIZE, all_icon, category_icon, tri_checkbox};

/// 导航树的目标宽度（窗口缩小时可压到 `NAV_MIN_W`）。
const NAV_WIDTH: f32 = 208.0;

pub fn nav_tree(
    state: &AppState,
    theme: &Theme,
    pending_l3: &std::collections::HashSet<usize>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;
    // 某分类下待二次确认的 L3 行数（只算该分类；`None` = 全部）。
    let pending_in = |cat: Option<Category>| -> usize {
        pending_l3
            .iter()
            .filter(|&&i| {
                state
                    .rules
                    .get(i)
                    .map(|r| cat.is_none_or(|c| r.category == c))
                    .unwrap_or(false)
            })
            .count()
    };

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

    // 各分类
    for cat in Category::ALL {
        let active = state.filter == Some(cat);
        let cat_bytes: u64 = state
            .rules
            .iter()
            .filter(|r| r.category == cat)
            .map(|r| r.size_bytes)
            .sum();
        let empty = state.rules.iter().all(|r| r.category != cat);
        // 「日志文件」是 5 桶 UI 契约里恒空的遗留假桶（`sr_core` 的
        // `ui_bucket()` 没有任何规则大类映射到 `logs`），永远不会有内容。
        // 与其让用户看到恒为 `0 B` 的一行，不如在它为空时直接不渲染。
        // 其余分类即使本次为 0 B 也照常显示，保持导航结构稳定、位置不跳动。
        if cat == Category::Logs && empty {
            continue;
        }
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
        // 该分类有 L3 行被批量置为待确认态：给一行小提示，说明还要逐条再点一次。
        let n = pending_in(Some(cat));
        if n > 0 {
            col = col.child(
                div()
                    .px(px(theme.row_pad_x))
                    .pb(px(4.0))
                    .text_size(px(theme.font_small))
                    .text_color(theme.warn)
                    .child(SharedString::from(format!(
                        "{}{}",
                        t(lang, "nav.l3_batch_hint"),
                        n
                    ))),
            );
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
