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

/// 底部结果面板展开高度比例 = 窗口高度 × 该比例（1/3）。
///
/// - 既是**展开默认高度**，也是**硬上限**：无论窗口多大、用户怎么拖，
///   展开面板都**不超过整窗 1/3**，保证上方列表/详情始终有足够可视高度。
pub const BOTTOM_MAX_RATIO: f32 = 1.0 / 3.0;
/// 展开高度下限（窗口极小时保护，不矮于进度条）。
pub const BOTTOM_MIN_H: f32 = 160.0;
/// 折叠态高度（只有一条进度条）。
pub const BOTTOM_COLLAPSED_H: f32 = 38.0;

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
    /// 提示区 / 汇总卡底色（比 `surface` 再深一档，做出层次）。
    pub sunken: Hsla,
    /// 弹窗卡片（模态）底色 —— 最亮一档，浮在遮罩之上。
    pub card_bg: Hsla,

    // ---- 线条 ----
    /// 分隔线/边框颜色。
    pub border: Hsla,
    /// 弱化分隔线。
    pub border_weak: Hsla,
    /// 强调分隔线（弹窗、汇总卡的外框，比 `border` 更深）。
    pub border_strong: Hsla,

    // ---- 文字 ----
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,

    // ---- 强调 ----
    pub accent: Hsla,
    /// 强调色的弱化版（选中行左侧指示条、hover 主色浅色调）。
    pub accent_soft: Hsla,
    /// 强调色 hover 态（比 `accent` 稍亮，供交互反馈）。
    pub accent_hover: Hsla,
    /// 强调色按下态（比 `accent` 稍暗）。
    pub accent_active: Hsla,
    /// 强调色上的前景（前景文字/图标，通常为白）。
    pub accent_fg: Hsla,
    /// 强调色调色底（发现强调色 hover/选中底，比 `accent_soft` 更淡）。
    pub accent_tint: Hsla,
    /// 风险提示色（琥珀）。
    pub warn: Hsla,
    /// 风险提示色上的前景（琥珀底上的深色文字，保证对比度）。
    pub warn_fg: Hsla,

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
    /// 行色带宽度（列表行左侧按风险等级着色的竖条）。
    pub band_w: f32,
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
            sunken: rgb(0xE9EFF5).into(),
            card_bg: rgb(0xFFFFFF).into(),
            border: rgb(0xE0E6ED).into(),
            border_weak: rgb(0xEDF1F5).into(),
            border_strong: rgb(0xC9D4DE).into(),
            text: rgb(0x16202B).into(),
            text_muted: rgb(0x556372).into(),
            text_faint: rgb(0x8B97A3).into(),
            accent: rgb(0x0078D4).into(),
            accent_soft: rgb(0xB6D9F2).into(),
            accent_hover: rgb(0x1A86DA).into(),
            accent_active: rgb(0x0067B8).into(),
            accent_fg: gpui::white(),
            accent_tint: rgb(0xE5F1FB).into(),
            warn: rgb(0xC98A1E).into(),
            warn_fg: rgb(0x6B4610).into(),
            font_size: 13.0,
            font_small: 12.0,
            line_height: 32.0,
            row_pad_y: 3.0,
            row_pad_x: 12.0,
            radius: 6.0,
            row_gap: 2.0,
            band_w: 3.0,
        }
    }

    // ─────────────────────── 语义色 ───────────────────────

    /// 各清理分类的语义色（0.1 起 13 个细分类）。
    pub fn category_color(&self, cat: Category) -> Hsla {
        match cat {
            // 过期文件 —— 橙
            Category::Obsolete => rgb(0xE07B39).into(),
            // 系统文件 —— 灰蓝
            Category::System => rgb(0x5A6B7B).into(),
            // 旧版本备份 —— 青
            Category::OldVersionBackup => rgb(0x159B9B).into(),
            // Win11 扩展 —— 靛
            Category::Win11 => rgb(0x4A6FD4).into(),
            // 驱动缓存 —— 钢蓝
            Category::DriverCache => rgb(0x3E7FA8).into(),
            // 社交聊天 —— 绿
            Category::ChatOffice => rgb(0x3E9C5D).into(),
            // AI Agent —— 紫
            Category::AiAgent => rgb(0x7A5EC9).into(),
            // 开发工具 —— 深青
            Category::DevTools => rgb(0x2E8B8B).into(),
            // 浏览器 —— 蓝
            Category::Browser => rgb(0x2E7CD6).into(),
            // 办公协作 —— 品蓝
            Category::OfficeCollab => rgb(0x2D6BA6).into(),
            // 影音下载 —— 玫红
            Category::Media => rgb(0xC0508A).into(),
            // 安全软件 —— 砖红
            Category::Security => rgb(0xB85B3E).into(),
            // 其他软件 —— 中性灰
            Category::ThirdParty => rgb(0x8A8F98).into(),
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

    /// 语义色的**深色前景版**：用于琥珀/绿色底上的文字，保证对比度。
    /// 安全（深绿）。
    pub fn ok_fg(&self) -> Hsla {
        rgb(0x1E6E3C).into()
    }

    /// 需确认（深琥珀）。
    pub fn risky_fg(&self) -> Hsla {
        rgb(0x8A5A10).into()
    }

    /// 危险（深红）。
    pub fn danger_fg(&self) -> Hsla {
        rgb(0x9E2B26).into()
    }

    /// 语义底色的**浅色版**：用于徽章/色带的淡底。
    /// 安全浅底。
    pub fn ok_tint(&self) -> Hsla {
        rgb(0xE4F4E9).into()
    }

    /// 需确认浅底。
    pub fn risky_tint(&self) -> Hsla {
        rgb(0xFBEFD9).into()
    }

    /// 危险浅底。
    pub fn danger_tint(&self) -> Hsla {
        rgb(0xFBE4E2).into()
    }

    /// 列表行的语义色带（按风险等级）：L0/L1 → 绿、L2 → 琥珀、L3 → 红。
    /// 返回 `None` 表示该行不画色带（免除视觉噪声）。
    pub fn row_band(&self, level: Level) -> Option<Hsla> {
        match level {
            Level::L0 => None,
            Level::L1 | Level::L2 | Level::L3 => Some(self.level_color(level)),
        }
    }

    /// 整行底色（Dism++ 风格）：**只有 L3 给浅红底 + 深红字**，
    /// L0/L1/L2 一律 `None`（保持素净）。
    ///
    /// 0.1 修订：L3 由琥珀底改为**浅红底** [`Self::danger_tint`]（`#FBE4E2`），
    /// 文字用深红 [`Self::danger_fg`] 保证对比度 —— 风险一律红系，与「强调色用蓝」
    /// 的整体配色一致。返回 `Some(bg)` 时该行应整行铺这个底、文字/勾选框/图标换成
    /// [`Self::row_tint_fg`]，形成「整条都是危险色」的提醒视觉。
    pub fn row_tint(&self, level: Level) -> Option<Hsla> {
        match level {
            Level::L0 | Level::L1 | Level::L2 => None,
            Level::L3 => Some(self.danger_tint()),
        }
    }

    /// 整行强调色底上的前景色（深红，浅红底上对比度达标）。
    pub fn row_tint_fg(&self) -> Hsla {
        self.danger_fg()
    }

    /// 整行强调色底上的弱化前景（深红降透明，用于路径/占用等次要文字）。
    pub fn row_tint_fg_muted(&self) -> Hsla {
        // 深红 `#9E2B26` 降透明：浅红底上仍可辨，弱于主前景。
        gpui::hsla(0.003, 0.61, 0.39, 0.78)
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
