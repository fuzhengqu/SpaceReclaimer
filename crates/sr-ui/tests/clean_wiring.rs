//! 第 6 片接线验证 —— **选择 → 清理** 的无头证据。
//!
//! 清理是唯一会动磁盘的路径，因此这里不碰真实回收站：注入假 `Recycler`
//! 只记录「本来要删什么」，把三件事分开验证：
//!
//! 1. [`clean_gate`]：勾选集合 → 要清的规则 id，未勾选 / 空项不参与；
//! 2. L3 风险项**未经确认绝不进入清理**（红线：宁可不做，不可错做）；
//! 3. [`apply_clean_outcome`]：只扣减**真正回收**的量，失败项留在列表里。
//!
//! 「到底删没删对」由 `sr-core` 的 `clean.rs` 单测 + `live_clean` 实测覆盖，
//! 本文件只保证界面这一侧把范围算对、把风险拦住、把数字算实。

use std::sync::Mutex;

use sr_core::{DeletablePath, Recycler};
use sr_ui::{
    CleanGate, CleanSummary, apply_clean_outcome, clean_gate, clean_ids_with_progress,
    initial_state,
};
use sr_ui::{Level, TriState};

/// 假回收站：只记录调用，不碰磁盘。
#[derive(Default)]
struct FakeRecycler {
    deleted: Mutex<Vec<String>>,
    emptied: Mutex<Vec<String>>,
    truncated: Mutex<Vec<String>>,
}

impl FakeRecycler {
    fn touched(&self) -> usize {
        self.deleted.lock().map(|v| v.len()).unwrap_or(0)
            + self.emptied.lock().map(|v| v.len()).unwrap_or(0)
            + self.truncated.lock().map(|v| v.len()).unwrap_or(0)
    }
}

impl Recycler for FakeRecycler {
    fn delete(&self, target: &DeletablePath) -> Result<(), String> {
        if let Ok(mut v) = self.deleted.lock() {
            v.push(target.full_path().to_string());
        }
        Ok(())
    }

    fn empty_directory(&self, target: &DeletablePath) -> Result<u32, String> {
        if let Ok(mut v) = self.emptied.lock() {
            v.push(target.full_path().to_string());
        }
        Ok(0)
    }

    fn truncate(&self, target: &DeletablePath) -> Result<(), String> {
        if let Ok(mut v) = self.truncated.lock() {
            v.push(target.full_path().to_string());
        }
        Ok(())
    }
}

/// 造一条「有内容、已勾选」的规则；`level` 决定它是否触发 L3 门。
fn arm(state: &mut sr_ui::AppState, idx: usize, bytes: u64, items: u32, level: Level) {
    let row = &mut state.rules[idx];
    row.size_bytes = bytes;
    row.item_count = items;
    row.checked = TriState::Checked;
    row.level = level;
}

#[test]
fn gate_nothing_when_nothing_checked() {
    let state = initial_state();
    // 刚启动：170 条规则、全 0、全未勾选。
    assert_eq!(clean_gate(&state.rules, false), CleanGate::Nothing);
    assert_eq!(clean_gate(&state.rules, true), CleanGate::Nothing);
}

#[test]
fn gate_ignores_unchecked_and_empty_rows() {
    let mut state = initial_state();
    // 第 0 条：勾选且有内容 → 应被清。
    arm(&mut state, 0, 1024, 3, Level::L1);
    // 第 1 条：勾选但为空（扫描后没东西）→ 不参与，白跑一遍枚举没意义。
    state.rules[1].checked = TriState::Checked;
    state.rules[1].size_bytes = 0;
    state.rules[1].item_count = 0;
    // 第 2 条：有内容但没勾选 → 绝不碰。
    state.rules[2].size_bytes = 4096;
    state.rules[2].item_count = 9;
    state.rules[2].checked = TriState::Unchecked;

    let CleanGate::Proceed { ids } = clean_gate(&state.rules, false) else {
        panic!("应直接进入清理");
    };
    assert_eq!(ids, vec![state.rules[0].id.clone()], "只应包含勾选且非空的那一条");
}

#[test]
fn gate_blocks_l3_until_confirmed() {
    let mut state = initial_state();
    // 找一条真实的 L3 规则（规则集里存在 15 条），再找一条非 L3 的。
    let (l3_idx, safe_idx) = {
        let l3 = state
            .rules
            .iter()
            .position(|r| r.level == Level::L3)
            .expect("规则集里应有 L3 规则");
        let safe = state
            .rules
            .iter()
            .position(|r| r.level != Level::L3)
            .expect("规则集里应有非 L3 规则");
        (l3, safe)
    };

    // 只有安全项：直接放行。
    arm(&mut state, safe_idx, 2048, 5, Level::L1);
    let CleanGate::Proceed { ids } = clean_gate(&state.rules, false) else {
        panic!("只有安全项时应直接放行");
    };
    assert!(ids.contains(&state.rules[safe_idx].id));

    // 加上 L3：未确认 → 只报数量，不给 id（**拿不到 id 就不可能清理**）。
    arm(&mut state, l3_idx, 999, 1, Level::L3);
    assert_eq!(
        clean_gate(&state.rules, false),
        CleanGate::NeedsL3Confirm { count: 1 },
        "L3 未确认必须被拦在门外"
    );
    // 确认后两条都进清理，顺序跟随列表（不是勾选先后）。
    let mut expected = vec![safe_idx, l3_idx];
    expected.sort_unstable();
    let expected: Vec<String> = expected.into_iter().map(|i| state.rules[i].id.clone()).collect();
    assert_eq!(
        clean_gate(&state.rules, true),
        CleanGate::Proceed { ids: expected },
        "确认后两条都应进入清理"
    );
}

#[test]
fn clean_ids_ignores_unknown_and_empty_input() {
    let fake = FakeRecycler::default();

    // 空输入：什么也不做，也不应触碰回收站。
    let none = clean_ids_with_progress(&[], &fake, |_| {});
    assert!(none.per_rule.is_empty());
    assert_eq!(fake.touched(), 0);

    // 未知 id：静默忽略（规则集变了也不会误伤别的东西）。
    let unknown = clean_ids_with_progress(&["不存在的规则".to_string()], &fake, |_| {});
    assert!(unknown.per_rule.is_empty(), "未知 id 不应产出报告");
    assert_eq!(fake.touched(), 0, "未知 id 绝不能触发任何删除调用");
    assert!(unknown.all_succeeded());
    assert_eq!(unknown.cleaned_bytes(), 0);
}

#[test]
fn apply_clean_outcome_deducts_only_really_cleaned() {
    use sr_core::CleanReport;

    let mut state = initial_state();

    // 两条规则都「有内容、已勾选」。
    arm(&mut state, 0, 10_000, 10, Level::L1);
    arm(&mut state, 1, 5_000, 4, Level::L1);
    state.recompute_selection();
    assert_eq!(state.selected_bytes, 15_000);

    // 第 0 条全清成功；第 1 条只清掉一半、另有失败项。
    let summary = CleanSummary {
        per_rule: vec![
            CleanReport {
                rule_id: state.rules[0].id.clone(),
                cleaned_bytes: 10_000,
                cleaned_items: 10,
                succeeded: true,
                ..Default::default()
            },
            CleanReport {
                rule_id: state.rules[1].id.clone(),
                cleaned_bytes: 2_000,
                cleaned_items: 1,
                failed_bytes: 3_000,
                failed_items: 3,
                succeeded: false,
                error: Some("模拟：回收站拒绝".to_string()),
                ..Default::default()
            },
        ],
    };
    apply_clean_outcome(&mut state, &summary);

    // 成功项清零；失败项只扣掉真的清掉的那部分，剩下的留在列表里能再试。
    assert_eq!(state.rules[0].size_bytes, 0);
    assert_eq!(state.rules[0].item_count, 0);
    assert_eq!(state.rules[1].size_bytes, 3_000);
    assert_eq!(state.rules[1].item_count, 3);

    // 结果面板与选择量必须跟着重算，且与行级数字一致。
    let sum: u64 = state.rules.iter().map(|r| r.size_bytes).sum();
    assert_eq!(state.result.total_bytes, sum);
    assert_eq!(state.result.total_bytes, 3_000);
    assert_eq!(state.selected_bytes, 3_000, "界面数字要与磁盘上真实剩余一致");
    assert_eq!(state.selected_items, 3);

    // 汇总口径：失败与跳过分开说。
    assert!(!summary.all_succeeded());
    assert_eq!(summary.cleaned_bytes(), 12_000);
    assert_eq!(summary.failed_rules(), 1);
    assert_eq!(summary.skipped_rules(), 0);
    assert_eq!(summary.first_error(), Some("模拟：回收站拒绝"));
}
