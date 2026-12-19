//! UI 投影 —— 把 `sr-core` 的规则与扫描结果，投影成 `sr-ui` 契约所需的**字符串形状**。
//!
//! `sr-ui::types` 是冻结的 UI 契约（`Category` / `Level` / `RuleRow` / `ScanResult` …）。
//! `sr-core` **不**依赖 `sr-ui`（否则会形成反向依赖）；取而代之，本模块产出
//! 与契约同形、但用**字符串 key**（`"app_cache"` / `"l0"`）表达分类与级别的视图结构，
//! 由 `sr-ui`（数据源适配层 `data.rs`）转成它自己的枚举。
//!
//! 这样 `sr-core` 保持不依赖 UI，`sr-ui::data` 做唯一的一层薄适配。

use crate::level::Level;
use crate::rules::RuleItem;
use crate::scan::ScanScope;

/// 一条规则的 UI 投影。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleView {
    pub id: String,
    pub title: String,
    /// 这条垃圾是怎么产生的。
    pub generated_by: String,
    /// 清理它有什么影响。
    pub impact: String,
    /// 路径模式（详情面板展示）。
    pub path_pattern: String,
    /// 分类 key（0.1 起为 12 个真实大类：`obsolete` / `system` / ... 见
    /// [`crate::category::RuleCategory::ui_category_key`]）。
    pub category_key: &'static str,
    /// 级别 key（`l0` / `l1` / `l2` / `l3`）。
    pub level_key: &'static str,
    pub size_bytes: u64,
    pub item_count: u32,
    /// 是否标记为有风险（L3 或规则显式标注）。
    pub risky: bool,
    /// 是否默认勾选。
    pub default_checked: bool,
    /// 规则显式豁免永久删除限制（仅临时/日志类）。
    pub allow_permanent_delete: bool,
    /// 是否为「卸载残留」规则（UI 可据此展示提示）。
    pub residue_for: Option<String>,
}

/// 由规则条目构造 UI 投影（不读盘，`size_bytes` / `item_count` 为 0）。
pub fn rule_view(item: &RuleItem) -> RuleView {
    RuleView {
        id: item.id.clone(),
        title: item.name.clone(),
        generated_by: item.description.clone(),
        impact: item
            .warning
            .clone()
            .filter(|w| !w.trim().is_empty())
            .unwrap_or_else(|| item.description.clone()),
        path_pattern: primary_pattern(item),
        category_key: item.category.ui_category_key(),
        level_key: level_key(item.level),
        size_bytes: 0,
        item_count: 0,
        risky: item.level == Level::L3,
        default_checked: item.level.default_checked(),
        allow_permanent_delete: item.allows_permanent_delete(),
        residue_for: item.applicable.as_ref().and_then(|a| a.residue_for.clone()),
    }
}

/// 规则列表 → UI 投影列表（不读盘）。
pub fn rule_views(items: &[RuleItem]) -> Vec<RuleView> {
    items.iter().map(rule_view).collect()
}

/// 级别 → key。
pub fn level_key(level: Level) -> &'static str {
    match level {
        Level::L0 => "l0",
        Level::L1 => "l1",
        Level::L2 => "l2",
        Level::L3 => "l3",
    }
}

/// 展示用「路径模式」：取第一条 `RulePath` 的根 + 查询（拼成通配形式）。
fn primary_pattern(item: &RuleItem) -> String {
    let Some(path) = item.paths.first() else {
        return String::new();
    };
    let root = path.root_path.trim_end_matches(['\\', '/']);
    match path.query.first() {
        Some(q) if !q.is_empty() => {
            let q = q.trim_start_matches(['\\', '/']);
            format!("{root}\\{q}")
        }
        _ => root.to_string(),
    }
}

/// 扫描结果的一项（每条规则一条）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanItemView {
    pub rule_id: String,
    pub size_bytes: u64,
    pub item_count: u32,
}

/// 一次完整扫描的汇总（与 `sr-ui::ScanResult` 同形，用 key 表达分类）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanSummary {
    pub total_bytes: u64,
    pub total_items: u32,
    /// 按分类桶汇总：(桶 key, 字节数, 条目数)。
    pub by_category: Vec<(&'static str, u64, u32)>,
    /// 每条规则的命中结果。
    pub per_rule: Vec<ScanItemView>,
}

/// 对一批规则执行只读扫描，汇总为 `ScanSummary`。
///
/// 只用 `std::fs` 只读枚举；无删除、无写入。内部按 [`crate::scan::degree_of_parallelism`]
/// 并发执行。
pub fn scan_all(items: &[RuleItem], scope: ScanScope) -> ScanSummary {
    scan_all_with_progress(items, scope, |_| {})
}

/// 与 [`scan_all`] 相同，另外把每条规则完成事件透传给 `on_rule_done`。
///
/// 参数语义见 [`crate::scan::scan_batch_parallel_with_progress`]：回调在工作线程上
/// 执行，只应做原子写之类的小动作，不要阻塞。
pub fn scan_all_with_progress<F>(items: &[RuleItem], scope: ScanScope, on_rule_done: F) -> ScanSummary
where
    F: Fn(usize) + Sync,
{
    let dop = crate::scan::degree_of_parallelism();
    let results = crate::scan::scan_batch_parallel_with_progress(items, scope, dop, on_rule_done);
    let mut summary = ScanSummary::default();
    for r in results {
        summary.total_bytes += r.found_bytes;
        summary.total_items += r.found_items;
        summary.per_rule.push(ScanItemView {
            rule_id: r.rule_id.clone(),
            size_bytes: r.found_bytes,
            item_count: r.found_items,
        });
    }
    summary.by_category = summarize_categories(items, &summary.per_rule);
    summary
}

/// 按分类桶汇总：(桶, 字节, 条目)。桶顺序固定为 UI 的 13 个细分类。
///
/// 0.1 起 UI 契约解冻为 13 个真实大类（与 `sr-ui::types::Category::ALL` 一致）。
fn summarize_categories(
    items: &[RuleItem],
    per_rule: &[ScanItemView],
) -> Vec<(&'static str, u64, u32)> {
    const BUCKETS: [&str; 13] = [
        "obsolete",
        "system",
        "old_versions",
        "win11",
        "driver_cache",
        "chat_office",
        "ai_agent",
        "dev_tools",
        "browser",
        "office_collab",
        "media",
        "security",
        "third_party",
    ];
    let mut sums: std::collections::HashMap<&'static str, (u64, u32)> =
        std::collections::HashMap::new();
    let by_id: std::collections::HashMap<&str, &ScanItemView> =
        per_rule.iter().map(|s| (s.rule_id.as_str(), s)).collect();
    for item in items {
        let bucket = item.category.ui_category_key();
        let entry = sums.entry(bucket).or_insert((0, 0));
        if let Some(s) = by_id.get(item.id.as_str()) {
            entry.0 += s.size_bytes;
            entry.1 += s.item_count;
        }
    }
    BUCKETS
        .iter()
        .map(|b| {
            let (bytes, n) = sums.get(b).copied().unwrap_or((0, 0));
            (*b, bytes, n)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::category::RuleCategory;
    use crate::rules::RulePath;

    fn item_with(cat: RuleCategory, level: Level) -> RuleItem {
        RuleItem {
            id: "r1".into(),
            name: "测试规则".into(),
            level,
            category: cat,
            description: "描述".into(),
            paths: vec![RulePath {
                root_path: r"%TEMP%".into(),
                query: vec!["*".into()],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn level_keys_map() {
        assert_eq!(level_key(Level::L0), "l0");
        assert_eq!(level_key(Level::L3), "l3");
    }

    #[test]
    fn rule_view_shapes() {
        let v = rule_view(&item_with(RuleCategory::ThirdParty, Level::L1));
        assert_eq!(v.category_key, "third_party");
        assert_eq!(v.level_key, "l1");
        assert!(v.default_checked);
        assert!(!v.risky);
        assert_eq!(v.path_pattern, r"%TEMP%\*");
    }

    #[test]
    fn l3_is_risky_and_unchecked() {
        let v = rule_view(&item_with(RuleCategory::OldVersionBackup, Level::L3));
        assert!(v.risky);
        assert!(!v.default_checked);
    }

    #[test]
    fn scan_all_on_unreadable_roots_is_zero() {
        let mut it = item_with(RuleCategory::ThirdParty, Level::L1);
        it.paths[0].root_path = r"Z:\definitely\not\here".into();
        let s = scan_all(&[it], ScanScope::CurrentUser);
        assert_eq!(s.total_bytes, 0);
        assert_eq!(s.by_category.len(), 13);
    }
}
