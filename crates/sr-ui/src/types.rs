//! UI 契约类型 —— 界面与数据层之间的**冻结契约**。
//!
//! 形状一旦发布就不再改动：数据来源从 `sr-core` 内嵌规则集喂进来（见
//! [`crate::data`]），替换数据源不动这里的任何字段。改动这些类型等于改动
//! UI 契约，需同步全部使用方。

use std::fmt;

/// 顶层分组 —— 导航树的两级标题（系统 / 应用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TopCategory {
    /// 系统自带 / 系统级清理。
    System,
    /// 第三方软件 / 应用缓存。
    Application,
}

impl TopCategory {
    /// 两组的稳定 id，用于语言文件键名（`nav.group.system` 等）。
    pub fn key(self) -> &'static str {
        match self {
            TopCategory::System => "system",
            TopCategory::Application => "application",
        }
    }

    /// 该分组下的分类（保持与 [`Category::ALL`] 一致的固定顺序）。
    pub fn categories(self) -> Vec<Category> {
        Category::ALL
            .iter()
            .copied()
            .filter(|c| c.top() == self)
            .collect()
    }
}

/// 规则分类 —— 对应左侧导航树（0.1 起解冻：5 桶 → 12 个真实大类）。
///
/// 12 值与 `rules/*.xml` 的 `Category` 属性一一对应，由 `sr-core` 的
/// `RuleCategory` 原样投影过来（不再压成 5 个粗桶）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    /// 过期文件 / 系统组件存储。
    Obsolete,
    /// 系统自带 / 系统级清理（日志、还原点、更新缓存等）。
    System,
    /// 老版本备份。
    OldVersionBackup,
    /// Windows 11 深度清理扩展。
    Win11,
    /// 驱动安装源缓存。
    DriverCache,
    /// 聊天 / 社交（白名单式，仅清缓存子目录）。
    ChatOffice,
    /// AI Agent 相关应用（仅清缓存/临时，绝不动模型与输出）。
    AiAgent,
    /// 开发工具链缓存。
    DevTools,
    /// 浏览器。
    Browser,
    /// 办公协作。
    OfficeCollab,
    /// 影音播放 / 下载。
    Media,
    /// 安全软件。
    Security,
    /// 其他第三方软件。
    ThirdParty,
}

impl Category {
    pub const ALL: [Category; 13] = [
        // 系统组
        Category::Obsolete,
        Category::System,
        Category::OldVersionBackup,
        Category::Win11,
        Category::DriverCache,
        // 应用组
        Category::ChatOffice,
        Category::AiAgent,
        Category::DevTools,
        Category::Browser,
        Category::OfficeCollab,
        Category::Media,
        Category::Security,
        Category::ThirdParty,
    ];

    /// 分类的稳定 id，用于语言文件键名（`nav.obsolete` 等）。
    pub fn key(self) -> &'static str {
        match self {
            Category::Obsolete => "obsolete",
            Category::System => "system",
            Category::OldVersionBackup => "old_versions",
            Category::Win11 => "win11",
            Category::DriverCache => "driver_cache",
            Category::ChatOffice => "chat_office",
            Category::AiAgent => "ai_agent",
            Category::DevTools => "dev_tools",
            Category::Browser => "browser",
            Category::OfficeCollab => "office_collab",
            Category::Media => "media",
            Category::Security => "security",
            Category::ThirdParty => "third_party",
        }
    }

    /// 顶层归属（系统 / 应用）—— 导航树的两级分组。
    pub fn top(self) -> TopCategory {
        match self {
            Category::Obsolete
            | Category::System
            | Category::OldVersionBackup
            | Category::Win11
            | Category::DriverCache => TopCategory::System,
            _ => TopCategory::Application,
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

/// 风险分级 —— 对应 L0–L3。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// L0 绝对安全，可无条件清理
    L0,
    /// L1 安全，默认勾选
    L1,
    /// L2 需确认，默认勾选但提示
    L2,
    /// L3 有风险，默认不勾
    L3,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::L0, Level::L1, Level::L2, Level::L3];

    pub fn key(self) -> &'static str {
        match self {
            Level::L0 => "l0",
            Level::L1 => "l1",
            Level::L2 => "l2",
            Level::L3 => "l3",
        }
    }

    /// 依红线：L3 一律默认不勾选。
    pub fn default_checked(self) -> bool {
        !matches!(self, Level::L3)
    }
}

/// 三态勾选 —— 父节点用 Indeterminate。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TriState {
    #[default]
    Unchecked,
    Indeterminate,
    Checked,
}

impl TriState {
    pub fn is_checked(self) -> bool {
        matches!(self, TriState::Checked)
    }

    /// 由子项集合归并出父节点状态。
    pub fn from_children(children: &[TriState]) -> TriState {
        if children.is_empty() {
            return TriState::Unchecked;
        }
        let checked = children.iter().filter(|c| c.is_checked()).count();
        if checked == 0 {
            TriState::Unchecked
        } else if checked == children.len() {
            TriState::Checked
        } else {
            TriState::Indeterminate
        }
    }
}

/// 列表行前的图标来源。
///
/// MVP 阶段只有「程序图标」一种，且只携带一个 exe 名提示（如 `chrome`）；
/// 真正从 exe 提取 16×16 位图是 `sr-core` 的事。UI 拿到 `AppIcon` 时先画
/// 占位图标（圆角方底 + 分类色字形），拿到 `None` 时回落到分类线条图标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconRef {
    /// 某个第三方程序的图标。
    AppIcon {
        /// 用于定位 exe 的提示名（不含路径与扩展名）。
        exe_hint: String,
    },
}

/// 一行规则 —— 列表与详情面板的数据单元。
///
/// 字段与 `sr_core::rules` 的真实条目一一对应（由 [`crate::data`] 从
/// `RuleView` 还原）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleRow {
    pub id: String,
    pub title: String,
    /// #6：这条垃圾是怎么产生的
    pub generated_by: String,
    /// #6：清理它有什么影响
    pub impact: String,
    /// 路径模式（详情面板展示，列表里截断）
    pub path_pattern: String,
    pub category: Category,
    pub level: Level,
    pub size_bytes: u64,
    pub item_count: u32,
    pub checked: TriState,
    /// 是否标记为有风险（行尾 ⚠）
    pub risky: bool,
    /// 规则显式豁免永久删除限制（仅临时/日志类）
    pub allow_permanent_delete: bool,
    /// 行前程序图标；`None` = 用分类图标兜底。
    pub icon: Option<IconRef>,
}

impl RuleRow {
    /// 人类可读大小，右对齐显示用。
    pub fn size_label(&self) -> String {
        format_bytes(self.size_bytes)
    }
}

/// 扫描结果 —— 进度条与结果面板的数据。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanResult {
    pub total_bytes: u64,
    pub total_items: u32,
    /// 按分类汇总：(分类, 字节数, 条目数)
    pub by_category: Vec<(Category, u64, u32)>,
    /// Top-N 大项，按大小降序
    pub top_items: Vec<RuleRow>,
}

/// 扫描/清理的阶段 —— 进度条文案。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Scanning,
    Ready,
    Cleaning,
    Done,
}

/// 顶层状态 —— UI 唯一的状态来源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppState {
    pub rules: Vec<RuleRow>,
    /// 已勾选行的聚合（供顶部按钮与详情面板显示）
    pub selected_bytes: u64,
    pub selected_items: u32,
    pub result: ScanResult,
    pub phase: Phase,
    /// 当前选中行（详情面板）
    pub focused: Option<usize>,
    /// 当前分类过滤；None = 全部
    pub filter: Option<Category>,
    pub lang: Lang,
}

impl AppState {
    /// 只包含通过分类过滤的行的索引。
    pub fn visible_indices(&self) -> Vec<usize> {
        self.rules
            .iter()
            .enumerate()
            .filter(|(_, r)| self.filter.is_none_or(|c| r.category == c))
            .map(|(i, _)| i)
            .collect()
    }

    /// 重算勾选聚合值。
    pub fn recompute_selection(&mut self) {
        self.selected_bytes = self
            .rules
            .iter()
            .filter(|r| r.checked.is_checked())
            .map(|r| r.size_bytes)
            .sum();
        self.selected_items = self
            .rules
            .iter()
            .filter(|r| r.checked.is_checked())
            .map(|r| r.item_count)
            .sum();
    }

    /// 某分类的三态状态（导航树勾选框）。
    pub fn category_tri_state(&self, c: Category) -> TriState {
        let states: Vec<TriState> = self
            .rules
            .iter()
            .filter(|r| r.category == c)
            .map(|r| r.checked)
            .collect();
        TriState::from_children(&states)
    }
}

/// 首发 6 语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    ZhHans,
    ZhHant,
    En,
    Fr,
    Ja,
    Ru,
}

impl Lang {
    pub const ALL: [Lang; 6] = [
        Lang::ZhHans,
        Lang::ZhHant,
        Lang::En,
        Lang::Fr,
        Lang::Ja,
        Lang::Ru,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::ZhHans => "zh-Hans",
            Lang::ZhHant => "zh-Hant",
            Lang::En => "en",
            Lang::Fr => "fr",
            Lang::Ja => "ja",
            Lang::Ru => "ru",
        }
    }

    /// 语言切换器里显示的名字（用该语言自身书写）。
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::ZhHans => "简体中文",
            Lang::ZhHant => "繁體中文",
            Lang::En => "English",
            Lang::Fr => "Français",
            Lang::Ja => "日本語",
            Lang::Ru => "Русский",
        }
    }
}

/// 字节数格式化 —— GB / MB / KB，列表右对齐用。
pub fn format_bytes(b: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let v = b as f64;
    if v >= GB {
        format!("{:.2} GB", v / GB)
    } else if v >= MB {
        format!("{:.1} MB", v / MB)
    } else if v >= KB {
        format!("{:.0} KB", v / KB)
    } else {
        format!("{b} B")
    }
}
