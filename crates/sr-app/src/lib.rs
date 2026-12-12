//! `sr-app` 库入口 —— 三个 bin 共用的启动逻辑。
//!
//! 每个 bin 只选一套主题，其余（窗口、字体、根视图）全在这里。

use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;
use sr_ui::{AppView, Theme, ThemeId};

/// 以一个主题启动窗口并进入事件循环。
pub fn run(id: ThemeId) -> ! {
    application().run(move |cx: &mut App| {
        // Windows 下 font-kit 使用系统字体集合，DirectWrite 自带 fallback；
        // 微软雅黑等中文字体会被自动选中，无需在此加载字体文件。
        let bounds = Bounds::centered(None, size(px(1180.0), px(720.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(format!("SpaceReclaimer — {}", Theme::get(id).name()).into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_, cx| cx.new(|cx| AppView::new(id, cx)),
        )
        .detach();
        cx.activate(true);
    });
    std::process::exit(0)
}
