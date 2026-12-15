//! 主题层 —— 第四轮收敛为**单一**视觉方案（原 C 方案的密度 + 彩色语义）。
//!
//! 布局骨架、数据、交互只有一套；颜色与尺寸全部由这里的常量和方法给出。
//! 分类色、风险色、状态色是「语义色」，不允许在组件里写死颜色值。

use gpui::{Hsla, rgb};
use crate::types::{Category, Level};

// ─────────────────────────── 布局常量 ───────────────────────────

/// 左侧导航栏最小宽度。
pub const NAV_MIN_W: f32 = 160.0;
/// 中间规则列表最小宽度（窗口缩小时优先压缩它）。
pub const LIST_MIN_W: f32 = 320.0;
/// 右侧详情面板最小宽度。
pub const DETAIL_MIN_W: f32 = 240.0;

/// 底部结果面板展开高度硬上限 = 窗口高度 × 该比例（1/3）。
///
/// 无论窗口多大、用户怎么拖，展开面板都**不超过整窗 1/3**，
/// 保证上方列表/详情始终有足够可视高度。
pub const BOTTOM_MAX_RATIO: f32 = 1.0 / 3.0;
/// 展开高度默认比例（内容少时的起点）。
pub const BOTTOM_RATIO: f32 = 0.30;
/// 展开高度下限。
pub const BOTTOM_MIN_H: f32 = 160.0;
/// 折叠态高度（只有一条进度条）。
pub const BOTTOM_COLLAPSED_H: f32 = 38.0;
/// 结果面板单行高度（用于「按结果条数自适应高度」估算）。
pub const BOTTOM_ROW_H: f32 = 18.0;
/// 结果面板顶部进度条行高度。
pub const BOTTOM_BAR_H: f32 = 38.0;

/// 窗口缩小时，列表区至少要留出的高度。
pub const LIST_MIN_H: f32 = 200.0;

/// 8pt grid 的两种常用间距。
pub const GAP_S: f32 = 16.0;
pub const GAP_M: f32 = 24.0;

/// 一套完整的视觉参数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    // ---- 表面 ----
    /// 窗口底色。
    pub bg: Hsla,
    /// 次级表面（导航栏、顶部栏、详情面板）。
    pub surface: Hsla,
    /// 列表行/卡片的底色（未选中、未悬浮）。
    pub row_bg: Hsla,
    /// 悬浮态的底色。
    pub row_hover: Hsla,
    /// 选中态的底色。
    pub row_selected: Hsla,
    /// 列表区域底色。
    pub list_bg: Hsla,

    // ---- 线条 ----
    /// 分隔线/边框颜色。
    pub border: Hsla,
    /// 弱化分隔线。
    pub border_weak: Hsla,

    // ---- 文字 ----
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,

    // ---- 强调 ----
    pub accent: Hsla,
    /// 强调色的弱化版（选中行左侧指示条、hover 主色浅色调）。
    pub accent_soft: Hsla,
    /// 风险提示色（琥珀）。
    pub warn: Hsla,

    // ---- 度量 ----
    /// 正文与列表字号。
    pub font_size: f32,
    /// 次级字号（详情标签、计数）。
    pub font_small: f32,
    /// 列表行高。
    pub line_height: f32,
    /// 行内上下留白。
    pub row_pad_y: f32,
    /// 行内左右留白。
    pub row_pad_x: f32,
    /// 圆角。
    pub radius: f32,
    /// 列表行之间的间距。
    pub row_gap: f32,
}

impl Theme {
    /// 唯一视觉方案：13px 正文 / 32px 行高 / 6px 圆角 / 2px 行距。
    pub fn new() -> Self {
        Self {
            bg: rgb(0xF0F4F8).into(),
            surface: rgb(0xF7FAFC).into(),
            row_bg: rgb(0xFFFFFF).into(),
            row_hover: rgb(0xF2F6FA).into(),
            row_selected: rgb(0xE1F0FB).into(),
            list_bg: rgb(0xF0F4F8).into(),
            border: rgb(0xE0E6ED).into(),
            border_weak: rgb(0xEDF1F5).into(),
            text: rgb(0x16202B).into(),
            text_muted: rgb(0x556372).into(),
            text_faint: rgb(0x8B97A3).into(),
            accent: rgb(0x0078D4).into(),
            accent_soft: rgb(0xB6D9F2).into(),
            warn: rgb(0xC98A1E).into(),
            font_size: 13.0,
            font_small: 12.0,
            line_height: 32.0,
            row_pad_y: 3.0,
            row_pad_x: 12.0,
            radius: 6.0,
            row_gap: 2.0,
        }
    }

    // ─────────────────────── 语义色 ───────────────────────

    /// 五个清理分类的语义色。
    pub fn category_color(&self, cat: Category) -> Hsla {
        match cat {
            // 系统垃圾 —— 橙
            Category::SystemJunk => rgb(0xE07B39).into(),
            // 应用缓存 —— 蓝
            Category::AppCache => rgb(0x2E7CD6).into(),
            // 日志文件 —— 紫
            Category::Logs => rgb(0x7A5EC9).into(),
            // 旧版本备份 —— 青
            Category::OldVersions => rgb(0x159B9B).into(),
            // 临时文件 —— 绿
            Category::Temp => rgb(0x3E9C5D).into(),
        }
    }

    /// 风险等级的语义色：L0/L1 绿、L2 琥珀、L3 红。
    pub fn level_color(&self, level: Level) -> Hsla {
        match level {
            Level::L0 | Level::L1 => self.status_ok(),
            Level::L2 => self.status_risky(),
            Level::L3 => self.status_danger(),
        }
    }

    /// 可清理 / 安全。
    pub fn status_ok(&self) -> Hsla {
        rgb(0x2E9C55).into()
    }

    /// 需确认 / 有风险。
    pub fn status_risky(&self) -> Hsla {
        rgb(0xC98A1E).into()
    }

    /// 危险 / 不可恢复。
    pub fn status_danger(&self) -> Hsla {
        rgb(0xD0453F).into()
    }

    /// 进行中（扫描 / 清理）。
    pub fn status_busy(&self) -> Hsla {
        rgb(0x2E7CD6).into()
    }

    /// 半透明黑，用于遮罩等派生色。
    pub fn overlay(&self, alpha: f32) -> Hsla {
        gpui::hsla(0.0, 0.0, 0.0, alpha)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::new()
    }
}
