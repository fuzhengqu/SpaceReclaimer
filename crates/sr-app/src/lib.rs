//! `sr-app` 库入口 —— 单 exe 的启动逻辑。
//!
//! 窗口尺寸、最小尺寸、标题都在这里，界面本身全在 `sr-ui`。

use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;
use sr_ui::AppView;

/// 标题栏文字（固定，不再随主题变化）。
const TITLE: &str = "SpaceReclaimer";

/// 默认窗口尺寸。
const DEFAULT_W: f32 = 1280.0;
const DEFAULT_H: f32 = 840.0;

/// 最小窗口尺寸 —— 三栏 min-width 之和（160 + 320 + 240）再加两处分隔线。
const MIN_W: f32 = 1000.0;
const MIN_H: f32 = 640.0;

/// 打开主窗口并进入事件循环。
pub fn run() -> ! {
    application().run(|cx: &mut App| {
        // Windows 下 font-kit 使用系统字体集合，DirectWrite 自带 fallback；
        // 微软雅黑等中文字体会被自动选中，无需在此加载字体文件。
        let bounds = Bounds::centered(None, size(px(DEFAULT_W), px(DEFAULT_H)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(MIN_W), px(MIN_H))),
                titlebar: Some(TitlebarOptions {
                    title: Some(TITLE.into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(AppView::new),
        )
        .detach();
        cx.activate(true);
    });
    std::process::exit(0)
}
