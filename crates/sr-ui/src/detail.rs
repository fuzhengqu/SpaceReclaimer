//! 右侧详情面板 —— 原 C# 版本 #6「缺少逐项说明」的正面解决。
//!
//! 显示六块信息：产生原因、清理影响、路径模式、风险等级、释放空间、文件数。
//! 其中「产生原因 / 清理影响」直接回答用户最关心的问题：
//! “这东西是什么？删了我的电脑会怎样？”
//!
//! 底部另有一行永久删除策略说明（红线：回收站失败默认跳过；
//! 永久删除仅对规则显式标注为安全的条目开放）。

use gpui::{
    Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};
use sr_mock::{AppState, Level, i18n::t};

use crate::app_view::AppView;
use crate::theme::Theme;

/// 详情面板宽度。
const DETAIL_WIDTH: f32 = 300.0;

pub fn detail_panel(
    state: &AppState,
    theme: &Theme,
    hint: Option<&SharedString>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;

    let mut col = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(DETAIL_WIDTH))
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

    col = col
        // 标题
        .child(
            div()
                .px(px(theme.row_pad_x))
                .pt(px(12.0))
                .pb(px(8.0))
                .flex_none()
                .text_size(px(theme.font_size + 1.0))
                .text_color(theme.text)
                .child(SharedString::from(r.title.clone())),
        )
        .child(field(t(lang, "detail.generated_by"), &r.generated_by, theme, false))
        .child(field(t(lang, "detail.impact"), &r.impact, theme, false))
        .child(field(t(lang, "detail.path"), &r.path_pattern, theme, true))
        // 路径下方：「打开所在位置」（只读，调 explorer；失败给轻提示）。
        .child(open_path_row(theme, hint, cx))
        .child(field(t(lang, "detail.level"), level_text, theme, false))
        .child(field(t(lang, "detail.size"), &r.size_label(), theme, false))
        .child(field(
            t(lang, "detail.count"),
            &format!("{}", r.item_count),
            theme,
            false,
        ))
        // 底部：永久删除策略 + 风险提示
        .child(div().flex_1())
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
                .px(px(theme.row_pad_x))
                .pb(px(10.0))
                .text_size(px(theme.font_small))
                .text_color(theme.warn)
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
    theme: &Theme,
    hint: Option<&SharedString>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = cx.entity().read(cx).state().lang;
    let mut row = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .flex_none()
        .px(px(theme.row_pad_x))
        .py(px(7.0))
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

/// 一块「标签 + 值」。
fn field(label: &str, value: &str, theme: &Theme, mono: bool) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .flex_none()
        .px(px(theme.row_pad_x))
        .py(px(7.0))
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
                .overflow_hidden()
                // 路径类允许换行（不加 ellipsis），其余尽量单行
                .when(!mono, |d| d.text_ellipsis().whitespace_nowrap())
                .text_size(px(theme.font_size))
                .text_color(theme.text)
                .child(SharedString::from(value.to_string())),
        )
}
