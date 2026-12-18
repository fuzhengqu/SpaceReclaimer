//! 底部进度与分层结果面板 —— 显示扫描/清理进度与逐层结果。
//!
//! 三段：
//! 1. **进度条**：按 `Phase` 显示待机 / 扫描中 / 就绪 / 清理中 / 完成，
//!    并给出已选 / 总计两个数字。
//! 2. **按分类汇总**：每一类各占多少、多少条，逐条列出（不再只有一个总数）。
//! 3. **Top-N 大项**：占用最多的几项，直接点名。

use gpui::{
    Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px, relative,
};
use crate::i18n::{t, tf};
use crate::types::{AppState, Category, Lang, Phase, format_bytes, RuleRow};

use crate::app_view::{AppView, CleanNote};
use crate::theme::Theme;
use crate::widgets::{SCROLLBAR_GUTTER, ScrollControl, v_scrollbar};

/// 进度行/结果面板要展示的清理提示与展开状态。
pub(crate) struct CleanNotice<'a> {
    pub(crate) note: Option<&'a CleanNote>,
    pub(crate) expanded: bool,
}

/// 底部结果面板。
///
/// - `collapsed = true`：只画一条进度条（高度最小，用户想腾地方时用）。
/// - `collapsed = false`：进度条 + 分层结果（按分类汇总 / Top-N）。
///
/// 面板本身的高度由 `AppView` 的上沿分隔条拖动控制，
/// 这里只负责内容的「收起 / 展开」。
pub(crate) fn progress_panel(
    state: &AppState,
    theme: &Theme,
    collapsed: bool,
    scan_progress: f32,
    notice: CleanNotice<'_>,
    scroll: &ScrollControl,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let clean_note = notice.note;
    let alert_expanded = notice.expanded;
    let lang = state.lang;
    // `Ready` 表示尚未扫描，显示空闲文案、进度为 0。
    // 进度条颜色跟随阶段：待机灰、进行中蓝、完成绿。
    let (phase_text, frac, bar_color) = match state.phase {
        Phase::Ready => (t(lang, "progress.idle"), 0.0, theme.border),
        Phase::Scanning => (
            t(lang, "progress.scanning"),
            scan_progress.clamp(0.0, 1.0),
            theme.status_busy(),
        ),
        Phase::Cleaning => (
            t(lang, "progress.cleaning"),
            scan_progress.clamp(0.0, 1.0),
            theme.status_busy(),
        ),
        Phase::Done => (t(lang, "progress.done"), 1.0, theme.status_ok()),
    };

    let selected = tf(
        lang,
        "summary.selected",
        &[
            &format_bytes(state.selected_bytes),
            &state.selected_items.to_string(),
        ],
    );
    let total = tf(
        lang,
        "summary.total",
        &[
            &format_bytes(state.result.total_bytes),
            &state.result.total_items.to_string(),
        ],
    );

    let mut root = div()
        .flex()
        .flex_col()
        .size_full()
        .overflow_hidden()
        .border_t_1()
        .border_color(theme.border)
        .bg(theme.surface)
        // ---------------- 进度条行 ----------------
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .px(px(theme.row_pad_x))
                .h(px(38.0))
                .flex_none()
                .child(
                    div()
                        .flex_none()
                        .w(px(120.0))
                        .text_size(px(theme.font_small))
                        .text_color(theme.text_muted)
                        .child(SharedString::from(phase_text.to_string())),
                )
                // 进度轨道
                .child(
                    div()
                        .flex_1()
                        .min_w(px(48.0))
                        .h(px(6.0))
                        .rounded_full()
                        .bg(theme.border_weak)
                        .child(
                            div()
                                .h_full()
                                .w(relative(frac))
                                .rounded_full()
                                .bg(bar_color),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(theme.font_small))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(format!("{} / {}", selected, total))),
                )
                // 清理摘要：只显示一行短摘要；超长省略，不再换行撑破进度行。
                // 完整告警正文在下方结果面板的「告警详情」里展开。
                .when_some(clean_note, |s, note| {
                    s.child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .max_w(px(360.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(theme.font_small))
                            .text_color(if note.warn {
                                theme.warn
                            } else {
                                theme.text_muted
                            })
                            .child(note.summary.clone()),
                    )
                })
                // 收起 / 展开：把「结果明细」折叠掉，只留这条进度。
                .child(
                    div()
                        .id("toggle-bottom")
                        .flex_none()
                        .px(px(8.0))
                        .h(px(22.0))
                        .flex()
                        .items_center()
                        .rounded(px(theme.radius))
                        .bg(theme.row_bg)
                        .border_1()
                        .border_color(theme.border)
                        .text_size(px(theme.font_small))
                        .text_color(theme.text_muted)
                        .hover(|s| s.bg(theme.row_hover))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_bottom(cx)))
                        .child(SharedString::from(if collapsed {
                            t(lang, "panel.expand").to_string()
                        } else {
                            t(lang, "panel.collapse").to_string()
                        })),
                ),
        );

    if collapsed {
        return root;
    }

    // ---------------- 分层结果 ----------------
    // 面板内容超出高度时**内部滚动**，不再被裁切（问题 2/4）。
    let sum_total = tf(
        lang,
        "result.sum_total",
        &[
            &format_bytes(state.result.total_bytes),
            &state.result.total_items.to_string(),
        ],
    );

    let result_scroll = div()
        .id("result-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .track_scroll(scroll.handle())
        // 右侧多让出滚动条列，内容不被滑块盖住。
        .pl(px(theme.row_pad_x))
        .pr(px(theme.row_pad_x + SCROLLBAR_GUTTER))
        .pb(px(10.0))
        // 合计行：让「分类汇总加总 == 总计」一眼可对。
        .child(
            div()
                .flex_none()
                .pb(px(4.0))
                .text_size(px(theme.font_small))
                .text_color(theme.text_muted)
                .child(SharedString::from(sum_total)),
        )
        // 告警详情：默认收起，只占一行；点击展开完整告警正文（自动换行、面板内滚动）。
        .when_some(
            clean_note.and_then(|n| n.detail.as_ref().map(|d| (n, d))),
            |s, (note, detail)| {
                let label = if note.warn {
                    t(lang, "clean.alert_detail")
                } else {
                    t(lang, "clean.detail")
                };
                let tone = if note.warn {
                    theme.warn
                } else {
                    theme.text_muted
                };
                let mut section = s.child(
                    div()
                        .id("toggle-alert-detail")
                        .flex_none()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .pb(px(4.0))
                        .text_size(px(theme.font_small))
                        .text_color(tone)
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.85))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_alert_detail(cx)))
                        .child(SharedString::from(if alert_expanded { "▾" } else { "▸" }))
                        .child(SharedString::from(label.to_string())),
                );
                if alert_expanded {
                    section = section.child(
                        div()
                            .flex_none()
                            .w_full()
                            .min_w(px(0.0))
                            .pb(px(6.0))
                            .text_size(px(theme.font_small))
                            .text_color(tone)
                            .whitespace_normal()
                            .child(detail.clone()),
                    );
                }
                section
            },
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(18.0))
                .flex_none()
                // 左：按分类汇总
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .flex_none()
                        .w(px(320.0))
                        .child(section_title(t(lang, "result.by_category"), theme))
                        .children(state.result.by_category.iter().map(
                            |(cat, bytes, items)| {
                                category_row(
                                    *cat,
                                    t(lang, &format!("nav.{}", cat.key())),
                                    *bytes,
                                    *items,
                                    state.result.total_bytes,
                                    lang,
                                    theme,
                                )
                            },
                        )),
                )
                // 右：Top-N 大项
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .flex_1()
                        .min_w(px(0.0))
                        .child(section_title(t(lang, "result.top"), theme))
                        .children(state.result.top_items.iter().map(|r| {
                            top_row(r, state.result.total_bytes, theme)
                        })),
                ),
        );

    // 滚动区与自绘滚动条叠放在同一 relative 容器里。
    // 指针进入 / 离开滚动区（含滚动条列）时写回悬停状态，驱动滚动条三态显示。
    let area_control = ScrollControl::clone(scroll);
    root = root.child(
        div()
            .id("result-area")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .border_t_1()
            .border_color(theme.border_weak)
            .on_hover(cx.listener(move |_this, hovered: &bool, _window, cx| {
                area_control.set_area_hovered(*hovered);
                cx.notify();
            }))
            .child(result_scroll)
            .child(v_scrollbar(theme, scroll)),
    );

    root
}

fn section_title(text: &str, theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .pb(px(2.0))
        .text_size(px(theme.font_small))
        .text_color(theme.text_faint)
        .child(SharedString::from(text.to_string()))
}

fn category_row(
    cat: Category,
    label: &str,
    bytes: u64,
    items: u32,
    total_bytes: u64,
    lang: Lang,
    theme: &Theme,
) -> impl IntoElement {
    let frac = if total_bytes > 0 {
        (bytes as f32 / total_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .flex_none()
        .text_size(px(theme.font_small))
        // 分类语义色圆点，让底部汇总与左侧导航一眼对应。
        .child(
            div()
                .flex_none()
                .size(px(8.0))
                .rounded_full()
                .bg(theme.category_color(cat)),
        )
        .child(
            div()
                .flex_none()
                .w(px(96.0))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_color(theme.text_muted)
                .child(SharedString::from(label.to_string())),
        )
        // 占比条：一眼看出哪个桶占大头。
        .child(
            div()
                .flex_1()
                .min_w(px(40.0))
                .h(px(5.0))
                .rounded_full()
                .bg(theme.border_weak)
                .child(
                    div()
                        .h_full()
                        .w(relative(frac))
                        .rounded_full()
                        .bg(theme.category_color(cat)),
                ),
        )
        .child(
            div()
                .flex_none()
                .w(px(72.0))
                .text_right()
                .text_color(theme.text)
                .child(format_bytes(bytes)),
        )
        .child(
            div()
                .flex_none()
                .w(px(64.0))
                .text_right()
                .text_color(theme.text_faint)
                .child(format!("{} {}", items, t(lang, "result.items_suffix"))),
        )
}

fn top_row(r: &RuleRow, total_bytes: u64, theme: &Theme) -> impl IntoElement {
    let frac = if total_bytes > 0 {
        (r.size_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .flex_none()
        .text_size(px(theme.font_small))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_color(theme.text_muted)
                .child(SharedString::from(r.title.clone())),
        )
        // 占比条：横向对比各 Top 项体量。
        .child(
            div()
                .flex_none()
                .w(px(80.0))
                .h(px(5.0))
                .rounded_full()
                .bg(theme.border_weak)
                .child(div().h_full().w(relative(frac)).rounded_full().bg(theme.accent)),
        )
        .child(
            div()
                .flex_none()
                .w(px(72.0))
                .text_right()
                .text_color(theme.text)
                .child(r.size_label()),
        )
}
