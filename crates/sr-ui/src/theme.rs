//! 主题层 —— 三个视觉方向**唯一**的差异来源。
//!
//! 布局骨架、假数据、交互三套完全一致；切换 `Theme` 即可得到 A/B/C 三种观感。
//! 每个 bin 在启动时选一套主题，因此产出三个 exe 供对比。

use gpui::{Hsla, hsla, rgb};

/// 视觉方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeId {
    /// A —— 紧凑工具型：信息密度优先，长时间使用不累。
    DenseTool,
    /// B —— 现代卡片：Mica 观感，卡片式列表，观感好。
    ModernCard,
    /// C —— 深色亚克力：个性强，青绿强调色。
    DarkAcrylic,
}

/// 一套完整的视觉参数。
///
/// 所有尺寸单位都是 px；`line_height` 与 `row_pad_y` 共同决定列表密度。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub id: ThemeId,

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
    /// 列表区域底色（与 surface 区分开时用）。
    pub list_bg: Hsla,

    // ---- 线条 ----
    /// 分隔线/边框颜色。
    pub border: Hsla,
    /// 弱化分隔线（如卡片间距下的暗示线）。
    pub border_weak: Hsla,

    // ---- 文字 ----
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,

    // ---- 强调 ----
    pub accent: Hsla,
    /// 强调色的弱化版（选中行左侧指示条等）。
    pub accent_soft: Hsla,
    /// 风险提示色（⚠）。
    pub warn: Hsla,

    // ---- 度量 ----
    /// 正文与列表字号。
    pub font_size: f32,
    /// 次级字号（详情标签、计数）。
    pub font_small: f32,
    /// 列表行高。
    pub line_height: f32,
    /// 行内上下留白（行高计算以外的额外 padding）。
    pub row_pad_y: f32,
    /// 行内左右留白。
    pub row_pad_x: f32,
    /// 圆角。
    pub radius: f32,
    /// 列表行之间的间距（卡片式主题 > 0，紧凑型 = 0）。
    pub row_gap: f32,
    /// 是否为深色主题（决定图标/描边的明暗处理）。
    pub dark: bool,
}

impl Theme {
    pub fn get(id: ThemeId) -> Self {
        match id {
            ThemeId::DenseTool => Self::dense_tool(),
            ThemeId::ModernCard => Self::modern_card(),
            ThemeId::DarkAcrylic => Self::dark_acrylic(),
        }
    }

    /// A —— 紧凑工具型。
    /// 行高 28px、0 行距、2px 圆角（**密度**是本主题唯一变量）。
    /// 配色统一采用 B 的浅色方案，见 `MODERN_PALETTE`。
    fn dense_tool() -> Self {
        Self {
            id: ThemeId::DenseTool,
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
            warn: rgb(0xD08A2E).into(),
            font_size: 12.0,
            font_small: 11.0,
            line_height: 28.0,
            row_pad_y: 0.0,
            row_pad_x: 8.0,
            radius: 2.0,
            row_gap: 0.0,
            dark: false,
        }
    }

    /// B —— 现代卡片。
    /// 行高 40px、12px 行距、8px 圆角。**这是基准配色**（三套主题共用）。
    fn modern_card() -> Self {
        Self {
            id: ThemeId::ModernCard,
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
            warn: rgb(0xD08A2E).into(),
            font_size: 14.0,
            font_small: 12.0,
            line_height: 40.0,
            row_pad_y: 6.0,
            row_pad_x: 14.0,
            radius: 8.0,
            row_gap: 12.0,
            dark: false,
        }
    }

    /// C —— 深色亚克力（配色已统一为浅色方案，仅保留 32px 行高 + 6px 圆角）。
    fn dark_acrylic() -> Self {
        Self {
            id: ThemeId::DarkAcrylic,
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
            warn: rgb(0xD08A2E).into(),
            font_size: 13.0,
            font_small: 12.0,
            line_height: 32.0,
            row_pad_y: 3.0,
            row_pad_x: 12.0,
            radius: 6.0,
            row_gap: 2.0,
            dark: false,
        }
    }

    /// 主题名（窗口标题用）。配色已统一，只标注密度差异。
    pub fn name(&self) -> &'static str {
        match self.id {
            ThemeId::DenseTool => "A · 紧凑 28px",
            ThemeId::ModernCard => "B · 卡片 40px",
            ThemeId::DarkAcrylic => "C · 中等 32px",
        }
    }

    /// 半透明黑，用于悬浮遮罩等派生色。
    pub fn overlay(&self, alpha: f32) -> Hsla {
        let base = if self.dark { 1.0 } else { 0.0 };
        hsla(0.0, 0.0, base, alpha)
    }
}
