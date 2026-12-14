//! 真实规则源 —— 从 `rules/*.rules.xml` 装载 **171 条真实规则**。
//!
//! 这是 `sr-mock` 从「假数据」迈向「真实数据源」的第一步：规则列表不再是手写
//! 假条目，而是把仓库里既有的 6 个规则片段**编译期内嵌**（`include_str!`），
//! 用 `sr_core::rules::parse_str` 解析、合并成统一规则集，再经 `sr_core::rule_view`
//! 投影成 UI 契约（`RuleRow`）。
//!
//! ## 为什么内嵌而不是运行时读盘
//!
//! 目标形态是**单 exe 绿色版**：规则文件不能依赖安装目录摆放。`include_str!` 把
//! 6 个片段打进二进制，既满足绿色版，又让启动时**零读盘零解析开销**（解析只做一次
//! 惰性构造，见 `load_items`）。
//!
//! ## 与 `sr-core` 的关系
//!
//! `sr-core` **不**依赖 `sr-mock`（避免反向依赖），它产出字符串-key 的 `RuleView`；
//! 本模块是**唯一一层薄适配**，把 `RuleView` 转成 `sr-mock` 自己的枚举（`Category` /
//! `Level`）。同时保留原始 `RuleItem` 列表，供真实扫描用（`scan_all` 需要 `RuleItem`）。

use std::sync::OnceLock;

use sr_core::rules::{RuleDocument, RuleItem, parse_str};
use sr_core::view::{RuleView, rule_view};

use crate::types::{Category, IconRef, Level, RuleRow, TriState};

/// 内嵌的 6 个规则片段（文件名与仓库 `rules/` 下一致，注意顺序即排序后顺序）。
///
/// 顺序按 `OrdinalIgnoreCase` 文件名升序 —— 与 `sr_core::load_directory` 一致，
/// 保证内嵌装载与目录装载产出**同序**（便于对照验证）。
const FRAGMENTS: [(&str, &str); 6] = [
    (
        "frag-01-baseline.rules.xml",
        include_str!("../../../rules/frag-01-baseline.rules.xml"),
    ),
    (
        "frag-02-win11.rules.xml",
        include_str!("../../../rules/frag-02-win11.rules.xml"),
    ),
    (
        "frag-03-thirdparty.rules.xml",
        include_str!("../../../rules/frag-03-thirdparty.rules.xml"),
    ),
    (
        "frag-04-chat-office.rules.xml",
        include_str!("../../../rules/frag-04-chat-office.rules.xml"),
    ),
    (
        "frag-05-ai.rules.xml",
        include_str!("../../../rules/frag-05-ai.rules.xml"),
    ),
    (
        "frag-06-residue.rules.xml",
        include_str!("../../../rules/frag-06-residue.rules.xml"),
    ),
];

/// 惰性装载的真实规则条目（`RuleItem`）。
///
/// 全进程只解析一次；解析失败时返回**空列表**（调用方回落假数据）。
static ITEMS: OnceLock<Vec<RuleItem>> = OnceLock::new();

/// 惰性装载的真实规则视图（`RuleView`，与 `ITEMS` 同序同长）。
static VIEWS: OnceLock<Vec<RuleView>> = OnceLock::new();

/// 装载真实规则条目；失败返回空列表（不 panic —— release 下 panic 即闪退）。
///
/// 每个片段独立解析：单个片段解析失败时**跳过该片段**（记录到 stderr），
/// 其余片段仍能装载 —— 与旧版「解析错误收集进 ValidationResult」的容错一致，
/// 宁可少一条规则，也不能整盘装载失败。
fn load_items() -> &'static Vec<RuleItem> {
    ITEMS.get_or_init(|| {
        let mut merged = RuleDocument::default();
        for (name, xml) in FRAGMENTS {
            match parse_str(xml) {
                Ok(mut doc) => {
                    for mut it in doc.items.drain(..) {
                        it.source_file = name.to_string();
                        merged.items.push(it);
                    }
                }
                Err(e) => {
                    eprintln!("[sr-mock] 规则片段解析失败，已跳过: {name}: {e}");
                }
            }
        }
        merged.items
    })
}

/// 装载真实规则视图（`RuleView`），与 `load_items()` 同序同长。
fn load_views() -> &'static Vec<RuleView> {
    VIEWS.get_or_init(|| load_items().iter().map(rule_view).collect())
}

/// 真实规则条目列表（供扫描与展开使用）。装载失败时为空。
pub fn items() -> &'static [RuleItem] {
    load_items()
}

/// 真实规则视图列表（字符串-key 形状）。装载失败时为空。
pub fn views() -> &'static [RuleView] {
    load_views()
}

/// 真实规则是否已成功装载（至少 1 条）。
pub fn is_available() -> bool {
    !items().is_empty()
}

/// 把真实规则视图转成 UI 契约的 `RuleRow` 列表（`size_bytes`/`item_count` 为 0）。
///
/// 这是 **`sr-mock` 唯一一处**把字符串 key 还原成自身枚举的地方。
pub fn rows() -> Vec<RuleRow> {
    views().iter().map(row_from_view).collect()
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
/// MVP 阶段仍是**名称启发式**：真正的 16×16 图标提取是 `sr-core` 的后续工作。
fn icon_for(title: &str) -> Option<IconRef> {
    let hint = if title.starts_with("Chrome") || title.contains("Chrome") {
        "chrome"
    } else if title.starts_with("Edge") || title.contains("Edge") {
        "msedge"
    } else if title.contains("微信") {
        "WeChat"
    } else if title.contains("QQ") || title.contains("Tencent") {
        "QQ"
    } else if title.starts_with("Office") || title.contains("Office") {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_171_real_rules() {
        assert_eq!(items().len(), 171, "应装载 171 条真实规则");
        assert_eq!(views().len(), 171, "视图数应与条目数一致");
    }

    #[test]
    fn rows_match_views_count_and_no_size_yet() {
        let rows = rows();
        assert_eq!(rows.len(), 171);
        assert!(
            rows.iter().all(|r| r.size_bytes == 0 && r.item_count == 0),
            "未扫描时 sizes 应为 0"
        );
    }

    #[test]
    fn level_distribution_matches_baseline() {
        let rows = rows();
        let l0 = rows.iter().filter(|r| r.level == Level::L0).count();
        let l1 = rows.iter().filter(|r| r.level == Level::L1).count();
        let l2 = rows.iter().filter(|r| r.level == Level::L2).count();
        let l3 = rows.iter().filter(|r| r.level == Level::L3).count();
        assert_eq!((l0, l1, l2, l3), (4, 61, 91, 15), "级别分布应为 L0=4/L1=61/L2=91/L3=15");
    }

    #[test]
    fn l3_rows_are_risky_and_unchecked() {
        for r in rows().iter().filter(|r| r.level == Level::L3) {
            assert!(r.risky, "L3 应标记为 risky: {}", r.id);
            assert_eq!(r.checked, TriState::Unchecked, "L3 应默认不勾: {}", r.id);
        }
    }

    #[test]
    fn all_categories_are_real_buckets() {
        for r in rows() {
            // 只需保证映射结果落在 5 个真实桶内（枚举天然保证，这里防回归）。
            assert!(Category::ALL.contains(&r.category), "分类非法: {:?}", r.category);
        }
    }
}
