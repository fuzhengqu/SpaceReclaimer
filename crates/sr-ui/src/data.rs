//! 数据源 —— 启动时用 `sr_core` **内嵌的真实规则**（167 条）构造初始状态。
//!
//! 规则来自 `sr_core::rules::builtin`：6 个 `rules/*.rules.xml` 片段在编译期内嵌，
//! 启动时零读盘；本模块只做**一层薄适配**，把 `sr_core::view::RuleView` 的
//! 字符串 key（`"app_cache"` / `"l0"`）还原成 UI 契约自己的枚举（`Category` /
//! `Level`），并补上按标题推断的程序图标提示名。
//!
//! 契约本身（`types.rs`）**形状保持稳定**：本模块只是把数据来源接到 `sr_core`，
//! 界面代码不感知底层。

use sr_core::clean::{clean_rule, CleanReport, Recycler};
use sr_core::rules::builtin;
use sr_core::view::{RuleView, ScanSummary, scan_all_with_progress};
use sr_core::{RuleItem, ScanScope};

use sr_core::clean::ShellRecycler;

use crate::types::{AppState, Category, IconRef, Level, Phase, RuleRow, ScanResult, TriState};

/// 生产用删除通道：`SHFileOperationW` 进回收站 + 前后实证（见 `sr_core::clean`）。
///
/// 本层只拿它做**参数**传进 `sr_core`，自己从不拼删除调用 ——
/// 「界面直接删文件」在这条路径上写不出来。
pub fn shell_recycler() -> ShellRecycler {
    ShellRecycler
}

/// 构造一份完整的初始界面状态。
///
/// 规则列表 167 条，`size_bytes`/`item_count` 全 0，`phase = Ready`；
/// 结果面板为空 —— 真实数字要等用户点「扫描」后由 [`apply_outcome`] 回填。
pub fn initial_state() -> AppState {
    let mut state = AppState {
        rules: rows(),
        selected_bytes: 0,
        selected_items: 0,
        result: ScanResult::default(),
        phase: Phase::Ready,
        focused: None,
        filter: None,
        lang: crate::types::Lang::ZhHans,
    };
    state.recompute_selection();
    state
}

/// 真实规则是否已成功装载（至少 1 条）。
pub fn rules_available() -> bool {
    builtin::is_available()
}

/// 规则总数 —— 进度回调的分母。
pub fn rule_count() -> usize {
    builtin::count()
}

/// 把真实规则视图转成 UI 契约的 `RuleRow` 列表（`size_bytes`/`item_count` 为 0）。
fn rows() -> Vec<RuleRow> {
    builtin::views().iter().map(row_from_view).collect()
}

/// 单条 `RuleView` → `RuleRow` 适配。
fn row_from_view(v: &RuleView) -> RuleRow {
    RuleRow {
        id: v.id.clone(),
        title: v.title.clone(),
        generated_by: v.generated_by.clone(),
        impact: v.impact.clone(),
        path_pattern: v.path_pattern.clone(),
        category: category_from_key(v.category_key),
        level: level_from_key(v.level_key),
        size_bytes: v.size_bytes,
        item_count: v.item_count,
        checked: if v.risky || !v.default_checked {
            TriState::Unchecked
        } else {
            TriState::Checked
        },
        risky: v.risky,
        allow_permanent_delete: v.allow_permanent_delete,
        icon: icon_for(&v.title),
    }
}

/// 分类桶 key → `Category`（未知 key 回落 `SystemJunk`，永不 panic）。
fn category_from_key(key: &str) -> Category {
    match key {
        "app_cache" => Category::AppCache,
        "logs" => Category::Logs,
        "old_versions" => Category::OldVersions,
        "temp" => Category::Temp,
        _ => Category::SystemJunk,
    }
}

/// 级别 key → `Level`（未知 key 回落 L2 —— 保守：既不默认勾也不当风险重项）。
fn level_from_key(key: &str) -> Level {
    match key {
        "l0" => Level::L0,
        "l1" => Level::L1,
        "l3" => Level::L3,
        _ => Level::L2,
    }
}

/// 按规则标题推断第三方程序图标提示名；系统自身条目返回 `None`（回落分类图标）。
///
/// 按标题做 `contains` 启发式匹配，仍是**名称启发式**：
/// 真正的 16×16 图标提取是后续工作。
fn icon_for(title: &str) -> Option<IconRef> {
    let hint = if title.contains("Chrome") {
        "chrome"
    } else if title.contains("Edge") {
        "msedge"
    } else if title.contains("微信") {
        "WeChat"
    } else if title.contains("QQ") || title.contains("Tencent") {
        "QQ"
    } else if title.contains("Office") {
        "winword"
    } else if title.contains("Adobe") || title.contains("Premiere") {
        "Adobe Premiere Pro"
    } else if title.contains("Visual Studio") || title.contains("VS Code") {
        "Code"
    } else if title.contains("Spotify") {
        "Spotify"
    } else if title.contains("Steam") {
        "steam"
    } else if title.contains("NVIDIA") {
        "nvcontainer"
    } else if title.contains("应用商店") || title.contains("Store") {
        "WinStore.App"
    } else if title.contains("WPS") {
        "wps"
    } else if title.contains("Opera") {
        "opera"
    } else {
        return None;
    };
    Some(IconRef::AppIcon {
        exe_hint: hint.to_string(),
    })
}

/// 一次真实扫描的结果 —— 每条规则命中的字节数与条目数。
///
/// 只读：`sr_core::scan_all` 仅用 `std::fs` 只读枚举，无删除、无写入。
/// 这是**耗时**操作，调用方（UI）应放到后台线程执行。
pub struct ScanOutcome {
    /// 每条规则的命中：(规则 id, 字节数, 条目数)。
    pub per_rule: Vec<(String, u64, u32)>,
    /// 汇总视图（分类桶按字符串 key）。当前 UI 契约用不到，保留以便后续面板使用。
    pub summary: ScanSummary,
}

/// 对真实规则执行一次只读扫描，返回每条规则的命中量。
pub fn scan_now() -> ScanOutcome {
    scan_now_with_progress(|_| {})
}

/// 与 [`scan_now`] 相同，另外把**每条规则完成**事件透传给 `on_rule_done`
/// （累计完成条数，从 1 开始）。
///
/// 并行度由 `sr-core` 的 `degree_of_parallelism()` 决定（环境变量
/// `SPACERECLAIMER_DOP` 可覆盖，默认 `clamp(cores, 2, 16)`）。回调在扫描工作
/// 线程上执行，只应做原子写。
pub fn scan_now_with_progress<F>(on_rule_done: F) -> ScanOutcome
where
    F: Fn(usize) + Sync,
{
    let items: &[RuleItem] = builtin::items();
    let summary = scan_all_with_progress(items, ScanScope::CurrentUser, on_rule_done);
    let per_rule = summary
        .per_rule
        .iter()
        .map(|s| (s.rule_id.clone(), s.size_bytes, s.item_count))
        .collect();
    ScanOutcome { per_rule, summary }
}

/// 把扫描结果回填进规则列表（按 id 匹配），并重算结果面板。
///
/// 未命中的规则保持 0（真实含义：该规则下没有可清项）。
pub fn apply_outcome(state: &mut AppState, outcome: &ScanOutcome) {
    use std::collections::HashMap;
    let by_id: HashMap<&str, (u64, u32)> = outcome
        .per_rule
        .iter()
        .map(|(id, b, n)| (id.as_str(), (*b, *n)))
        .collect();
    for r in &mut state.rules {
        if let Some((b, n)) = by_id.get(r.id.as_str()) {
            r.size_bytes = *b;
            r.item_count = *n;
        } else {
            r.size_bytes = 0;
            r.item_count = 0;
        }
    }
    state.recompute_selection();
    state.result = build_result(&state.rules);
}

/// 清理前两道门的判定结果。
///
/// 纯函数 [`clean_gate`] 的产物，把「勾了哪些 → 能不能清」从 GPUI 视图层
/// 抽出来，便于无头测试（`tests/clean_wiring.rs` 直接断言本枚举）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanGate {
    /// 勾选且非空的规则一条都没有 —— 什么也不做，只提示。
    Nothing,
    /// 勾选项里有 `n` 条 L3 风险规则，必须先二次确认。
    NeedsL3Confirm { count: usize },
    /// 可以清理：`ids` 就是这次要清的规则（顺序跟随列表）。
    Proceed { ids: Vec<String> },
}

/// 清理判定：勾选集合 → 要清的规则 id + L3 二次确认门。
///
/// 只取「勾选且 `size_bytes > 0`」的规则：`size_bytes == 0` 的规则扫描后就是
/// 空的，传进去只会白跑一遍枚举。`l3_confirmed` 由界面的「确认清理」传入；
/// 未确认时**绝不**返回 [`CleanGate::Proceed`]。
pub fn clean_gate(rules: &[RuleRow], l3_confirmed: bool) -> CleanGate {
    let mut ids = Vec::new();
    let mut l3 = 0usize;
    for r in rules {
        if r.checked.is_checked() && r.size_bytes > 0 {
            ids.push(r.id.clone());
            if r.level == Level::L3 {
                l3 += 1;
            }
        }
    }
    if ids.is_empty() {
        CleanGate::Nothing
    } else if l3 > 0 && !l3_confirmed {
        CleanGate::NeedsL3Confirm { count: l3 }
    } else {
        CleanGate::Proceed { ids }
    }
}

/// 单行点击的判定结果 —— [`row_toggle_plan`] 的产物。
///
/// 把「一次点击到底该干什么」从 GPUI 视图层抽成纯函数，便于无头测试
/// （`tests/clean_wiring.rs` 直接断言本枚举），也避免把交互规则散落在视图里。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowTogglePlan {
    /// 首次点击一条未勾选的 L3 行：只登记「待二次确认」，勾选态不动。
    ArmL3Pending,
    /// 真正切换勾选态（普通行、取消勾选、或已待确认的 L3 行第二次点击）。
    Toggle,
}

/// 单行点击的二次确认判定（L3 风险行需连续点两次）。
///
/// 纯函数：只依赖「该行级别 / 当前勾选态 / 是否已处于待确认态」，返回本次点击
/// 该走哪种动作。视图层据此决定是登记待确认还是真正切换勾选。
///
/// 规则：
/// - 非 L3 行：永远是 [`RowTogglePlan::Toggle`]。
/// - L3 行：
///   - 已待确认（`is_pending`）→ [`RowTogglePlan::Toggle`]（第二次点击，真正勾上）。
///   - 未勾选且未待确认 → [`RowTogglePlan::ArmL3Pending`]（第一次点击，只提醒）。
///   - 已勾选（要取消）→ [`RowTogglePlan::Toggle`]（取消无需二次确认）。
pub fn row_toggle_plan(level: Level, checked: bool, is_pending: bool) -> RowTogglePlan {
    if level == Level::L3 && !checked && !is_pending {
        RowTogglePlan::ArmL3Pending
    } else {
        RowTogglePlan::Toggle
    }
}

/// 一次真实清理的汇总 —— 每条被清规则一份 [`CleanReport`]。
///
/// 只包含**真正传进来的**规则 id（未勾选的规则不参与，也不会出现在这里）。
pub struct CleanSummary {
    /// 每条规则的清理报告，顺序与传入 id 一致（未知 id 被跳过）。
    pub per_rule: Vec<CleanReport>,
}

impl CleanSummary {
    /// 是否全部规则都成功（无失败条目、无外层错误）。
    pub fn all_succeeded(&self) -> bool {
        self.per_rule.iter().all(|r| r.succeeded)
    }

    /// 实际回收的字节数（失败 / 跳过不计）。
    pub fn cleaned_bytes(&self) -> u64 {
        self.per_rule.iter().map(|r| r.cleaned_bytes).sum()
    }

    /// 实际移除的条目数（清空目录按子项计）。
    pub fn cleaned_items(&self) -> u32 {
        self.per_rule.iter().map(|r| r.cleaned_items).sum()
    }

    /// 有失败条目的规则数。
    pub fn failed_rules(&self) -> usize {
        self.per_rule.iter().filter(|r| !r.succeeded).count()
    }

    /// 有护栏跳过条目的规则数（跳过不算失败，但要在界面上如实说明）。
    pub fn skipped_rules(&self) -> usize {
        self.per_rule.iter().filter(|r| r.skipped_items > 0).count()
    }

    /// 第一条失败原因（便于界面一行提示）。
    pub fn first_error(&self) -> Option<&str> {
        self.per_rule
            .iter()
            .find_map(|r| r.error.as_deref())
    }
}

/// 对指定规则的 id 集合执行一次真实清理，返回每条规则的报告。
///
/// **只清传入的 id**：界面上没勾选的规则不会被碰到。未知 id 直接忽略（规则集
/// 变了也不会误伤）。并行度由 `sr_core::scan::degree_of_parallelism()` 决定，
/// 每个工作线程持有独立的 [`Session`]（测量缓存互不干扰），共用同一个
/// `recycler`（回收站删除本身是线程安全的）。
///
/// 所有删除都经过 `sr_core::clean::clean_rule` → `DeletablePath::validate`
/// 护栏闸门：未通过护栏的路径只会记为 `Skipped`，绝不被删除。
///
/// `on_rule_done` 收到的是已完成条数（从 1 开始）。它在**工作线程**上被调用，
/// 必须轻量且线程安全：只做原子写，不要阻塞。多线程下送达顺序不保证严格递增，
/// 接收方应自行取最大值（`AtomicUsize::fetch_max`）；50ms 节流由 UI 负责。
pub fn clean_ids_with_progress<R, F>(ids: &[String], recycler: &R, on_rule_done: F) -> CleanSummary
where
    R: Recycler + Sync,
    F: Fn(usize) + Sync,
{
    // id → 规则：只保留真实存在的规则，顺序跟随传入 id。
    let catalog = builtin::items();
    let targets: Vec<&RuleItem> = ids
        .iter()
        .filter_map(|id| catalog.iter().find(|it| &it.id == id))
        .collect();

    if targets.is_empty() {
        return CleanSummary {
            per_rule: Vec::new(),
        };
    }

    let dop = sr_core::scan::degree_of_parallelism()
        .max(1)
        .min(targets.len());
    if dop == 1 {
        let mut session = sr_core::scan::Session::new();
        session.begin();
        let mut out = Vec::with_capacity(targets.len());
        for (i, item) in targets.iter().enumerate() {
            out.push(clean_rule(item, &mut session, ScanScope::CurrentUser, recycler));
            on_rule_done(i + 1);
        }
        return CleanSummary { per_rule: out };
    }

    // 结果按输入顺序占位；工作线程用原子递增领号，拿到结果后短锁写回槽位。
    let slots: std::sync::Mutex<Vec<Option<CleanReport>>> = std::sync::Mutex::new({
        let mut v = Vec::with_capacity(targets.len());
        v.resize_with(targets.len(), || None);
        v
    });
    let next = std::sync::atomic::AtomicUsize::new(0);
    let completed = std::sync::atomic::AtomicUsize::new(0);

    std::thread::scope(|s| {
        for _ in 0..dop {
            let next_ref = &next;
            let slots_ref = &slots;
            let completed_ref = &completed;
            let on_done_ref = &on_rule_done;
            let targets_ref = &targets;
            s.spawn(move || {
                let mut session = sr_core::scan::Session::new();
                session.begin();
                loop {
                    let i = next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= targets_ref.len() {
                        break;
                    }
                    let report = clean_rule(
                        targets_ref[i],
                        &mut session,
                        ScanScope::CurrentUser,
                        recycler,
                    );
                    if let Ok(mut guard) = slots_ref.lock() {
                        guard[i] = Some(report);
                    }
                    let n = completed_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                    on_done_ref(n);
                }
            });
        }
    });

    let slots = slots.into_inner().unwrap_or_default();
    CleanSummary {
        per_rule: slots.into_iter().map(|s| s.unwrap_or_default()).collect(),
    }
}

/// 把清理结果回填进规则列表（按 `rule_id` 匹配），并重算选择与结果面板。
///
/// 只扣减**已回收**的量（`cleaned_bytes` / `cleaned_items`）：失败 / 跳过 /
/// 因占用没清掉的项继续留在列表里，用户可以再试一次 —— 界面数字始终与
/// 磁盘上真实消失的量一致，不虚报「已清理」。
pub fn apply_clean_outcome(state: &mut AppState, summary: &CleanSummary) {
    use std::collections::HashMap;
    let by_id: HashMap<&str, (u64, u32)> = summary
        .per_rule
        .iter()
        .map(|r| (r.rule_id.as_str(), (r.cleaned_bytes, r.cleaned_items)))
        .collect();
    for row in &mut state.rules {
        if let Some((bytes, items)) = by_id.get(row.id.as_str()) {
            row.size_bytes = row.size_bytes.saturating_sub(*bytes);
            row.item_count = row.item_count.saturating_sub(*items);
        }
    }
    state.recompute_selection();
    state.result = build_result(&state.rules);
}

pub(crate) fn build_result(rules: &[RuleRow]) -> ScanResult {
    let total_bytes = rules.iter().map(|r| r.size_bytes).sum();
    let total_items = rules.iter().map(|r| r.item_count).sum();

    // 分类汇总：只列**真实命中**的桶（有字节或有条目）。
    //
    // UI 契约的 `Category` 有 5 个值，但底层 `ui_bucket()` 只产出 4 个
    // （`system_junk` / `old_versions` / `temp` / `app_cache`）——`logs`
    // 是恒空的历史遗留桶。这里过滤掉空桶，既不再出现「logs 恒为 0」的
    // 假桶，也让「分类汇总加总 == total」一眼可见。
    let mut by_category: Vec<(Category, u64, u32)> = Category::ALL
        .iter()
        .map(|c| {
            let b: u64 = rules
                .iter()
                .filter(|r| r.category == *c)
                .map(|r| r.size_bytes)
                .sum();
            let n: u32 = rules
                .iter()
                .filter(|r| r.category == *c)
                .map(|r| r.item_count)
                .sum();
            (*c, b, n)
        })
        .filter(|(_, b, n)| *b > 0 || *n > 0)
        .collect();
    by_category.sort_by_key(|a| std::cmp::Reverse(a.1));

    // Top 大项：默认列到 50 行（面板可滚动，见 progress.rs），
    // 不再硬截断到 20 —— 让用户在列表里找得到 `#Windows日志` 这类大项。
    let mut top_items: Vec<RuleRow> = rules.iter().filter(|r| r.size_bytes > 0).cloned().collect();
    top_items.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    top_items.truncate(50);

    ScanResult {
        total_bytes,
        total_items,
        by_category,
        top_items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_has_167_real_rules_with_no_sizes() {
        assert!(rules_available(), "真实规则应已装载");
        let s = initial_state();
        assert_eq!(s.rules.len(), 167, "初始列表应为 167 条真实规则");
        assert_eq!(s.phase, Phase::Ready);
        assert!(
            s.rules.iter().all(|r| r.size_bytes == 0 && r.item_count == 0),
            "启动时不应有任何命中量（不读盘）"
        );
        assert_eq!(s.result.total_bytes, 0);
        assert_eq!(s.selected_bytes, 0);
    }

    #[test]
    fn level_distribution_matches_baseline() {
        let s = initial_state();
        let count = |l: Level| s.rules.iter().filter(|r| r.level == l).count();
        let dist = (count(Level::L0), count(Level::L1), count(Level::L2), count(Level::L3));
        assert_eq!(dist, (2, 64, 85, 16), "级别分布应为 L0=2/L1=64/L2=85/L3=16");
    }

    #[test]
    fn l3_rows_are_risky_and_unchecked() {
        for r in initial_state().rules.iter().filter(|r| r.level == Level::L3) {
            assert!(r.risky, "L3 应标记为 risky: {}", r.id);
            assert_eq!(r.checked, TriState::Unchecked, "L3 应默认不勾: {}", r.id);
        }
    }

    #[test]
    fn every_row_lands_in_a_real_bucket() {
        for r in initial_state().rules {
            assert!(
                Category::ALL.contains(&r.category),
                "分类非法: {:?}",
                r.category
            );
        }
    }

    #[test]
    fn category_sum_equals_total_and_drops_empty_buckets() {
        // 构造一组命中：两条落到 system_junk、一条落到 app_cache。
        let mut rules = initial_state().rules;
        for r in &mut rules {
            r.size_bytes = 0;
            r.item_count = 0;
        }
        rules[0].category = Category::SystemJunk;
        rules[0].size_bytes = 100;
        rules[0].item_count = 2;
        rules[1].category = Category::SystemJunk;
        rules[1].size_bytes = 30;
        rules[1].item_count = 1;
        rules[2].category = Category::AppCache;
        rules[2].size_bytes = 70;
        rules[2].item_count = 3;

        let res = build_result(&rules);
        assert_eq!(res.total_bytes, 200);
        assert_eq!(res.total_items, 6);
        // 分类加总必须等于 total（问题 1 的核对口径）。
        let cat_sum: u64 = res.by_category.iter().map(|(_, b, _)| *b).sum();
        assert_eq!(cat_sum, res.total_bytes, "分类加总应等于 total");
        // 没有命中的桶（logs / old_versions / temp）不应出现。
        assert!(
            res.by_category.iter().all(|(_, b, n)| *b > 0 || *n > 0),
            "不应出现空桶: {:?}",
            res.by_category
        );
        assert_eq!(res.by_category.len(), 2, "只应有 system_junk + app_cache");
        // Top 项只列有命中的规则。
        assert!(res.top_items.iter().all(|r| r.size_bytes > 0));
        assert_eq!(res.top_items.len(), 3);
    }

    #[test]
    fn row_toggle_plan_arms_first_click_on_unchecked_l3() {
        // 未勾选、未待确认的 L3 行：第一次点击只登记待确认，不勾选。
        assert_eq!(
            row_toggle_plan(Level::L3, false, false),
            RowTogglePlan::ArmL3Pending
        );
    }

    #[test]
    fn row_toggle_plan_toggles_second_click_on_l3() {
        // 已待确认的 L3 行：第二次点击才真正切换勾选态。
        assert_eq!(
            row_toggle_plan(Level::L3, false, true),
            RowTogglePlan::Toggle
        );
    }

    #[test]
    fn row_toggle_plan_unchecks_l3_without_confirm() {
        // 已勾选的 L3 行：取消勾选无需二次确认。
        assert_eq!(row_toggle_plan(Level::L3, true, false), RowTogglePlan::Toggle);
        assert_eq!(row_toggle_plan(Level::L3, true, true), RowTogglePlan::Toggle);
    }

    #[test]
    fn row_toggle_plan_keeps_non_l3_single_click() {
        // 非 L3 行：任何情况都是单击直接切换，绝不被二次确认拦下。
        for level in [Level::L0, Level::L1, Level::L2] {
            for checked in [true, false] {
                for pending in [true, false] {
                    assert_eq!(
                        row_toggle_plan(level, checked, pending),
                        RowTogglePlan::Toggle,
                        "{level:?} checked={checked} pending={pending} 应单击直接切换"
                    );
                }
            }
        }
    }
}
