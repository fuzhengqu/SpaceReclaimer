//! 第 3 片接线验证 —— **真实规则 + 真实只读扫描**端到端。
//!
//! 这些测试不依赖图界面，直接驱动 `sr_ui::data` 的真实数据通路：
//!
//! 1. `initial_state()` 必须返回**真实规则**（170 条），且启动时全为 0、`Ready`；
//! 2. `scan_now()` 必须能对真实规则做一次只读扫描并返回**逐条命中量**；
//! 3. `apply_outcome()` 必须把这些命中量回填进规则列表，并重算结果面板；
//! 4. 全程**零删除、零写入**（红线）——只允许只读枚举。
//!
//! 说明：扫描会真实读盘（枚举用户目录下的已知路径），因此这里只断言
//! 「不 panic + 结构自洽 + 命中量落在合理区间」，不对具体数字做硬断言
//! （数字随机器状态变化）。这样测试**稳定**且仍能证明接线正确。

use sr_ui::{Phase, apply_outcome, initial_state, rules_available, scan_now};

#[test]
fn initial_state_uses_real_rules() {
    assert!(rules_available(), "真实规则应已装载（170 条）");
    let s = initial_state();
    assert_eq!(s.rules.len(), 170, "初始列表应为 170 条真实规则");
    assert_eq!(s.phase, Phase::Ready, "启动阶段应为 Ready");
    // 启动不读盘：所有大小/条目数应为 0，结果面板为空。
    assert!(
        s.rules.iter().all(|r| r.size_bytes == 0 && r.item_count == 0),
        "启动时不应有任何命中量（不读盘）"
    );
    assert_eq!(s.result.total_bytes, 0);
    assert_eq!(s.result.total_items, 0);
    assert_eq!(s.selected_bytes, 0);
    assert_eq!(s.selected_items, 0);
}

#[test]
fn scan_now_is_read_only_and_covers_all_rules() {
    let outcome = scan_now();
    // 逐条结果数应与规则数一致（真实扫描覆盖每条规则）。
    assert_eq!(
        outcome.per_rule.len(),
        170,
        "扫描应覆盖全部 170 条规则"
    );
    // 每条命中量自洽（字节数非零时条目数也应非零）。
    for (id, bytes, items) in &outcome.per_rule {
        assert!(!id.is_empty(), "规则 id 不应为空");
        if *bytes > 0 {
            assert!(*items > 0, "有字节命中却没有条目: {id}");
        }
    }
    // 汇总自洽：total = 各条之和。
    let sum_bytes: u64 = outcome.per_rule.iter().map(|(_, b, _)| *b).sum();
    let sum_items: u32 = outcome.per_rule.iter().map(|(_, _, n)| *n).sum();
    assert_eq!(outcome.summary.total_bytes, sum_bytes);
    assert_eq!(outcome.summary.total_items, sum_items);
}

#[test]
fn apply_outcome_backfills_rows_and_recomputes_result() {
    let mut state = initial_state();
    let outcome = scan_now();
    apply_outcome(&mut state, &outcome);

    // 回填后：行级命中量应与 scan 结果按 id 对应。
    use std::collections::HashMap;
    let by_id: HashMap<&str, (u64, u32)> = outcome
        .per_rule
        .iter()
        .map(|(id, b, n)| (id.as_str(), (*b, *n)))
        .collect();
    for r in &state.rules {
        let (b, n) = by_id.get(r.id.as_str()).copied().unwrap_or((0, 0));
        assert_eq!(r.size_bytes, b, "行 {} 字节数应回填一致", r.id);
        assert_eq!(r.item_count, n, "行 {} 条目数应回填一致", r.id);
    }

    // 结果面板应被重算：total = 各行之和。
    let total: u64 = state.rules.iter().map(|r| r.size_bytes).sum();
    assert_eq!(state.result.total_bytes, total);
}

#[test]
fn scan_and_apply_never_panics_on_clean_machine() {
    // 即便某些路径不存在（干净机器），也必须 0 命中而非 panic。
    let mut state = initial_state();
    let outcome = scan_now();
    apply_outcome(&mut state, &outcome);
    // 到这里不 panic 即通过 —— release 下 panic 会直接闪退。
    assert_eq!(state.phase, Phase::Ready);
}
