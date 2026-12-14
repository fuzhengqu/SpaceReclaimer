//! 清理级别 —— `src/Rules/RuleModel.cs` 的 `CleanLevel` 1:1 搬迁。
//!
//! 语义映射：`Safe→L0, Recommended→L1, Careful→L2, Risky→L3`。
//! 只有 `L0/L1` 默认勾选（另见 `RuleItem::default_checked`）。

/// 清理级别（XML 值 → 内部 0..=3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Level {
    /// Safe：零风险，默认勾选。
    #[default]
    L0,
    /// Recommended：低风险，默认勾选。
    L1,
    /// Careful：有副作用，默认不勾。
    L2,
    /// Risky：可能影响功能，默认不勾，须有 Warning。
    L3,
}

impl Level {
    /// 从 XML 属性值解析。未知值返回 `None`（由加载器上报为校验错误）。
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "Safe" => Level::L0,
            "Recommended" => Level::L1,
            "Careful" => Level::L2,
            "Risky" => Level::L3,
            _ => return None,
        })
    }

    /// XML 属性名（反向，用于诊断输出）。
    pub fn as_xml(self) -> &'static str {
        match self {
            Level::L0 => "Safe",
            Level::L1 => "Recommended",
            Level::L2 => "Careful",
            Level::L3 => "Risky",
        }
    }

    /// 数值（0..=3）。
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// 是否默认勾选。
    pub fn default_checked(self) -> bool {
        matches!(self, Level::L0 | Level::L1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_four() {
        assert_eq!(Level::parse("Safe"), Some(Level::L0));
        assert_eq!(Level::parse("Recommended"), Some(Level::L1));
        assert_eq!(Level::parse("Careful"), Some(Level::L2));
        assert_eq!(Level::parse("Risky"), Some(Level::L3));
        assert_eq!(Level::parse("Unknown"), None);
    }

    #[test]
    fn ordering_and_defaults() {
        assert!(Level::L0 < Level::L1 && Level::L1 < Level::L2 && Level::L2 < Level::L3);
        assert!(Level::L0.default_checked());
        assert!(Level::L1.default_checked());
        assert!(!Level::L2.default_checked());
        assert!(!Level::L3.default_checked());
    }

    #[test]
    fn u8_roundtrip() {
        for l in [Level::L0, Level::L1, Level::L2, Level::L3] {
            assert_eq!(l.as_u8(), l as u8);
        }
        assert_eq!(Level::L0.as_u8(), 0);
        assert_eq!(Level::L3.as_u8(), 3);
    }
}
