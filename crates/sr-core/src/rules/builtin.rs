//! 内嵌规则源 —— 把仓库 `rules/*.rules.xml` **编译期**打进二进制。
//!
//! 目标形态是单 exe 绿色版：规则文件不能依赖安装目录摆放，因此用 `include_str!`
//! 把 6 个片段内嵌，启动时零读盘、零解析开销（解析只在第一次 `items()`
//! 时惰性发生一次）。
//!
//! 与 [`super::loader::load_directory`] 的关系：两者产出**同序同长**的规则集
//! （片段顺序按文件名升序），前者供运行时使用，后者供测试/开发期对照。

use std::sync::OnceLock;

use super::model::{RuleDocument, RuleItem};
use super::parse_str;
use crate::view::{RuleView, rule_view};

/// 内嵌的 7 个规则片段（顺序 = 文件名升序，与目录装载一致）。
const FRAGMENTS: [(&str, &str); 7] = [
    (
        "frag-01-baseline.rules.xml",
        include_str!("../../../../rules/frag-01-baseline.rules.xml"),
    ),
    (
        "frag-02-win11.rules.xml",
        include_str!("../../../../rules/frag-02-win11.rules.xml"),
    ),
    (
        "frag-03-thirdparty.rules.xml",
        include_str!("../../../../rules/frag-03-thirdparty.rules.xml"),
    ),
    (
        "frag-04-chat-office.rules.xml",
        include_str!("../../../../rules/frag-04-chat-office.rules.xml"),
    ),
    (
        "frag-05-ai.rules.xml",
        include_str!("../../../../rules/frag-05-ai.rules.xml"),
    ),
    (
        "frag-06-residue.rules.xml",
        include_str!("../../../../rules/frag-06-residue.rules.xml"),
    ),
    (
        "frag-07-cn-ai.rules.xml",
        include_str!("../../../../rules/frag-07-cn-ai.rules.xml"),
    ),
];

/// 惰性装载的规则条目；全进程解析一次。
static ITEMS: OnceLock<Vec<RuleItem>> = OnceLock::new();

/// 惰性装载的规则视图（与 [`ITEMS`] 同序同长）。
static VIEWS: OnceLock<Vec<RuleView>> = OnceLock::new();

/// 内嵌规则条目；解析失败返回空列表（不 panic —— release 下 panic 即闪退）。
///
/// 单个片段解析失败只跳过该片段并记录到 stderr，其余片段照常装载：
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
                    eprintln!("[sr-core] 内嵌规则片段解析失败，已跳过: {name}: {e}");
                }
            }
        }
        merged.items
    })
}

/// 内嵌规则视图，与 [`items`] 同序同长。
fn load_views() -> &'static Vec<RuleView> {
    VIEWS.get_or_init(|| load_items().iter().map(rule_view).collect())
}

/// 内嵌规则条目列表（供扫描使用）。
pub fn items() -> &'static [RuleItem] {
    load_items()
}

/// 内嵌规则视图列表（字符串-key 形状，供界面投影）。
pub fn views() -> &'static [RuleView] {
    load_views()
}

/// 规则条数 —— 进度回调的分母。
pub fn count() -> usize {
    items().len()
}

/// 是否至少装到 1 条规则。
pub fn is_available() -> bool {
    !items().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;

    #[test]
    fn embeds_167_rules() {
        assert_eq!(count(), 167, "应内嵌 167 条规则");
        assert_eq!(views().len(), 167, "视图数应与条目数一致");
        assert!(is_available());
    }

    #[test]
    fn level_distribution_matches_baseline() {
        let mut l0 = 0;
        let mut l1 = 0;
        let mut l2 = 0;
        let mut l3 = 0;
        for it in items() {
            match it.level {
                Level::L0 => l0 += 1,
                Level::L1 => l1 += 1,
                Level::L2 => l2 += 1,
                Level::L3 => l3 += 1,
            }
        }
        assert_eq!((l0, l1, l2, l3), (2, 64, 85, 16), "级别分布应为 L0=2/L1=64/L2=85/L3=16");
    }

    /// 内嵌装载必须与目录装载**同序同长**（否则界面顺序会随装载方式漂移）。
    #[test]
    fn embedded_matches_directory_order() {
        use std::path::Path;

        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("rules");
        let (doc, errors) = crate::rules::load_directory(&dir);
        assert!(errors.is_empty(), "目录装载应无错误: {errors:?}");
        assert_eq!(doc.items.len(), items().len(), "条数应一致");

        let by_dir: Vec<&str> = doc.items.iter().map(|i| i.id.as_str()).collect();
        let by_embed: Vec<&str> = items().iter().map(|i| i.id.as_str()).collect();
        assert_eq!(by_dir, by_embed, "内嵌与目录装载必须同序");
    }

    #[test]
    fn every_source_file_is_one_of_the_fragments() {
        for it in items() {
            assert!(
                FRAGMENTS.iter().any(|(name, _)| *name == it.source_file),
                "规则 {} 的来源文件不在内嵌清单内: {}",
                it.id,
                it.source_file
            );
        }
    }
}
