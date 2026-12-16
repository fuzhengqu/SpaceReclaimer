//! 规则模型 —— `*.rules.xml` 的结构映射。
//!
//! XML 结构：`<Rules>` 根 → 多个 `<Item>`；`Item` 的属性（Id/Name/Level/...）与
//! 子元素（`<Description>`/`<Warning>`/`<Applicable>`/`<Paths>`/`<Actions>`）混合。
//!
//! 展示级的 `Name`/`Warning`/`Description` 是**元素**，其余是**属性** —— 这一区分
//! 不可省略，故这里不能简单地用 serde derive。

use crate::category::RuleCategory;
use crate::level::Level;

/// 路径动作类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PathKind {
    /// 删除匹配到的文件/目录（进回收站）。
    #[default]
    Delete,
    /// 清空目录内容但保留目录本身。
    EmptyDirectory,
    /// 仅安全截断文件内容（用于日志），保留文件句柄语义。
    TruncateFile,
}

impl PathKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "Delete" => Some(PathKind::Delete),
            "EmptyDirectory" => Some(PathKind::EmptyDirectory),
            "TruncateFile" => Some(PathKind::TruncateFile),
            _ => None,
        }
    }
}

/// 规则来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RuleSource {
    /// 来自 Dism++ 原规则（基线，必须全覆盖）。
    #[default]
    DismppBaseline,
    /// 本项目新增。
    NewRule,
}

impl RuleSource {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "DismppBaseline" => Some(RuleSource::DismppBaseline),
            "NewRule" => Some(RuleSource::NewRule),
            _ => None,
        }
    }
}

/// 一条清理规则的「路径动作」：在 `root_path` 下按 `query` 匹配、按 `excluded` 排除。
#[derive(Debug, Clone, Default)]
pub struct RulePath {
    pub kind: PathKind,
    pub root_path: String,
    pub query: Vec<String>,
    pub excluded: Vec<String>,
    /// 是否递归；默认 true。
    pub recursive: bool,
    /// 缓存语义目录限制：为 true 时仅当路径最后一段命中缓存名白名单才清。
    pub cache_only: bool,
    /// 版本目录保留最新：为 true 时只清理版本号较小的旧版本目录，
    /// **始终保留版本号最大的目录（当前在用版本）**；仅存在一个版本目录时全部保留。
    pub keep_newest: bool,
}

/// 引擎动作：调用官方 CLI 等。
#[derive(Debug, Clone, Default)]
pub struct RuleAction {
    pub handler: String,
    pub arguments: Option<String>,
    /// 该动作是否必须在提升权限下执行；默认 true。
    pub require_elevation: bool,
    /// 执行前是否需要备份/导出。
    pub backup_first: bool,
}

/// 适用条件。仅当全部条件为真时规则才生效。
#[derive(Debug, Clone, Default)]
pub struct RuleApplicable {
    pub min_os_version: Option<String>,
    pub max_os_version: Option<String>,
    pub file_exist: Vec<String>,
    pub reg_exist: Vec<String>,
    /// 卸载残留判据：目标应用展示名。
    pub residue_for: Option<String>,
    pub per_user_only: Option<bool>,
    pub machine_only: Option<bool>,
}

/// 一条清理项。
#[derive(Debug, Clone, Default)]
pub struct RuleItem {
    pub id: String,
    pub name: String,
    pub level: Level,
    pub category: RuleCategory,
    pub source: RuleSource,
    /// Dism++ 原条目编号（1-73）；非基线为空。
    pub baseline_no: Option<i32>,
    /// 所属分组显示名。
    pub group: Option<String>,
    pub description: String,
    pub warning: Option<String>,
    pub applicable: Option<RuleApplicable>,
    pub paths: Vec<RulePath>,
    pub actions: Vec<RuleAction>,
    /// 是否必须通过破坏性实测后才允许纳入默认勾选。
    pub require_break_test: bool,
    pub default_checked_override: Option<bool>,
    /// 本片段来源文件（仅注释用）。
    pub source_file: String,
}

impl RuleItem {
    /// 是否默认勾选（计算值）：L0/L1 默认勾，或规则显式覆盖。
    pub fn default_checked(&self) -> bool {
        self.default_checked_override
            .unwrap_or(matches!(self.level, Level::L0 | Level::L1))
    }

    /// 是否开放「回收站失败时回退永久删除」。
    ///
    /// 红线：**只有显式临时/日志语义**（`ThirdParty` → UI `temp` 桶）且不是 L3 谨慎级的
    /// 规则才允许绕过回收站 —— 宁可漏清，绝不错清。
    pub fn allows_permanent_delete(&self) -> bool {
        matches!(self.category, RuleCategory::ThirdParty) && self.level != Level::L3
    }
}

/// 规则根文档（一个片段文件对应一个）。
#[derive(Debug, Clone, Default)]
pub struct RuleDocument {
    pub schema_version: String,
    pub source_file: Option<String>,
    pub items: Vec<RuleItem>,
}
