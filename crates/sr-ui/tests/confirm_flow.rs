//! 0.08 新增 —— **清理前逐条确认弹窗**的无头证据。
//!
//! 0.08 把「L3 高风险项二次确认」从列表的行内小按钮搬到了清理前的逐条弹窗
//! （[`ConfirmFlow`]）。行内能点掉的东西不可信，所以核心不变量改成在弹窗流程里
//! 用纯逻辑证明：
//!
//! 1. L3 项**未经「允许」绝不进入清理**（0.09 起弹窗只剩「允许清理」，
//!    没问过的 L3 不推进一步就进不了允许清单，红线不可退让）；
//! 2. 安全项（L0/L1/L2）不逐条问，收在一个汇总确认里；
//! 3. 「确认即永久记住」的记忆命中后，那条 L3 不再弹窗、直接算允许；
//! 4. 记忆的序列化 / 解析往返稳定，坏 JSON 静默降级为空记忆（绝不阻断清理）。

use sr_ui::confirm_memory::{ConfirmMemory, parse, serialize};
use sr_ui::{ConfirmFlow, ConfirmStep, Level, TriState, initial_state};

/// 造一条「有内容、已勾选」的规则；`level` 决定它是 L3 还是安全项。
fn arm(state: &mut sr_ui::AppState, idx: usize, bytes: u64, level: Level) {
    let row = &mut state.rules[idx];
    row.size_bytes = bytes;
    row.item_count = 1;
    row.checked = TriState::Checked;
    row.level = level;
}

/// 干净起点：`initial_state` 会按规则元数据预勾一批安全项，这里清空全部勾选，
/// 让每个用例只面对自己 arm 的行。
fn fresh() -> sr_ui::AppState {
    let mut s = initial_state();
    uncheck_all(&mut s);
    s
}

/// 把全部勾选清掉。
fn uncheck_all(state: &mut sr_ui::AppState) {
    for r in state.rules.iter_mut() {
        r.checked = TriState::Unchecked;
    }
}

/// 空的「本次会话已确认」集合：多数用例不关心会话去重，统一用它。
fn no_session() -> std::collections::HashSet<String> {
    std::collections::HashSet::new()
}

/// 找一条真实规则（按 level 有没有都行），返回它的 id 与下标。
fn pick(state: &sr_ui::AppState, level: Level, nth: usize) -> (usize, String) {
    let mut seen = 0;
    for (i, r) in state.rules.iter().enumerate() {
        if r.level == level {
            if seen == nth {
                return (i, r.id.clone());
            }
            seen += 1;
        }
    }
    panic!("规则集里没有第 {nth} 条 {level:?} 规则");
}

#[test]
fn unasked_l3_never_reaches_clean() {
    let mut state = fresh();
    let (l3_idx, l3_id) = pick(&state, Level::L3, 0);
    arm(&mut state, l3_idx, 4096, Level::L3);

    // 构造后第一步就是问这条 L3。
    let mut flow = ConfirmFlow::build(&state, |_| false, &no_session());
    match flow.next_step() {
        ConfirmStep::AskL3 { index, total } => {
            assert_eq!((index, total), (1, 1), "唯一的 L3 应是「第 1 / 1 项」");
        }
        other => panic!("应逐条问 L3，实际 {other:?}"),
    }
    assert_eq!(flow.current_l3(), Some(l3_id.as_str()));

    // 还没点「允许清理」：这条 L3 **绝不能**出现在允许清单里。
    assert!(
        !flow.allowed_ids().contains(&l3_id),
        "未确认的 L3 不得进入清理"
    );

    // 用户点「允许清理」（0.09 起无参数，只有「允许」这一条路径）。
    flow.advance();
    let step = flow.next_step();
    let ConfirmStep::Ready { allowed } = step else {
        panic!("问完后应就绪，实际 {step:?}");
    };
    assert!(
        allowed.contains(&l3_id),
        "允许后的 L3 应进入清理：{allowed:?}"
    );
}

#[test]
fn every_asked_l3_enters_clean() {
    let mut state = fresh();
    let (a_idx, a_id) = pick(&state, Level::L3, 0);
    let (b_idx, b_id) = pick(&state, Level::L3, 1);
    // 让 b 在列表里排在 a 后面（跟随列表顺序）。
    let (first, second) = if a_idx < b_idx {
        ((a_idx, a_id), (b_idx, b_id))
    } else {
        ((b_idx, b_id), (a_idx, a_id))
    };
    arm(&mut state, first.0, 100, Level::L3);
    arm(&mut state, second.0, 200, Level::L3);

    let mut flow = ConfirmFlow::build(&state, |_| false, &no_session());
    assert_eq!(flow.l3_total(), 2);
    // 逐条问、逐条允许。
    assert_eq!(flow.current_l3(), Some(first.1.as_str()));
    flow.advance();
    assert_eq!(flow.current_l3(), Some(second.1.as_str()));
    flow.advance();

    let ConfirmStep::Ready { allowed } = flow.next_step() else {
        panic!("两条 L3 问完应就绪");
    };
    assert!(allowed.contains(&first.1), "被允许的 L3 应进入清理");
    assert!(allowed.contains(&second.1), "被允许的 L3 应进入清理");
}

#[test]
fn safe_rows_go_through_one_summary_not_per_row() {
    let mut state = fresh();
    let (s1, _) = pick(&state, Level::L1, 0);
    let (s2, _) = pick(&state, Level::L2, 0);
    arm(&mut state, s1, 512, Level::L1);
    arm(&mut state, s2, 256, Level::L2);

    let flow = ConfirmFlow::build(&state, |_| false, &no_session());
    // 没有 L3 → 直接给一个汇总确认（两条安全项），不是逐条。
    match flow.next_step() {
        ConfirmStep::AskSafe { count } => assert_eq!(count, 2),
        other => panic!("只有安全项时应汇总确认，实际 {other:?}"),
    }
    assert_eq!(flow.safe_count(), 2);
    assert_eq!(flow.l3_total(), 0);
}

#[test]
fn no_selection_is_nothing() {
    let state = fresh(); // 全未勾选
    let flow = ConfirmFlow::build(&state, |_| false, &no_session());
    assert_eq!(flow.next_step(), ConfirmStep::Nothing);
}

#[test]
fn checked_rows_count_even_with_zero_size() {
    let mut state = fresh();
    // 0.09 起：只认勾选状态，`size_bytes` 只用于显示 —— 勾上即算待清理，
    // 不再因「0 B」被静默跳过（这正是 0.08 实测「没弹窗」的真凶）。
    let (l3_idx, l3_id) = pick(&state, Level::L3, 0);
    let row = &mut state.rules[l3_idx];
    row.checked = TriState::Checked;
    row.size_bytes = 0;
    row.item_count = 0;
    row.level = Level::L3;

    let mut flow = ConfirmFlow::build(&state, |_| false, &no_session());
    match flow.next_step() {
        ConfirmStep::AskL3 { index, total } => assert_eq!((index, total), (1, 1)),
        other => panic!("0 B 的已勾选 L3 仍应弹窗，实际 {other:?}"),
    }
    flow.advance();
    let ConfirmStep::Ready { allowed } = flow.next_step() else {
        panic!("允许后应就绪");
    };
    assert!(allowed.contains(&l3_id), "0 B 的已勾选 L3 允许后应进清理");
}

#[test]
fn session_confirmed_l3_is_not_asked_again() {
    let mut state = fresh();
    let (l3_idx, l3_id) = pick(&state, Level::L3, 0);
    arm(&mut state, l3_idx, 4096, Level::L3);

    // 这条 L3 在「勾选那一刻」已经确认过 → 清理前不再重复问。
    let mut session = std::collections::HashSet::new();
    session.insert(l3_id.clone());
    let flow = ConfirmFlow::build(&state, |_| false, &session);
    assert_eq!(flow.l3_total(), 0, "本会话已确认的 L3 不再进队列");
    let step = flow.next_step();
    let ConfirmStep::Ready { allowed } = step else {
        panic!("本会话已确认且无安全项时应直接就绪，实际 {step:?}");
    };
    assert!(allowed.contains(&l3_id), "本会话已确认的 L3 应算允许");
}

#[test]
fn remembered_l3_is_not_asked_and_counts_as_allowed() {
    let mut state = fresh();
    let (l3_idx, l3_id) = pick(&state, Level::L3, 0);
    arm(&mut state, l3_idx, 4096, Level::L3);

    // 记忆里已有这条 → 不再逐条问，直接算允许。
    let flow = ConfirmFlow::build(&state, |id| id == l3_id, &no_session());
    assert_eq!(flow.remembered_allowed(), 1, "记忆命中数应被统计");
    assert_eq!(flow.l3_total(), 0, "记忆命中的 L3 不再进队列");
    let step = flow.next_step();
    let ConfirmStep::Ready { allowed } = step else {
        panic!("记忆命中且无安全项时应直接就绪，实际 {step:?}");
    };
    assert_eq!(allowed, vec![l3_id.clone()]);
}

#[test]
fn allow_all_l3_fills_the_queue() {
    let mut state = fresh();
    let (a_idx, _) = pick(&state, Level::L3, 0);
    let (b_idx, _) = pick(&state, Level::L3, 1);
    let (c_idx, _) = pick(&state, Level::L3, 2);
    arm(&mut state, a_idx, 10, Level::L3);
    arm(&mut state, b_idx, 20, Level::L3);
    arm(&mut state, c_idx, 30, Level::L3);

    // 「全部允许」→ 三条都进允许清单。
    let mut allow = ConfirmFlow::build(&state, |_| false, &no_session());
    allow.allow_all_l3();
    let ConfirmStep::Ready { allowed } = allow.next_step() else {
        panic!("全部允许后应就绪");
    };
    assert_eq!(allowed.len(), 3);
}

/// 「确认即永久记住」端到端：一条 L3 允许过一次后，把它记进持久记忆，
/// 下一次扫描（`ConfirmFlow::build` 喂真实记忆）就不再弹窗、直接算允许。
///
/// 这条把 0.09 的核心语义钉死：**弹窗只有「允许清理」一个按钮，
/// 允许 = 写盘永久记住**（旧的「以后不再询问」勾选框已删除）。
#[test]
fn allow_once_persists_so_next_scan_does_not_ask_again() {
    let mut state = fresh();
    let (l3_idx, l3_id) = pick(&state, Level::L3, 0);
    arm(&mut state, l3_idx, 8192, Level::L3);

    // 第一次：逐条问这条 L3；用户允许 → 写进持久记忆（确认即记住）。
    let mut memory = ConfirmMemory::new();
    let mut flow = ConfirmFlow::build(&state, |id| memory.is_remembered(id), &no_session());
    match flow.next_step() {
        ConfirmStep::AskL3 { .. } => {}
        other => panic!("首次应弹窗问这条 L3，实际 {other:?}"),
    }
    let cur = flow.current_l3().map(str::to_string).expect("有当前 L3");
    memory.remember(&cur);
    flow.advance();
    let ConfirmStep::Ready { allowed } = flow.next_step() else {
        panic!("允许后应就绪");
    };
    assert!(allowed.contains(&l3_id), "允许过的 L3 应进清理");

    // 记忆经序列化往返后仍然命中（模拟重启读盘）。
    let memory = parse(&serialize(&memory));

    // 第二次扫描：同一条 L3 在记忆里 → 不再弹窗，直接算允许。
    let again = ConfirmFlow::build(&state, |id| memory.is_remembered(id), &no_session());
    assert_eq!(again.l3_total(), 0, "记忆命中的 L3 不再进队列");
    let ConfirmStep::Ready { allowed } = again.next_step() else {
        panic!("记忆命中且无安全项时应直接就绪");
    };
    assert_eq!(allowed, vec![l3_id], "记忆命中的 L3 直接算允许");
}

// ─────────────────────────── 记忆存储 ───────────────────────────

#[test]
fn memory_round_trips_through_json() {
    let mut mem = ConfirmMemory::new();
    mem.remember("rule-a");
    mem.remember("rule-b");
    // 幂等：重复记住不产生重复项。
    mem.remember("rule-a");
    assert_eq!(mem.len(), 2);

    let text = serialize(&mem);
    let back = parse(&text);
    assert_eq!(back, mem, "序列化 → 解析应还原同样的记忆");
    assert!(back.is_remembered("rule-a"));
    assert!(!back.is_remembered("rule-c"));
}

#[test]
fn empty_memory_serializes_and_parses() {
    let mem = ConfirmMemory::new();
    let text = serialize(&mem);
    let back = parse(&text);
    assert!(back.is_empty());
    assert_eq!(back, mem);
}

#[test]
fn bad_json_degrades_to_empty_memory() {
    // 坏内容永远只当「没有记忆」，绝不 panic、绝不阻断清理。
    for junk in [
        "",
        "not json",
        "{\"remembered\": [}",
        "{\"remembered\": \"oops\"}",
        "[1,2,3]",
        "{\"other\": [\"x\"]}",
    ] {
        let mem = parse(junk);
        assert!(mem.is_empty(), "坏 JSON 应降级为空记忆：{junk:?}");
    }
}

#[test]
fn escapes_survive_a_round_trip() {
    let mut mem = ConfirmMemory::new();
    mem.remember("weird\\path"); // 反斜杠
    mem.remember("quote\"inside"); // 双引号
    let back = parse(&serialize(&mem));
    assert_eq!(back, mem);
}

// ─────────────────── 0.1：勾选状态持久化（id → bool） ───────────────────

/// 新格式 `{"checked":{...}}` 能存 `true` 与 `false` 两种状态，往返一致。
#[test]
fn checked_state_round_trips_true_and_false() {
    let mut mem = ConfirmMemory::new();
    mem.set_checked("rule-on", true);
    mem.set_checked("rule-off", false);
    assert_eq!(mem.is_checked("rule-on"), Some(true));
    assert_eq!(mem.is_checked("rule-off"), Some(false));
    assert_eq!(mem.is_checked("rule-none"), None);

    let back = parse(&serialize(&mem));
    assert_eq!(back, mem, "勾选状态往返应一致");
    assert_eq!(back.is_checked("rule-on"), Some(true));
    assert_eq!(back.is_checked("rule-off"), Some(false));
}

/// `is_remembered` 只认 `Some(true)` —— 明确取消勾（`false`）与无记录都算「没记住」。
#[test]
fn is_remembered_only_for_checked_true() {
    let mut mem = ConfirmMemory::new();
    mem.set_checked("y", true);
    mem.set_checked("n", false);
    assert!(mem.is_remembered("y"));
    assert!(!mem.is_remembered("n"), "取消勾过的项不应算作已记住");
    assert!(!mem.is_remembered("missing"));
}

/// 旧格式（0.09 及更早的 `{"remembered":["a","b"]}`）升级后一律视为**已勾选**，
/// 避免升级到 0.1 后把用户先前的确认丢掉。
#[test]
fn legacy_remembered_array_migrates_to_checked_true() {
    let old = "{\n  \"remembered\": [\n    \"rule-a\",\n    \"rule-b\"\n  ]\n}\n";
    let mem = parse(old);
    assert_eq!(mem.is_checked("rule-a"), Some(true));
    assert_eq!(mem.is_checked("rule-b"), Some(true));
    assert!(mem.is_remembered("rule-a"));
    // 迁移后按新格式再写一遍，仍是已勾选。
    let back = parse(&serialize(&mem));
    assert_eq!(back.is_checked("rule-a"), Some(true));
    assert_eq!(back.len(), 2);
}

/// 新格式优先于旧格式：文件里同时存在两个键时认 `checked`。
#[test]
fn checked_object_wins_over_remembered_array() {
    let text = "{\"checked\":{\"a\":false},\"remembered\":[\"a\",\"b\"]}";
    let mem = parse(text);
    assert_eq!(mem.is_checked("a"), Some(false), "新格式应优先");
    assert_eq!(mem.is_checked("b"), None, "旧键不应再被读取");
}

// ─────────────────── 0.1：勾选那一刻的逐条确认队列 ───────────────────

/// 勾选那一刻的确认队列（勾单条 / 勾整个分类都走它）：按给定顺序逐条问，
/// **未经确认的 L3 绝不进允许清单**；全部问完即就绪。
#[test]
fn per_click_queue_asks_each_l3_in_order() {
    let ids = vec!["l3-a".to_string(), "l3-b".to_string(), "l3-c".to_string()];
    let mut flow = ConfirmFlow::for_l3_ids(&ids);

    // 从头问起，不能一开始就把任何一条算作允许。
    assert_eq!(flow.l3_total(), 3);
    assert_eq!(flow.current_l3(), Some("l3-a"));
    assert!(
        flow.allowed_ids().is_empty(),
        "还没确认任何一条，允许清单应为空"
    );

    // 逐条「确定」推进；每推进一条，该条才进入允许清单。
    for (i, want) in ids.iter().enumerate() {
        match flow.next_step() {
            ConfirmStep::AskL3 { index, total } => {
                assert_eq!((index, total), (i + 1, 3), "应问第 {} / 3 项", i + 1);
            }
            other => panic!("应继续逐条问，实际 {other:?}"),
        }
        assert_eq!(flow.current_l3(), Some(want.as_str()));
        flow.advance();
        assert!(
            flow.allowed_ids().contains(want),
            "确认过的 {want} 应进入允许清单"
        );
    }
    let ConfirmStep::Ready { allowed } = flow.next_step() else {
        panic!("三条都确认后应就绪");
    };
    assert_eq!(allowed, ids, "允许清单应等于确认顺序");
}

/// 中途「取消」（整轮停止）语义的纯逻辑证据：`ConfirmFlow` 本身不推进游标，
/// 未确认的 L3 仍留在允许清单外 —— 调用方只需丢弃该 flow 即可。
#[test]
fn unconfirmed_l3_stays_out_when_queue_interrupted() {
    let ids = vec!["l3-a".to_string(), "l3-b".to_string()];
    let mut flow = ConfirmFlow::for_l3_ids(&ids);
    // 只确认第一条就停。
    flow.advance();
    assert!(flow.allowed_ids().contains(&ids[0]));
    assert!(
        !flow.allowed_ids().contains(&ids[1]),
        "中途停止时未确认的 L3 不得进入清理"
    );
    // 剩下一条仍在等确认（仍未就绪）。
    assert_eq!(flow.current_l3(), Some("l3-b"));
    assert!(matches!(flow.next_step(), ConfirmStep::AskL3 { .. }));
}
