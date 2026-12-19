//! 清理前的**逐条确认弹窗**（Dism++ 风格）。
//!
//! 0.08 把原来藏在行内的「再点一次确认」小 chip 撤掉，改成**居中模态弹窗**，
//! 分两种形态：
//!
//! 1. **危险项（L3）逐条卡**：一个弹窗只问一条规则，题干说清「是什么 / 删了
//!    会怎样 / 占多大 / 在哪」。0.09 修订：只留「允许清理」一个按钮 ——
//!    允许即**永久记住**这条规则（写盘，下次自动勾上、不再弹窗）；想放弃则点
//!    右上 × / 遮罩 / Esc（整轮不清）。全部问完再进清理。
//! 2. **安全项汇总卡**：L0/L1/L2 打包成一个确认框，列出条数与总量，
//!    确认后与「已允许的 L3」一起进入清理。
//!
//! 记忆命中（`%LOCALAPPDATA%\SpaceReclaimer\confirm_remember.json` 里有该
//! 规则 id）的 L3 项**不再弹窗**，直接视为已允许 —— 见
//! [`crate::confirm_memory`]。
//!
//! 本模块的**判定逻辑**都是纯函数（[`ConfirmFlow`]），弹窗只是它的渲染；
//! 无头测试（`tests/confirm_flow.rs`）直接断言判定结果，不碰 GPUI。

use gpui::{
    Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};
use crate::i18n::t;
use crate::types::{AppState, Level, RuleRow, format_bytes};

use crate::app_view::AppView;
use crate::theme::Theme;

// ─────────────────────────── 判定（纯逻辑，可无头测试） ───────────────────────────

/// 逐条确认流程的**下一步** —— [`ConfirmFlow`] 的产物。
///
/// 不是 `Copy`：`Ready` 带着允许清单（`Vec<String>`），只在流程收尾取用一次。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmStep {
    /// 还有一条 L3 待逐条确认：`index` 是它在「待确认队列」里的位置。
    AskL3 {
        /// 当前在队列中的位置（0 起）。
        index: usize,
        /// 队列总数（供「第 x / n 项」文案）。
        total: usize,
    },
    /// L3 全部问完，还有安全项需要汇总确认（`count` 条）。
    AskSafe { count: usize },
    /// 无需再问 —— 可以进清理。`allowed` 是最终允许的规则 id（L3 已允许 + 安全项）。
    Ready { allowed: Vec<String> },
    /// 没有可清理的东西（勾选且非空的规则一条都没有）。
    Nothing,
}

/// 逐条确认的**候选集合**：把「勾选且非空的规则」分成 L3（逐条问）与安全项。
///
/// 从 [`AppState`] 与记忆构造；构造后即可用 [`Self::next_step`] 推进流程。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmFlow {
    /// 待逐条确认的 L3 规则 id（顺序跟随列表）。
    l3: Vec<String>,
    /// 待汇总确认的安全项（L0/L1/L2）规则 id。
    safe: Vec<String>,
    /// 在 `l3` 里**当前问到的位置**（`0..=l3.len()`）。
    cursor: usize,
    /// 逐条确认里用户已「允许」的 L3 规则 id。
    l3_allowed: Vec<String>,
}

impl ConfirmFlow {
    /// 从状态与记忆构造：L3 里已被记忆命中的**直接算已允许**，不再进队列。
    ///
    /// 记忆命中数通过 [`Self::remembered_allowed`] 读出，供界面提示。
    /// `session_confirmed`（本次会话里用户勾选时已当场确认过的 L3 id）里的规则
    /// 也直接算已允许 —— 点「清理」时不再对同一轮里问过一次的 L3 重复弹窗。
    pub fn build(
        state: &AppState,
        is_remembered: impl Fn(&str) -> bool,
        session_confirmed: &std::collections::HashSet<String>,
    ) -> Self {
        let mut l3 = Vec::new();
        let mut safe = Vec::new();
        let mut l3_allowed = Vec::new();
        for r in &state.rules {
            // 0.09：只看勾选，不看 `size_bytes`（尺寸仅用于显示）。扫描未回填
            // 尺寸的勾选项也必须进确认流程，否则弹窗队列为空、什么都不问。
            if !r.checked.is_checked() {
                continue;
            }
            if r.level == Level::L3 {
                if is_remembered(&r.id) || session_confirmed.contains(&r.id) {
                    // 记忆命中 / 本会话已确认：视为已允许，不再弹窗。
                    l3_allowed.push(r.id.clone());
                } else {
                    l3.push(r.id.clone());
                }
            } else {
                safe.push(r.id.clone());
            }
        }
        Self {
            l3,
            safe,
            cursor: 0,
            l3_allowed,
        }
    }

    /// 勾选那一刻的单条确认队列：只有一条 L3（`id`），问完即 `Ready`。
    ///
    /// 与 [`Self::build`] 的区别：不读状态、不分组，专供列表里「勾上一条 L3」
    /// 当场弹窗的路径（[`crate::app_view::AppView`] 的 `toggle_row`）。
    pub fn for_single_l3(id: &str) -> Self {
        Self {
            l3: vec![id.to_string()],
            safe: Vec::new(),
            cursor: 0,
            l3_allowed: Vec::new(),
        }
    }

    /// 构造后即用的便捷入口（内部从磁盘读记忆）。
    pub fn build_with_memory(state: &AppState) -> Self {
        let mem = crate::confirm_memory::load();
        let none = std::collections::HashSet::new();
        Self::build(state, |id| mem.is_remembered(id), &none)
    }

    /// 当前待问的 L3 规则 id（`cursor` 位置），问完返回 `None`。
    pub fn current_l3(&self) -> Option<&str> {
        self.l3.get(self.cursor).map(|s| s.as_str())
    }

    /// 队列里剩余的 L3 条数（含当前这条）。
    pub fn l3_remaining(&self) -> usize {
        self.l3.len().saturating_sub(self.cursor)
    }

    /// 「第 x / n 项」里的 `x`（1 起，问完为 `n`）。
    pub fn l3_position(&self) -> usize {
        (self.cursor + 1).min(self.l3.len().max(1))
    }

    /// 队列总数（L3 逐条）。
    pub fn l3_total(&self) -> usize {
        self.l3.len()
    }

    /// 安全项条数。
    pub fn safe_count(&self) -> usize {
        self.safe.len()
    }

    /// 记忆命中（或本会话已确认）而**直接算允许**的 L3 条数。
    pub fn remembered_allowed(&self) -> usize {
        self.l3_allowed.len()
    }

    /// 判定下一步。
    pub fn next_step(&self) -> ConfirmStep {
        // 「没东西可清」要连「已被记忆命中的 L3」一起算 —— 否则用户把所有 L3
        // 都记住以后，明明有东西要清却被判成 Nothing（曾经的坑）。
        if self.l3.is_empty() && self.safe.is_empty() && self.l3_allowed.is_empty() {
            return ConfirmStep::Nothing;
        }
        if let Some(_id) = self.current_l3() {
            return ConfirmStep::AskL3 {
                index: self.l3_position(),
                total: self.l3_total(),
            };
        }
        if !self.safe.is_empty() {
            return ConfirmStep::AskSafe {
                count: self.safe_count(),
            };
        }
        ConfirmStep::Ready {
            allowed: self.allowed_ids(),
        }
    }

    /// 推进：当前 L3 已「允许」，记入允许集合并把游标前移。
    ///
    /// 0.09 修订：弹窗只剩「允许清理」，没有「跳过」路径，本函数不再有
    /// `allowed` 参数 —— 调用它即代表用户放行了当前这条 L3。
    pub fn advance(&mut self) {
        if let Some(id) = self.l3.get(self.cursor).cloned() {
            self.l3_allowed.push(id);
            self.cursor += 1;
        }
    }

    /// 允许**当前及剩余**所有 L3。
    pub fn allow_all_l3(&mut self) {
        while self.cursor < self.l3.len() {
            self.l3_allowed.push(self.l3[self.cursor].clone());
            self.cursor += 1;
        }
    }

    /// 最终允许清理的规则 id（顺序跟随列表：L3 允许集合 + 安全项）。
    ///
    /// 只有走到 [`ConfirmStep::Ready`] 才应该取用；中途取用也只是「目前为止
    /// 允许的」，不会把没确认的 L3 混进来。
    pub fn allowed_ids(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.l3_allowed.len() + self.safe.len());
        out.extend(self.l3_allowed.iter().cloned());
        out.extend(self.safe.iter().cloned());
        out
    }
}

/// 在状态里按 id 找一条规则（弹窗渲染题干用）。
pub fn find_rule<'a>(state: &'a AppState, id: &str) -> Option<&'a RuleRow> {
    state.rules.iter().find(|r| r.id == id)
}

// ─────────────────────────── 渲染 ───────────────────────────

/// 弹窗遮罩 + 居中卡片的公共外壳。
///
/// 点遮罩（卡片外区域）= 取消整轮（Dism++ 风格：弹窗只留主按钮，退出靠 × / 遮罩 / Esc）。
/// `on_cancel` 由调用方给出（通常接 [`crate::app_view::AppView::cancel_confirm`]）。
fn shell(
    theme: &Theme,
    card: impl IntoElement,
    on_cancel: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id("dialog-overlay")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.overlay(0.38))
        // 点遮罩 = 取消（卡片自身的点击被吞掉，不会冒泡到这里触发取消）。
        .on_click(on_cancel)
        .child(
            div()
                .id("dialog-card")
                .flex()
                .flex_col()
                .w(px(560.0))
                .max_h(px(520.0))
                .rounded(px(theme.radius + 2.0))
                .bg(theme.card_bg)
                .border_1()
                .border_color(theme.border_strong)
                .overflow_hidden()
                // 吞掉卡片内的点击，避免误触遮罩取消。
                .on_click(|_, _, _| {})
                .child(card),
        )
}

/// 弹窗标题行（左色条 + 标题 + 右上 × 关闭）。
///
/// `on_close` = 右上 × 的取消回调（整轮不清），与点遮罩同义。
fn title_row(
    theme: &Theme,
    title: &str,
    accent: gpui::Hsla,
    on_close: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(18.0))
        .py(px(14.0))
        .border_b_1()
        .border_color(theme.border_weak)
        .child(div().flex_none().w(px(3.0)).h(px(16.0)).rounded_full().bg(accent))
        .child(
            div()
                .flex_1()
                .text_size(px(theme.font_size + 2.0))
                .text_color(theme.text)
                .child(SharedString::from(title.to_string())),
        )
        .child(
            div()
                .id("dialog-close")
                .flex_none()
                .size(px(22.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(theme.radius))
                .text_color(theme.text_muted)
                .hover(|s| s.bg(theme.row_hover))
                .cursor_pointer()
                .on_click(on_close)
                .child("×"),
        )
}

/// 键值信息行（标签 + 值）。
fn info_row(theme: &Theme, label: &str, value: SharedString) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(10.0))
        .py(px(3.0))
        .child(
            div()
                .flex_none()
                .w(px(64.0))
                .text_size(px(theme.font_small))
                .text_color(theme.text_faint)
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_color(theme.text_muted)
                .child(value),
        )
}

/// 弹窗主操作按钮（实心强调色）。
fn primary_button(
    id: &'static str,
    label: SharedString,
    tint: gpui::Hsla,
    fg: gpui::Hsla,
    hover: gpui::Hsla,
    theme: &Theme,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(14.0))
        .h(px(30.0))
        .flex()
        .items_center()
        .rounded(px(theme.radius))
        .bg(tint)
        .text_color(fg)
        .hover(move |s| s.bg(hover))
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}

/// 渲染**危险项（L3）逐条确认**弹窗。
///
/// Dism++ 风格：只问一条规则，题干说清「是什么 / 删了会怎样 / 占多大 / 在哪」。
/// 只留「允许清理」一个按钮 —— 允许即**永久记住**这条规则（下次不再弹窗）。
/// 想放弃则点右上角 × / 遮罩 / Esc（整轮不清）。
///
/// - `flow`：当前流程（决定题干是哪一条、第几项）。
pub fn l3_dialog(
    state: &AppState,
    theme: &Theme,
    flow: &ConfirmFlow,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;
    let id = flow.current_l3().unwrap_or_default().to_string();
    let rule = find_rule(state, &id);
    let name = rule
        .map(|r| t(lang, &format!("rule.{}.name", r.id)))
        .unwrap_or("???")
        .to_string();
    let reason = rule
        .map(|r| t(lang, &format!("rule.{}.reason", r.id)))
        .unwrap_or("")
        .to_string();
    let pattern = rule.map(|r| r.path_pattern.clone()).unwrap_or_default();
    let size = rule.map(|r| r.size_bytes).unwrap_or(0);
    let items = rule.map(|r| r.item_count).unwrap_or(0);

    let position = format!(
        "{} · {}",
        crate::i18n::tf(
            lang,
            "confirm.item_of",
            &[&flow.l3_position().to_string(), &flow.l3_total().to_string()],
        ),
        t(lang, "level.l3"),
    );

    let mut card = div().flex().flex_col();
    card = card.child(title_row(
        theme,
        t(lang, "confirm.l3_title"),
        theme.status_risky(),
        cx.listener(|this, _, _, cx| this.cancel_confirm(cx)),
    ));
    card = card.child(
        div()
            .flex()
            .flex_col()
            .px(px(18.0))
            .py(px(14.0))
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(theme.font_small))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(position)),
            )
            .child(
                div()
                    .text_size(px(theme.font_size + 1.0))
                    .text_color(theme.text)
                    .child(SharedString::from(name)),
            )
            .when(!reason.is_empty(), |s| {
                s.child(
                    div()
                        .text_size(px(theme.font_small))
                        .text_color(theme.text_muted)
                        .child(SharedString::from(reason)),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .p(px(10.0))
                    .rounded(px(theme.radius))
                    .bg(theme.sunken)
                    .child(info_row(
                        theme,
                        t(lang, "confirm.row_path"),
                        SharedString::from(pattern),
                    ))
                    .child(info_row(
                        theme,
                        t(lang, "confirm.row_size"),
                        SharedString::from(format!(
                            "{} · {}",
                            format_bytes(size),
                            crate::i18n::tf(lang, "detail.items", &[&items.to_string()])
                        )),
                    )),
            )
            .child(
                div()
                    .text_size(px(theme.font_small))
                    .text_color(theme.status_risky())
                    .child(SharedString::from(t(lang, "confirm.l3_body"))),
            ),
    );
    // 底部按钮：Dism++ 风格 —— 只留「允许清理」一个按钮。允许即永久记住这条规则。
    // 想放弃则点右上角 × / 遮罩 / Esc（走 [`crate::app_view::AppView::cancel_confirm`]）。
    card = card.child(
        div()
            .flex()
            .flex_row()
            .justify_end()
            .gap(px(8.0))
            .px(px(18.0))
            .py(px(12.0))
            .border_t_1()
            .border_color(theme.border_weak)
            .child(primary_button(
                "confirm-accept",
                SharedString::from(t(lang, "confirm.accept")),
                theme.status_risky(),
                theme.risky_fg(),
                theme.warn,
                theme,
                cx.listener(|this, _, _, cx| this.confirm_accept(cx)),
            )),
    );
    shell(
        theme,
        card,
        cx.listener(|this, _, _, cx| this.cancel_confirm(cx)),
    )
}

/// 渲染**安全项汇总确认**弹窗。
pub fn safe_dialog(
    state: &AppState,
    theme: &Theme,
    flow: &ConfirmFlow,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;
    let count = flow.safe_count();
    // 统计安全项总量。
    let mut bytes = 0u64;
    let mut items = 0u32;
    for r in &state.rules {
        if r.checked.is_checked() && r.size_bytes > 0 && r.level != Level::L3 {
            bytes += r.size_bytes;
            items += r.item_count;
        }
    }

    let body = crate::i18n::tf(lang, "confirm.safe_body", &[&count.to_string()]);
    let summary = format!(
        "{} · {}",
        format_bytes(bytes),
        crate::i18n::tf(lang, "detail.items", &[&items.to_string()])
    );

    let allowed_l3 = flow.remembered_allowed();
    let mut card = div().flex().flex_col();
    card = card.child(title_row(
        theme,
        t(lang, "confirm.safe_title"),
        theme.accent,
        cx.listener(|this, _, _, cx| this.cancel_confirm(cx)),
    ));
    card = card.child(
        div()
            .flex()
            .flex_col()
            .px(px(18.0))
            .py(px(14.0))
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(theme.font_small))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(body)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .p(px(10.0))
                    .rounded(px(theme.radius))
                    .bg(theme.accent_tint)
                    .child(
                        div()
                            .text_color(theme.text)
                            .child(SharedString::from(crate::i18n::tf(
                                lang,
                                "confirm.safe_count",
                                &[&count.to_string()],
                            ))),
                    )
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .child(SharedString::from(summary)),
                    ),
            )
            .when(allowed_l3 > 0, |s| {
                s.child(
                    div()
                        .text_size(px(theme.font_small))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(crate::i18n::tf(
                            lang,
                            "confirm.remembered_hint",
                            &[&allowed_l3.to_string()],
                        ))),
                )
            }),
    );
    card = card.child(
        div()
            .flex()
            .flex_row()
            .justify_end()
            .gap(px(8.0))
            .px(px(18.0))
            .py(px(12.0))
            .border_t_1()
            .border_color(theme.border_weak)
            .child(primary_button(
                "confirm-accept-safe",
                SharedString::from(t(lang, "confirm.accept_all")),
                theme.accent,
                theme.accent_fg,
                theme.accent_hover,
                theme,
                cx.listener(|this, _, _, cx| this.confirm_accept(cx)),
            )),
    );
    shell(
        theme,
        card,
        cx.listener(|this, _, _, cx| this.cancel_confirm(cx)),
    )
}
