//! 主视图 —— MVP 的三栏骨架。
//!
//! 布局（三个主题共用，只有尺寸/配色来自 `Theme`）：
//!
//! ```text
//! ┌──────────────────────────────────────────────────┐
//! │ 顶部栏：当前分类 · 扫描/清理 · ⚙ 设置             │
//! ├──────────┬───────────────────────┬───────────────┤
//! │ 导航树    │ 规则列表（自绘滚动条） │ 详情面板       │
//! │ 5 个分类  │ 三态 · 风险 · 截断     │ 6 个字段       │
//! ├──────────┴───────────────────────┴───────────────┤
//! │ 可拖动分隔条 — 底部结果面板（≤ 整窗 1/3，可折叠） │
//! └──────────────────────────────────────────────────┘
//! ```
//!
//! 语言切换等**设置项**不在主界面，而在独立的设置窗口（`settings.rs`）；
//! 主窗口通过 `LangPort` 拉回设置结果，见 `sync_lang_from_port`。
//!
//! 所有数据来自 [`crate::data`]（真实规则 + 真实只读扫描 + 真实清理）；
//! 本层从不自己拼删除调用 —— 删除一律经 [`crate::data::clean_ids_with_progress`]
//! 转交 `sr_core::clean`，由 `DeletablePath::validate` 护栏闸门决定能不能删。

use gpui::{
    App, Context, Hsla, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::*, px,
};

use crate::confirm_dialog::{ConfirmFlow, ConfirmStep, l3_dialog, safe_dialog};
use crate::confirm_memory::ConfirmMemory;
use crate::data::{
    apply_clean_outcome, apply_outcome, clean_ids_with_progress, initial_state, rule_count,
    scan_now_with_progress, shell_recycler,
};
use crate::i18n::{t, tf};
use crate::resolve_open_target;
use crate::types::{AppState, Category, Lang, Level, TriState, format_bytes};

use crate::detail::detail_panel;
use crate::nav::nav_tree;
use crate::progress::{CleanNotice, progress_panel};
use crate::rule_list::rule_list;
use crate::settings::{LangPort, lang_port, open_settings_window};
use crate::theme::{BOTTOM_COLLAPSED_H, BOTTOM_MAX_RATIO, BOTTOM_MIN_H, LIST_MIN_H, Theme};
use crate::widgets::ScrollControl;

/// 顶部栏高度。
const TOP_BAR_H: f32 = 48.0;
/// 底部拖动分隔条高度。
const DIVIDER_H: f32 = 6.0;
/// 扫描进度上报间隔（毫秒）。
const PROGRESS_THROTTLE_MS: u64 = 50;

/// 清理提示：进度行只显示一行短摘要；完整告警放进底部结果面板的「告警详情」。
#[derive(Clone)]
pub(crate) struct CleanNote {
    /// 单行短摘要（进度行显示，溢出省略号）。
    pub(crate) summary: SharedString,
    /// 完整告警正文（无告警时为 `None`）。
    pub(crate) detail: Option<SharedString>,
    /// 是否为需要提醒的告警/待确认态（着色用）。
    pub(crate) warn: bool,
}

pub struct AppView {
    state: AppState,
    theme: Theme,
    /// 与设置窗口共享的语言端口（设置窗口写入，主窗口读取）。
    lang_port: LangPort,
    /// 底部结果面板高度覆盖值（用户拖动后写入；`None` = 按窗口比例）。
    bottom_h: Option<f32>,
    /// 底部面板是否折叠。
    bottom_collapsed: bool,
    /// 最近一次渲染时读到的窗口高度（用于按比例算底部高度）。
    viewport_h: f32,
    /// 拖动分隔条时的起点 y（窗口坐标，px）。
    drag_origin_y: f32,
    /// 拖动开始时面板的高度，拖动期间以此为基准加减位移。
    drag_start_h: f32,
    /// 用户是否亲手动过底部面板（拖动或手动收起/展开）。
    /// 一旦为真，扫描完成时不再强制展开，尊重用户的选择。
    user_touched_bottom: bool,
    /// 「打开所在位置」失败时的轻提示（切换选中行时清空）。
    path_hint: Option<SharedString>,
    /// 扫描进度（0.0–1.0，单调不减）。真实值由后台扫描逐条回报，
    /// 按 50ms 节流写入，供底部进度条使用。
    scan_progress: f32,
    /// 清理前的**逐条确认流程**（0.08）：点「清理」后先过这里，
    /// 危险项（L3）逐条弹窗问、安全项（L0/L1/L2）合并成一张汇总卡。
    /// `None` = 没有进行中的确认流程。未确认前**绝不**进入清理。
    confirm: Option<ConfirmFlow>,
    /// 确认记忆（「以后不再询问此规则」的规则 id 集合），
    /// 存 `%LOCALAPPDATA%\SpaceReclaimer\confirm_remember.json`。
    /// 读取失败一律按空集处理（静默降级，不阻断清理）。
    confirm_memory: ConfirmMemory,
    /// 当前 L3 弹窗里「以后不再询问此规则」的勾选态（每张卡默认不勾）。
    confirm_remember: bool,
    /// 本次会话中，用户**在勾选那一刻已经确认过**的 L3 规则 id（内存态，不落盘）。
    ///
    /// 用户选定：点/勾选 L3 风险项时当场弹确认窗；点「清理」时**不再重复问**
    /// 已确认过的 L3，只问还没确认的。持久记忆（下次自动勾选）走
    /// [`Self::confirm_memory`]，与这里不是一回事。
    session_confirmed: std::collections::HashSet<String>,
    /// 挂起的待确认勾选：用户在列表里勾上一条 L3，弹窗正在问它，
    /// 点「允许清理」后才真正置 `Checked`。`Some(idx)` = 有一张挂起确认。
    pending_check: Option<usize>,
    /// 本次扫描后**按记忆自动勾上**的 L3 规则 id：这些行照常显示整行红底，
    /// 另加一个小标注「已按记忆自动选中」，用户手动一碰就移除标注。
    remembered_auto: std::collections::HashSet<String>,
    /// 清理一行短摘要（进度行显示）。
    clean_note: Option<CleanNote>,
    /// 底部结果面板的「告警详情」是否展开（默认收起，新一轮扫描/清理时复位）。
    alert_expanded: bool,
    /// 规则列表的滚动句柄 + 自绘滚动条拖动状态。
    list_scroll: ScrollControl,
    /// 底部结果面板的滚动句柄 + 自绘滚动条拖动状态。
    result_scroll: ScrollControl,
    /// 详情面板中段的滚动句柄 + 自绘滚动条拖动状态。
    detail_scroll: ScrollControl,
}

impl AppView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut state = initial_state();
        state.recompute_selection();
        let lang_port = lang_port(state.lang);
        let _ = cx;
        Self {
            state,
            theme: Theme::new(),
            lang_port,
            bottom_h: None,
            bottom_collapsed: true,
            viewport_h: 840.0,
            drag_origin_y: 0.0,
            drag_start_h: BOTTOM_COLLAPSED_H,
            user_touched_bottom: false,
            path_hint: None,
            scan_progress: 0.0,
            confirm: None,
            confirm_memory: crate::confirm_memory::load(),
            confirm_remember: false,
            session_confirmed: std::collections::HashSet::new(),
            pending_check: None,
            remembered_auto: std::collections::HashSet::new(),
            clean_note: None,
            alert_expanded: false,
            list_scroll: ScrollControl::new(),
            result_scroll: ScrollControl::new(),
            detail_scroll: ScrollControl::new(),
        }
    }

    /// 勾选/取消一行。
    ///
    /// 0.09 起 L3 高风险项的确认搬到**勾选那一刻**：用户把一条未勾选的 L3
    /// 勾上时，先不置 `Checked`，而是挂起 [`Self::pending_check`] 并弹确认窗；
    /// 点「允许清理」才真正勾上并记入 [`Self::session_confirmed`]，点「跳过」
    /// 保持未勾选。取消勾选（勾 → 未勾）不弹窗。
    ///
    /// 处罚「记住过 / 本次会话已确认」的 L3 直接勾上（不再重复打断）：
    /// - 持久记忆命中（`confirm_remember.json`）→ 已是用户明知风险的选择；
    /// - 本次会话已确认（`session_confirmed`）→ 同一轮里问过一次就够。
    pub fn toggle_row(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(row) = self.state.rules.get(idx) else {
            return;
        };
        let id = row.id.clone();
        let was_checked = row.checked.is_checked();
        let is_l3 = row.level == Level::L3;
        // 用户手动碰过这一行 → 拿掉「已按记忆自动选中」标注（安全阀：手动选择为准）。
        self.remembered_auto.remove(&id);
        // 勾 → 未勾：任何等级都直接取消，不弹窗。
        if was_checked {
            if let Some(row) = self.state.rules.get_mut(idx) {
                row.checked = TriState::Unchecked;
            }
            self.state.recompute_selection();
            cx.notify();
            return;
        }
        // 未勾 → 勾：L3 需当场确认（除非记忆命中 / 本会话已确认）。
        if is_l3
            && !self.confirm_memory.is_remembered(&id)
            && !self.session_confirmed.contains(&id)
        {
            // 挂起待确认勾选，弹单条确认窗 —— 此时**先不置** `Checked`。
            self.open_l3_confirm_for(idx, cx);
            return;
        }
        if let Some(row) = self.state.rules.get_mut(idx) {
            row.checked = TriState::Checked;
        }
        self.state.recompute_selection();
        cx.notify();
    }

    /// 为列表里的某条 L3 打开单条确认弹窗（勾选那一刻触发）。
    ///
    /// 复用 [`ConfirmFlow`]：只把这个 id 放进队列，问完就 `Ready`。用户点
    /// 「允许清理」时经 [`Self::confirm_accept`] 把 [`Self::pending_check`]
    /// 对应的行置 `Checked`。
    fn open_l3_confirm_for(&mut self, idx: usize, cx: &mut Context<Self>) {
        use crate::confirm_dialog::ConfirmFlow;
        let Some(row) = self.state.rules.get(idx) else {
            return;
        };
        let id = row.id.clone();
        let flow = ConfirmFlow::for_single_l3(&id);
        self.pending_check = Some(idx);
        // 单条确认：清掉「记住」预勾（默认不勾）。
        self.confirm_remember = false;
        self.confirm = Some(flow);
        self.clean_note = None;
        cx.notify();
    }

    pub fn toggle_category_pub(&mut self, cat: Category, cx: &mut Context<Self>) {
        self.toggle_category(cat, cx);
    }

    fn toggle_category(&mut self, cat: Category, cx: &mut Context<Self>) {
        let all_checked = self
            .state
            .rules
            .iter()
            .filter(|r| r.category == cat)
            .all(|r| r.checked.is_checked());
        // 分类全选 / 全取消：L3 行照常跟着切（真正的拦截在清理前的逐条弹窗）。
        let target = if all_checked {
            TriState::Unchecked
        } else {
            TriState::Checked
        };
        for r in self.state.rules.iter_mut().filter(|r| r.category == cat) {
            r.checked = target;
        }
        self.state.recompute_selection();
        cx.notify();
    }

    pub fn select_category_pub(&mut self, cat: Option<Category>, cx: &mut Context<Self>) {
        // 单击即切换（原 #2「要点两次」问题在此天然不存在）。
        self.state.filter = cat;
        self.state.focused = None;
        self.path_hint = None;
        cx.notify();
    }

    pub fn focus_row(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.state.focused = Some(idx);
        self.path_hint = None;
        cx.notify();
    }

    /// 供子模块读取状态（只读）。
    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn theme_ref(&self) -> &Theme {
        &self.theme
    }

    /// 底部面板高度（px，已考虑折叠态与窗口比例）。
    ///
    /// - 折叠：只有一条进度条。
    /// - 展开：**固定整窗 `BOTTOM_MAX_RATIO`（1/3）**，只做下限保护
    ///   （窗口极小时不矮于 `BOTTOM_MIN_H`），不再按结果条数自适应撑高。
    ///   硬上限 = `min(整窗 1/3, 列表区留 LIST_MIN_H)`，即**永远不超过整窗 1/3**。
    ///   用户拖过则以拖动值为准（同样受硬上限约束）。
    pub fn bottom_height(&self) -> f32 {
        if self.bottom_collapsed {
            return BOTTOM_COLLAPSED_H;
        }
        let max_h = self.bottom_max_h();
        // 展开默认 = 整窗 1/3（与硬上限同源），仅做下限保护。
        let default_h = (self.viewport_h * BOTTOM_MAX_RATIO).max(BOTTOM_MIN_H);
        let wanted = self.bottom_h.unwrap_or(default_h);
        wanted.clamp(BOTTOM_MIN_H.min(max_h), max_h)
    }

    /// 展开面板的硬上限（px）：整窗 1/3，且列表区至少留 `LIST_MIN_H`。
    fn bottom_max_h(&self) -> f32 {
        let by_ratio = self.viewport_h * BOTTOM_MAX_RATIO;
        let by_list = self.viewport_h - TOP_BAR_H - DIVIDER_H - LIST_MIN_H;
        by_ratio.min(by_list).max(BOTTOM_COLLAPSED_H)
    }

    pub fn bottom_collapsed(&self) -> bool {
        self.bottom_collapsed
    }

    /// 切换底部面板折叠/展开。
    pub fn toggle_bottom(&mut self, cx: &mut Context<Self>) {
        self.bottom_collapsed = !self.bottom_collapsed;
        // 用户手动动过面板：之后不再被扫描完成强制展开。
        self.user_touched_bottom = true;
        cx.notify();
    }

    /// 记下拖动起点：在分隔条上按下鼠标时调用。
    ///
    /// gpui 的 `DragMoveEvent` 只给出**当前**指针位置，不给起点，
    /// 因此这里用 `on_mouse_down` 把起点 y 和当时的面板高度存下来，
    /// 拖动过程中用「当前 y − 起点 y」算总位移（绝对量，无累积误差）。
    pub fn begin_bottom_drag(&mut self, y: f32, cx: &mut Context<Self>) {
        self.drag_origin_y = y;
        self.drag_start_h = self.bottom_height();
        // 用户动过面板：尊重其手动选择，扫描完成不再强制展开。
        self.user_touched_bottom = true;
        let _ = cx;
    }

    /// 拖动分隔条：`pos_y` 为当前指针 y（窗口坐标）。
    ///
    /// 手柄在面板上沿，指针上移（y 变小）应增高面板，
    /// 故 `bottom_h = 起点高度 − (当前 y − 起点 y)`。
    pub fn drag_bottom_to(&mut self, pos_y: f32, cx: &mut Context<Self>) {
        if self.bottom_collapsed {
            return;
        }
        let delta_y = pos_y - self.drag_origin_y;
        // 拖动上限与默认高度同源：整窗 1/3（且列表区留 LIST_MIN_H）。
        let max_h = self.bottom_max_h();
        let h = (self.drag_start_h - delta_y).clamp(BOTTOM_MIN_H, max_h);
        if self.bottom_h.map(|old| (h - old).abs() > 0.5).unwrap_or(true) {
            self.bottom_h = Some(h);
            cx.notify();
        }
    }

    /// 打开设置窗口（语言等偏好设置都在那里）。
    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        let main = cx.entity();
        open_settings_window(self.lang_port.clone(), self.theme, main, cx);
    }

    /// 从设置窗口拉回最新语言。
    fn sync_lang_from_port(&mut self) {
        let lang = self.lang_port.get();
        if lang != self.state.lang {
            self.state.lang = lang;
        }
    }

    /// 开始扫描：进入 `Scanning`，**保持收起**（用户不必盯扫描过程）。
    ///
    /// 真实扫描在 GPUI 后台执行器上跑（只读枚举磁盘，可能耗时数十秒），
    /// 并行度取自 `sr_core::scan::degree_of_parallelism`（环境变量
    /// `SPACERECLAIMER_DOP` 可覆盖）。扫描期间**每 50ms** 把已完成条数汇总成
    /// 进度（读原子值 → 去重 → 上报），
    /// 界面线程全程不阻塞；完成后回填每条规则的 `size_bytes`/`item_count`，
    /// 重算结果面板并进入 `Done`。
    pub fn start_scan(&mut self, cx: &mut Context<Self>) {
        use crate::types::Phase;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        use std::time::Duration;

        // 扫描/清理进行中再点一次不做任何事：否则两个扫描会并行跑，
        // 各自的进度互相覆盖，结果也会被后一个回填覆盖。
        if matches!(self.state.phase, Phase::Scanning | Phase::Cleaning) {
            return;
        }

        self.state.phase = Phase::Scanning;
        self.scan_progress = 0.0;
        self.path_hint = None;
        // 新一次扫描从干净状态开始：上一次的清理提示/待确认态不再成立。
        self.confirm = None;
        self.confirm_remember = false;
        self.clean_note = None;
        self.alert_expanded = false;
        // 扫描过程不占屏幕：用户没手动动过面板时先收回，扫完再自动展开。
        if !self.user_touched_bottom {
            self.bottom_collapsed = true;
        }
        cx.notify();

        // 进度分母：规则总数（为 0 时用 1 兜底，避免除零）。
        let total = rule_count().max(1);
        // 已完成条数：扫描线程写（`fetch_max` 吸收多线程乱序），UI 侧读。
        let done = Arc::new(AtomicUsize::new(0));
        // 扫描是否已结束：UI 侧据此退出节流轮询。
        let finished = Arc::new(AtomicBool::new(false));
        let done_for_scan = Arc::clone(&done);
        let finished_for_scan = Arc::clone(&finished);

        cx.spawn(async move |this, cx| {
            // 后台线程池上做真实只读扫描（不阻塞界面线程）。
            let scan = cx.background_executor().spawn(async move {
                let outcome = scan_now_with_progress(|n| {
                    done_for_scan.fetch_max(n, Ordering::Relaxed);
                });
                finished_for_scan.store(true, Ordering::Release);
                outcome
            });

            // 50ms 节流上报：值没变就跳过重绘。
            let mut reported = 0usize;
            loop {
                if finished.load(Ordering::Acquire) {
                    break;
                }
                let tick =
                    cx.background_executor()
                        .timer(Duration::from_millis(PROGRESS_THROTTLE_MS));
                tick.await;
                let n = done.load(Ordering::Relaxed);
                if n <= reported {
                    continue;
                }
                reported = n;
                let frac = (n as f32 / total as f32).clamp(0.0, 1.0);
                if this
                    .update(cx, |this, cx| this.report_scan_progress(frac, cx))
                    .is_err()
                {
                    break;
                }
            }

            let outcome = scan.await;
            let _ = this.update(cx, |this, cx| {
                apply_outcome(&mut this.state, &outcome);
                // 扫描完成后按记忆自动勾上命中的 L3（保留红底 + 标注，用户可取消）。
                this.autocheck_remembered_l3();
                this.finish_phase(cx);
            });
        })
        .detach();
    }

    /// 上报扫描进度：只允许前进（单调不减），无变化不重绘。
    fn report_scan_progress(&mut self, frac: f32, cx: &mut Context<Self>) {
        if frac > self.scan_progress {
            self.scan_progress = frac;
            cx.notify();
        }
    }

    /// 当前扫描进度（0.0–1.0），供底部进度条读取。
    pub fn scan_progress(&self) -> f32 {
        self.scan_progress
    }

    /// 点「清理」：不再直接进清理，而是**打开逐条确认弹窗**（0.08）。
    ///
    /// 弹窗流程见 [`crate::confirm_dialog`]：危险项（L3）逐条问、安全项汇总问；
    /// 全部问完（[`ConfirmStep::Ready`]）才真正进 [`Self::run_clean`]。
    /// 没有可清的东西（[`ConfirmStep::Nothing`]）则只提示，不开弹窗。
    pub fn start_clean(&mut self, cx: &mut Context<Self>) {
        use crate::data::clean_gate;
        use crate::types::Phase;

        if matches!(self.state.phase, Phase::Scanning | Phase::Cleaning) {
            return;
        }
        // 空选防护仍走纯函数 [`clean_gate`]（无勾选 / 全零大小 → Nothing）。
        if matches!(clean_gate(&self.state.rules), crate::data::CleanGate::Nothing) {
            self.confirm = None;
            self.clean_note = Some(CleanNote {
                summary: SharedString::from(t(self.state.lang, "clean.nothing")),
                detail: None,
                warn: false,
            });
            cx.notify();
            return;
        }

        let flow = ConfirmFlow::build(
            &self.state,
            |id| self.confirm_memory.is_remembered(id),
            &self.session_confirmed,
        );
        // 记忆命中的 L3 已被算作「允许」；若连安全项也没有，直接进清理。
        if matches!(flow.next_step(), ConfirmStep::Ready { .. }) {
            let ids = flow.allowed_ids();
            self.run_clean(ids, cx);
            return;
        }
        self.confirm_remember = false;
        self.confirm = Some(flow);
        self.clean_note = None;
        self.alert_expanded = false;
        cx.notify();
    }

    /// 切换底部结果面板「告警详情」的展开/收起。
    pub fn toggle_alert_detail(&mut self, cx: &mut Context<Self>) {
        self.alert_expanded = !self.alert_expanded;
        cx.notify();
    }

    /// 取消整轮确认（弹窗右上/「取消全部」）：关掉弹窗，什么都不清。
    pub fn cancel_confirm(&mut self, cx: &mut Context<Self>) {
        self.confirm = None;
        self.confirm_remember = false;
        // 挂起的待确认勾选：取消 = 保持未勾选（不回滚已勾好的别的行）。
        self.pending_check = None;
        self.clean_note = None;
        self.alert_expanded = false;
        cx.notify();
    }

    /// 弹窗里点「跳过此项」：不动这条 L3，问下一条。
    pub fn confirm_skip(&mut self, cx: &mut Context<Self>) {
        // 挂起待确认勾选（勾选那一刻弹的窗）：跳过 = 保持未勾选。
        if self.pending_check.take().is_some() {
            self.confirm = None;
            self.confirm_remember = false;
            self.state.recompute_selection();
            cx.notify();
            return;
        }
        let Some(flow) = self.confirm.as_mut() else {
            return;
        };
        flow.advance(false);
        self.confirm_remember = false;
        self.after_confirm_step(cx);
    }

    /// 弹窗里点「允许清理」：放行当前 L3（含「以后不再询问」记忆），问下一条。
    pub fn confirm_accept(&mut self, cx: &mut Context<Self>) {
        // 挂起待确认勾选（勾选那一刻弹的窗）：允许 = 真正勾上 + 记入本会话已确认。
        if let Some(idx) = self.pending_check.take() {
            if let Some(row) = self.state.rules.get_mut(idx) {
                row.checked = TriState::Checked;
                let id = row.id.clone();
                // 「以后不再询问」记忆：写盘失败不影响流程。
                if self.confirm_remember {
                    self.confirm_memory.remember(&id);
                    let _ = crate::confirm_memory::save(&self.confirm_memory);
                }
                // 记入本会话已确认：点「清理」时不再重复问它。
                self.session_confirmed.insert(id);
            }
            self.confirm = None;
            self.confirm_remember = false;
            self.state.recompute_selection();
            cx.notify();
            return;
        }
        // 记忆勾选：先把当前 L3 记下来（写盘失败不影响流程）。
        let cur = self
            .confirm
            .as_ref()
            .and_then(|f| f.current_l3().map(str::to_string));
        if let Some(id) = cur.clone() {
            if self.confirm_remember {
                self.confirm_memory.remember(&id);
                // 写盘失败（目录只读 / 磁盘满）静默降级，不阻断清理。
                let _ = crate::confirm_memory::save(&self.confirm_memory);
            }
            // 只要用户允许过，就记入本会话已确认（点「清理」时不再重复问）。
            self.session_confirmed.insert(id);
        }
        if let Some(flow) = self.confirm.as_mut() {
            flow.advance(true);
        }
        self.confirm_remember = false;
        self.after_confirm_step(cx);
    }

    /// 切换弹窗里「以后不再询问此规则」的勾选态。
    pub fn toggle_confirm_remember(&mut self, cx: &mut Context<Self>) {
        self.confirm_remember = !self.confirm_remember;
        cx.notify();
    }

    /// 推进确认流程：走到就绪就进清理，否则停在下一步（重绘弹窗）。
    fn after_confirm_step(&mut self, cx: &mut Context<Self>) {
        let Some(flow) = self.confirm.as_ref() else {
            return;
        };
        if matches!(flow.next_step(), ConfirmStep::Ready { .. }) {
            let ids = flow.allowed_ids();
            self.confirm = None;
            self.run_clean(ids, cx);
            return;
        }
        cx.notify();
    }

    /// 真正开始清理（确认流程走完后的收尾）——进入 `Cleaning` 并在后台执行。
    fn run_clean(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        use crate::types::Phase;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        use std::time::Duration;

        if matches!(self.state.phase, Phase::Scanning | Phase::Cleaning) {
            return;
        }

        self.confirm = None;
        self.clean_note = None;
        self.alert_expanded = false;
        self.state.phase = Phase::Cleaning;
        self.scan_progress = 0.0;
        self.path_hint = None;
        // 清理过程让人看得见：没手动收过就展开底部面板。
        if !self.user_touched_bottom {
            self.bottom_collapsed = false;
        }
        cx.notify();

        let total = ids.len().max(1);
        let done = Arc::new(AtomicUsize::new(0));
        let finished = Arc::new(AtomicBool::new(false));
        let done_for_clean = Arc::clone(&done);
        let finished_for_clean = Arc::clone(&finished);

        cx.spawn(async move |this, cx| {
            let clean = cx.background_executor().spawn(async move {
                let recycler = shell_recycler();
                let summary = clean_ids_with_progress(&ids, &recycler, |n| {
                    done_for_clean.fetch_max(n, Ordering::Relaxed);
                });
                finished_for_clean.store(true, Ordering::Release);
                summary
            });

            // 与扫描同一套节流：读原子值 → 有变化才重绘。
            let mut reported = 0usize;
            loop {
                if finished.load(Ordering::Acquire) {
                    break;
                }
                let tick =
                    cx.background_executor()
                        .timer(Duration::from_millis(PROGRESS_THROTTLE_MS));
                tick.await;
                let n = done.load(Ordering::Relaxed);
                if n <= reported {
                    continue;
                }
                reported = n;
                let frac = (n as f32 / total as f32).clamp(0.0, 1.0);
                if this
                    .update(cx, |this, cx| this.report_scan_progress(frac, cx))
                    .is_err()
                {
                    break;
                }
            }

            let summary = clean.await;
            let _ = this.update(cx, |this, cx| {
                let note = clean_note(this.state.lang, &summary);
                apply_clean_outcome(&mut this.state, &summary);
                this.clean_note = Some(note);
                this.alert_expanded = false;
                this.finish_phase(cx);
            });
        })
        .detach();
    }


    /// 阶段完成：置 `Done`；**无条件展开**亮结果。
    ///
    /// 用户已确认：扫描完成后必须自动展开（即使之前手动收起过），
    /// 否则用户看不到扫描结果。手动收起只在「扫描进行中」不被强制。
    fn finish_phase(&mut self, cx: &mut Context<Self>) {
        use crate::types::Phase;
        self.state.phase = Phase::Done;
        // 结束时无条件 Flush：进度收到 100%。
        self.scan_progress = 1.0;
        self.bottom_collapsed = false;
        cx.notify();
    }

    /// 扫描完成后：把命中持久记忆（`confirm_remember.json`）的 L3 行**自动勾上**。
    ///
    /// 记忆语义 = 「记住 → 扫描后自动勾上」（用户明知有风险仍选定过）。整行红底
    /// 与「已按记忆自动选中」标注照常显示，用户可手动取消（安全阀）。不改动
    /// 未命中记忆的行，也不碰非 L3 行。
    fn autocheck_remembered_l3(&mut self) {
        self.remembered_auto.clear();
        for r in self.state.rules.iter_mut() {
            if r.level == Level::L3
                && !r.checked.is_checked()
                && self.confirm_memory.is_remembered(&r.id)
            {
                r.checked = TriState::Checked;
                self.remembered_auto.insert(r.id.clone());
            }
        }
        self.state.recompute_selection();
    }

    /// 「打开所在位置」：把当前选中规则的模式解析成真实目录并调 `explorer.exe`。
    ///
    /// **只读**操作：仅 `explorer` 浏览，不创建、不写入、不删除（守住红线）。
    /// 解析失败时在详情面板显示轻提示，不弹窗、不阻塞。
    pub fn open_focused_path(&mut self, cx: &mut Context<Self>) {
        let Some(idx) = self.state.focused else {
            return;
        };
        let pattern = match self.state.rules.get(idx) {
            Some(r) => r.path_pattern.clone(),
            None => return,
        };
        match resolve_open_target(&pattern) {
            Some(dir) => {
                // 脱离 spawn，不等待 explorer 退出。
                let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
                self.path_hint = None;
            }
            None => {
                self.path_hint = Some(SharedString::from(t(self.state.lang, "detail.path_unavailable")));
            }
        }
        cx.notify();
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 设置窗口可能刚改过语言：每次重绘都拉一次。
        self.sync_lang_from_port();

        // 底部面板高度跟随窗口高度（30%），拖动过则以用户值为准。
        self.viewport_h = f32::from(window.viewport_size().height);
        let theme = self.theme;
        let bottom_h = self.bottom_height();

        // 有进行中的确认流程 → 在整窗之上叠一层模态弹窗。
        let overlay = self.confirm.as_ref().map(|flow| match flow.next_step() {
            ConfirmStep::AskL3 { .. } => {
                l3_dialog(&self.state, &theme, flow, self.confirm_remember, cx).into_any_element()
            }
            ConfirmStep::AskSafe { .. } => {
                safe_dialog(&self.state, &theme, flow, cx).into_any_element()
            }
            ConfirmStep::Ready { .. } | ConfirmStep::Nothing => div().into_any_element(),
        });

        div()
            .flex()
            .flex_col()
            .size_full()
            .relative()
            .bg(theme.bg)
            .text_size(px(theme.font_size))
            .text_color(theme.text)
            .font_family("Microsoft YaHei UI")
            // ---------------------------- 顶部栏 ----------------------------
            .child(top_bar(&self.state, &theme, self.confirm.is_some(), cx))
            // ---------------------------- 主体 ------------------------------
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    // 左：导航树
                    .child(nav_tree(&self.state, &theme, cx))
                    // 中：规则列表
                    .child(rule_list(
                        &self.state,
                        &theme,
                        &self.list_scroll,
                        &self.remembered_auto,
                        cx,
                    ))
                    // 右：详情面板
                    .child(detail_panel(
                        &self.state,
                        &theme,
                        self.path_hint.as_ref(),
                        &self.detail_scroll,
                        cx,
                    )),
            )
            // ------------------- 底部结果（可拖动分隔条） -------------------
            .child(divider(&theme, self.bottom_collapsed, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .h(px(bottom_h))
                    .overflow_hidden()
                    .child(progress_panel(
                        &self.state,
                        &theme,
                        self.bottom_collapsed,
                        self.scan_progress,
                        CleanNotice {
                            note: self.clean_note.as_ref(),
                            expanded: self.alert_expanded,
                        },
                        &self.result_scroll,
                        cx,
                    )),
            )
            // ------------------- 清理前逐条确认弹窗（模态） -------------------
            .when_some(overlay, |s, dialog| s.child(dialog))
    }
}

/// 底部面板上沿的拖动分隔条。
///
/// gpui 的拖动需要 `on_drag`（建立拖动 + 定义拖影视图）与
/// `on_drag_move`（拖动期间回报指针位置）成对使用——
/// 见 `InteractiveElement::on_drag` 文档注释。这里给一个**空视图**当拖影，
/// 视觉上没有跟手的半透明块，只有光标形状与分隔条高亮提示可拖。
fn divider(theme: &Theme, collapsed: bool, cx: &mut Context<AppView>) -> impl IntoElement {
    div()
        .id("bottom-divider")
        .flex_none()
        .w_full()
        .h(px(DIVIDER_H))
        .bg(theme.border_weak)
        .hover(|s| s.bg(if collapsed { theme.border } else { theme.accent }))
        .when(collapsed, |s| s.cursor_pointer())
        .when(!collapsed, |s| s.cursor_row_resize())
        // 记下拖动起点（gpui 只回报当前位置，起点得自己留）。
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, ev: &gpui::MouseDownEvent, _, cx| {
                this.begin_bottom_drag(f32::from(ev.position.y), cx);
            }),
        )
        // 建立拖动：空视图当拖影，实际不需要视觉反馈。
        .on_drag((), |_, _, _, cx| cx.new(|_| gpui::EmptyView))
        .on_drag_move::<()>(cx.listener(|this, ev: &gpui::DragMoveEvent<()>, _, cx| {
            this.drag_bottom_to(f32::from(ev.event.position.y), cx);
        }))
        // 折叠态下点一下即展开，避免细线拖不动。
        .on_click(cx.listener(|this, _, _, cx| {
            if this.bottom_collapsed() {
                this.toggle_bottom(cx);
            }
        }))
}

/// 顶部栏：当前分类名 · 扫描/清理按钮 · 设置入口。
///
/// 标题不再重复（窗口标题栏已有「SpaceReclaimer」），这里改为显示
/// **当前选中的分类**，把标题行的空间用在信息上。
/// 语言切换属于「设置」，已移入独立的设置窗口（⚙）。
fn top_bar(
    state: &AppState,
    theme: &Theme,
    confirming: bool,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let lang = state.lang;
    let selected = tf(
        lang,
        "summary.selected",
        &[&format_bytes(state.selected_bytes), &state.selected_items.to_string()],
    );

    // 当前分类名（或「全部」）；配同名线条图标 + 分类色。
    // 注：不再显示「清理分类」——那是左栏小标题，重复一次没有信息量。
    let (heading, heading_color) = match state.filter {
        Some(cat) => (
            t(lang, &format!("nav.{}", cat.key())),
            theme.category_color(cat),
        ),
        None => (t(lang, "nav.all"), theme.accent),
    };

    let mut heading_row = div().flex().flex_row().items_center().gap(px(8.0)).flex_none();
    heading_row = match state.filter {
        Some(cat) => heading_row.child(crate::widgets::category_icon(cat, theme, 16.0)),
        None => heading_row.child(crate::widgets::all_icon(theme, 16.0)),
    };

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .h(px(TOP_BAR_H))
        .flex_none()
        .px(px(14.0))
        .bg(theme.surface)
        .border_b_1()
        .border_color(theme.border)
        .child(heading_row.child(
            div()
                .text_size(px(theme.font_size + 2.0))
                .text_color(heading_color)
                .child(SharedString::from(heading.to_string())),
        ))
        .child(div().flex_1())
        .child(
            div()
                .text_color(theme.text_muted)
                .text_size(px(theme.font_small))
                .child(selected),
        )
        .child(button(
            t(lang, "action.scan"),
            theme.accent,
            theme.accent_hover,
            theme.accent_active,
            theme,
            cx.listener(|this, _, _, cx| this.start_scan(cx)),
        ))
        // 「清理」：点开逐条确认弹窗（危险项逐条、安全项汇总）。
        // 弹窗开着时按钮置灰禁用，避免重复触发。
        .child(button_enabled(
            t(lang, "action.clean"),
            theme.accent,
            theme.accent_hover,
            theme.accent_active,
            !confirming,
            theme,
            cx.listener(|this, _, _, cx| this.start_clean(cx)),
        ))
        // ⚙ 设置：打开独立设置窗口（语言等偏好在那里）。
        .child(
            div()
                .id("open-settings")
                .px(px(10.0))
                .h(px(28.0))
                .flex()
                .items_center()
                .rounded(px(theme.radius))
                .bg(theme.row_bg)
                .border_1()
                .border_color(theme.border)
                .text_color(theme.text_muted)
                .hover(|s| s.bg(theme.row_hover))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx)))
                .child(SharedString::from(t(lang, "action.settings"))),
        )
}

/// 简易按钮（实心强调色，带 hover / active 两档色）。
fn button(
    label: &'static str,
    tint: Hsla,
    hover: Hsla,
    active: Hsla,
    theme: &Theme,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    button_enabled(label, tint, hover, active, true, theme, on_click)
}

/// 简易按钮（可禁用版）：禁用时置灰、不响应点击。
fn button_enabled(
    label: &'static str,
    tint: Hsla,
    hover: Hsla,
    active: Hsla,
    enabled: bool,
    theme: &Theme,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let base = div()
        .id(label)
        .px(px(12.0))
        .h(px(28.0))
        .flex()
        .items_center()
        .rounded(px(theme.radius))
        .text_color(gpui::white())
        .child(label);
    if !enabled {
        // 禁用：浅灰底、弱化文字，指针不变手型，也不挂点击。
        return base.bg(theme.border_strong).text_color(theme.text_faint);
    }
    base.bg(tint)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(active))
        .on_click(on_click)
}

/// 清理完成后的提示：拆成「一行短摘要」与「完整告警正文」。
///
/// 进度行只显示短摘要（溢出省略号），完整失败原因（含回收站护栏告警）
/// 放进底部结果面板可展开的「告警详情」。
///
/// 失败与护栏跳过**分开说**：跳过是红线生效（该保的保住了），失败是真没清掉，
/// 两者混在一起会让用户误以为「都被保护了」。
fn clean_note(lang: Lang, summary: &crate::data::CleanSummary) -> CleanNote {
    let mut short = tf(
        lang,
        "clean.done",
        &[
            &format_bytes(summary.cleaned_bytes()),
            &summary.cleaned_items().to_string(),
        ],
    );
    let failed = summary.failed_rules();
    let skipped = summary.skipped_rules();
    if failed > 0 {
        short.push_str(&tf(lang, "clean.alerts", &[&failed.to_string()]));
    }
    if skipped > 0 {
        short.push_str(&tf(lang, "clean.skipped_short", &[&skipped.to_string()]));
    }

    // 完整正文（供底部面板展开）：去掉旧版拼接用的前导分号，失败与跳过分行。
    let mut detail = String::new();
    if failed > 0 {
        let line = tf(
            lang,
            "clean.failed",
            &[
                &failed.to_string(),
                summary.first_error().unwrap_or("unknown"),
            ],
        );
        detail.push_str(trim_note_prefix(&line));
    }
    if skipped > 0 {
        let line = tf(lang, "clean.skipped", &[&skipped.to_string()]);
        if !detail.is_empty() {
            detail.push('\n');
        }
        detail.push_str(trim_note_prefix(&line));
    }

    CleanNote {
        summary: SharedString::from(short),
        detail: if detail.is_empty() {
            None
        } else {
            Some(SharedString::from(detail))
        },
        warn: failed > 0,
    }
}

/// 去掉详情行开头的连接标点（旧版提示拼接用的「；」/「;」/「 ;」）。
fn trim_note_prefix(s: &str) -> &str {
    s.trim_start_matches(|c: char| c == '；' || c == ';' || c.is_whitespace())
}

