//! 设置窗口 —— 独立的次级窗口（`WindowKind::Normal` + `is_resizable: false`）。
//!
//! 本轮把「语言切换」这类**设置项**从主界面的操作区挪出来：
//! 顶部栏只保留「扫描 / 清理」两个动作，设置入口收敛成一个 ⚙ 按钮。
//!
//! 设置窗口与主窗口通过 `LangPort`（共享 `Rc<Cell<Lang>>`）通信：
//! - 设置窗口写入语言 → `Cell` 立刻更新；
//! - 主窗口在 `on_click` 里读回 `Cell` 并 `notify()`，重绘即生效。
//!
//! 这样两个窗口不需要互相持有 `Entity`，也就不存在循环引用。

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div,
    prelude::*, px,
};
use crate::i18n::t;
use crate::types::Lang;

use crate::app_view::AppView;
use crate::theme::Theme;

/// 主窗口与设置窗口共享的语言端口。
pub type LangPort = Rc<Cell<Lang>>;

/// 新建一个语言端口。
pub fn lang_port(initial: Lang) -> LangPort {
    Rc::new(Cell::new(initial))
}

/// 设置窗口的根视图。
pub struct SettingsView {
    lang: Lang,
    port: LangPort,
    theme: Theme,
    /// 主窗口视图（弱引用语义：主窗口先关则设置窗口照常工作）。
    main: Entity<AppView>,
}

impl SettingsView {
    pub fn new(
        port: LangPort,
        theme: Theme,
        main: Entity<AppView>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            lang: port.get(),
            port,
            theme,
            main,
        }
    }

    fn set_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        self.port.set(lang);
        // 主窗口不会自己知道端口变了，这里主动叫它重绘一次
        // （重绘时 `sync_lang_from_port` 会把新语言取走）。
        self.main.update(cx, |_, cx| cx.notify());
        cx.notify();
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let lang = self.lang;

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.bg)
            .text_size(px(theme.font_size))
            .text_color(theme.text)
            .font_family("Microsoft YaHei UI")
            // 标题
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .h(px(48.0))
                    .flex_none()
                    .px(px(20.0))
                    .bg(theme.surface)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_size(px(theme.font_size + 2.0))
                            .child(t(lang, "settings.title")),
                    ),
            )
            // 语言分组
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(20.0))
                    .child(
                        div()
                            .text_size(px(theme.font_small))
                            .text_color(theme.text_muted)
                            .child(t(lang, "settings.language")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .children(Lang::ALL.into_iter().map(|l| {
                                let active = l == lang;
                                div()
                                    .id(("lang", l as usize))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.0))
                                    .h(px(28.0))
                                    .px(px(10.0))
                                    .rounded(px(theme.radius))
                                    .bg(if active {
                                        theme.row_selected
                                    } else {
                                        theme.row_bg
                                    })
                                    .border_1()
                                    .border_color(if active {
                                        theme.accent
                                    } else {
                                        theme.border_weak
                                    })
                                    .hover(|s| s.bg(theme.row_hover))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_lang(l, cx)
                                    }))
                                    // 单选标记
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(12.0))
                                            .h(px(12.0))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(if active {
                                                theme.accent
                                            } else {
                                                theme.text_faint
                                            })
                                            .child(
                                                div()
                                                    .m(px(2.0))
                                                    .w(px(6.0))
                                                    .h(px(6.0))
                                                    .rounded_full()
                                                    .bg(if active {
                                                        theme.accent
                                                    } else {
                                                        theme.row_bg
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(l.native_name()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(theme.font_small))
                                            .text_color(theme.text_faint)
                                            .child(l.code()),
                                    )
                            })),
                    ),
            )
            // 底部说明：MVP 边界
            .child(div().flex_1())
            .child(
                div()
                    .flex_none()
                    .px(px(20.0))
                    .pb(px(16.0))
                    .text_size(px(theme.font_small))
                    .text_color(theme.text_faint)
                    .child(t(lang, "settings.mvp_note")),
            )
    }
}

/// 打开设置窗口。
///
/// - `kind: Normal` + `is_resizable: false`：是一个真正的独立小窗，
///   可移动、可最小化，但不能缩放（内容固定）。
/// - `focus: true`：弹出后立刻获得焦点。
/// - `main`：主窗口视图，语言变更时由设置窗口主动 `notify` 它重绘。
pub fn open_settings_window(
    port: LangPort,
    theme: Theme,
    main: Entity<AppView>,
    cx: &mut App,
) {
    let bounds = gpui::Bounds::centered(None, gpui::size(px(400.0), px(380.0)), cx);
    cx.open_window(
        gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(t(port.get(), "settings.title").into()),
                ..Default::default()
            }),
            kind: gpui::WindowKind::Normal,
            is_resizable: false,
            is_minimizable: true,
            focus: true,
            ..Default::default()
        },
        move |window, cx| cx.new(|cx| SettingsView::new(port, theme, main, window, cx)),
    )
    .detach();
}
