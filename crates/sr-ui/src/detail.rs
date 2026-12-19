//! 右侧详情面板 —— 显示选中规则的「产生原因 / 清理影响」逐项说明。
//!
//! 显示六块信息：产生原因、清理影响、路径模式、风险等级、释放空间、文件数。
//! 其中「产生原因 / 清理影响」直接回答用户最关心的问题：
//! “这东西是什么？删了我的电脑会怎样？”
//!
//! 底部另有一行永久删除策略说明（红线：回收站失败默认跳过；
//! 永久删除仅对规则显式标注为安全的条目开放）。
//!
//! **滚动**：标题行 + 六块字段 + 打开位置按钮放在可滚动区（自绘滚动条，
//! 三态显示），底部永久删除说明与 L3 警示固定不滚。字段值自动换行，
//! 不再用省略号截断；标题保持单行截断，悬停气泡显示完整名称。

use gpui::{
    Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};
use crate::i18n::t;
use crate::types::{AppState, Lang, Level};

use crate::app_view::AppView;
use crate::theme::{DETAIL_MIN_W, Theme};
use crate::widgets::{SCROLLBAR_GUTTER, ScrollControl, text_tooltip, v_scrollbar};

/// 详情面板目标宽度（窗口缩小时可压到 `DETAIL_MIN_W`）。
const DETAIL_WIDTH: f32 = 300.0;

pub fn detail_panel(
    state: &AppState,
    theme: &Theme,
    hint: Option<&SharedString>,
    detail_scroll: &ScrollControl,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;

    let mut col = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(DETAIL_WIDTH))
        .min_w(px(DETAIL_MIN_W))
        .h_full()
        .bg(theme.surface)
        .border_l_1()
        .border_color(theme.border)
        .child(
            div()
                .px(px(theme.row_pad_x))
                .py(px(10.0))
                .flex_none()
                .border_b_1()
                .border_color(theme.border_weak)
                .text_size(px(theme.font_small))
                .text_color(theme.text_faint)
                .child(t(lang, "detail.title")),
        );

    let Some(idx) = state.focused else {
        return col.child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .px(px(16.0))
                .text_center()
                .text_size(px(theme.font_small))
                .text_color(theme.text_faint)
                .child(t(lang, "detail.placeholder")),
        );
    };

    let r = &state.rules[idx];
    let level_text = t(lang, &format!("level.{}", r.level.key()));
    let permanent_text = if r.allow_permanent_delete {
        t(lang, "detail.permanent_ok")
    } else {
        t(lang, "detail.permanent_no")
    };

    // 可滚动中段：标题行 + 字段 + 「打开所在位置」。
    // 右侧留出滚动条列，内容不被滑块盖住。
    let scroll_body = div()
        .id("detail-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .track_scroll(detail_scroll.handle())
        .pr(px(SCROLLBAR_GUTTER))
        // 标题：分类图标 + 名称（单行截断，悬停气泡显示完整名称）
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(theme.row_pad_x))
                .pt(px(12.0))
                .pb(px(8.0))
                .flex_none()
                .child(crate::widgets::category_icon(r.category, theme, 18.0))
                .child(
                    div()
                        .id("detail-title")
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(px(theme.font_size + 1.0))
                        .text_color(theme.text)
                        .tooltip(text_tooltip(r.title.clone(), theme))
                        .child(SharedString::from(r.title.clone())),
                ),
        )
        .child(field(t(lang, "detail.generated_by"), &r.generated_by, theme))
        .child(field(t(lang, "detail.impact"), &r.impact, theme))
        .child(field(t(lang, "detail.path"), &r.path_pattern, theme))
        // 路径下方：「打开所在位置」（只读，调 explorer；失败给轻提示）。
        .child(open_path_row(lang, theme, hint, cx))
        // 风险等级：彩色胶囊（绿 / 琥珀 / 红）
        .child(field_badge(
            t(lang, "detail.level"),
            level_text,
            theme.level_color(r.level),
            theme,
        ))
        .child(field(t(lang, "detail.size"), &r.size_label(), theme))
        .child(field(
            t(lang, "detail.count"),
            &format!("{}", r.item_count),
            theme,
        ));

    // 指针进入 / 离开滚动区（含滚动条列）时写回悬停状态，驱动滚动条三态显示。
    let area_control = ScrollControl::clone(detail_scroll);
    col = col
        .child(
            div()
                .id("detail-area")
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .on_hover(cx.listener(move |_this, hovered: &bool, _window, cx| {
                    area_control.set_area_hovered(*hovered);
                    cx.notify();
                }))
                .child(scroll_body)
                .child(v_scrollbar(theme, detail_scroll)),
        )
        // 底部：永久删除策略 + 风险提示（固定，不随中段滚动）
        .child(
            div()
                .flex_none()
                .px(px(theme.row_pad_x))
                .py(px(10.0))
                .border_t_1()
                .border_color(theme.border_weak)
                .text_size(px(theme.font_small))
                .text_color(if r.allow_permanent_delete {
                    theme.text_muted
                } else {
                    theme.text_faint
                })
                .child(SharedString::from(permanent_text.to_string())),
        );

    if r.level == Level::L3 {
        col = col.child(
            div()
                .flex_none()
                .mx(px(theme.row_pad_x))
                .mb(px(10.0))
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(theme.radius))
                .bg(theme.danger_tint())
                .border_1()
                .border_color(theme.status_danger().opacity(0.35))
                .text_size(px(theme.font_small))
                .text_color(theme.danger_fg())
                .child("\u{26A0} ".to_string() + t(lang, "list.risky_tag")),
        );
    }

    col
}

/// 「打开所在位置」按钮 + 失败轻提示。
///
/// 纯只读操作：解析成功才调 `explorer.exe` 打开目录；解析不到真实目录时
/// 就地显示一行轻提示（`detail.path_unavailable`），不弹窗、不阻塞。
fn open_path_row(
    lang: Lang,
    theme: &Theme,
    hint: Option<&SharedString>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let mut row = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .flex_none()
        .px(px(theme.row_pad_x))
        .py(px(8.0))
        .border_b_1()
        .border_color(theme.border_weak)
        .child(
            div()
                .id("open-path")
                .px(px(10.0))
                .h(px(26.0))
                .flex()
                .items_center()
                .rounded(px(theme.radius))
                .bg(theme.row_bg)
                .border_1()
                .border_color(theme.border)
                .text_color(theme.text_muted)
                .hover(|s| s.bg(theme.row_hover))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.open_focused_path(cx)))
                .child(SharedString::from(t(lang, "detail.open_path"))),
        );

    if let Some(msg) = hint {
        row = row.child(
            div()
                .flex_none()
                .text_size(px(theme.font_small))
                .text_color(theme.warn)
                .child(msg.clone()),
        );
    }

    row
}

/// 一块「标签 + 彩色胶囊值」（风险等级用）。
fn field_badge(label: &str, value: &str, color: gpui::Hsla, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .flex_none()
        .px(px(theme.row_pad_x))
        .py(px(8.0))
        .border_b_1()
        .border_color(theme.border_weak)
        .child(
            div()
                .flex_none()
                .text_size(px(theme.font_small))
                .text_color(theme.text_faint)
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .flex_none()
                .px(px(8.0))
                .py(px(2.0))
                .rounded_full()
                .bg(color.opacity(0.14))
                .text_size(px(theme.font_small))
                .text_color(color)
                .child(SharedString::from(value.to_string())),
        )
}

/// 一块「标签 + 值」。
///
/// 值自动换行（不截断），行高约 1.4 倍字号；长文本在滚动区里完整显示。
fn field(label: &str, value: &str, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .flex_none()
        .px(px(theme.row_pad_x))
        .py(px(8.0))
        .border_b_1()
        .border_color(theme.border_weak)
        .child(
            div()
                .flex_none()
                .text_size(px(theme.font_small))
                .text_color(theme.text_faint)
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .flex_none()
                .w_full()
                .min_w(px(0.0))
                .whitespace_normal()
                .line_height(px(theme.font_size * 1.4))
                .text_size(px(theme.font_size))
                .text_color(theme.text)
                .child(SharedString::from(value.to_string())),
        )
}
