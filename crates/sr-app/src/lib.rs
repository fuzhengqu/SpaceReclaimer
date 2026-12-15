//! `sr-app` 库入口 —— 单 exe 的启动逻辑。
//!
//! 窗口尺寸、最小尺寸、标题都在这里，界面本身全在 `sr-ui`。

use std::rc::Rc;

use gpui::{
    App, AppContext, Application, Bounds, Platform, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};
use gpui_platform_windows::WindowsPlatform;
use sr_ui::AppView;

/// 标题栏文字（固定，不再随主题变化）。
const TITLE: &str = "SpaceReclaimer";

/// 默认窗口尺寸。
const DEFAULT_W: f32 = 1280.0;
const DEFAULT_H: f32 = 840.0;

/// 最小窗口尺寸 —— 三栏 min-width 之和（160 + 320 + 240）再加两处分隔线。
const MIN_W: f32 = 1000.0;
const MIN_H: f32 = 640.0;

/// 构造 GPUI 应用实例（Windows 平台后端）。
///
/// 等价于 zed 的 `gpui_platform::application()`，只是绕开了那个会强制打开
/// `gpui` 的 `windows-manifest` 特性的便捷 crate —— 否则 gpui 自带的
/// RT_MANIFEST 会和本程序的 `requireAdministrator` 清单撞车（CVT1100）。
fn application() -> Application {
    let platform: Rc<dyn Platform> = Rc::new(
        WindowsPlatform::new(false).expect("初始化 Windows 平台失败（D3D11 不可用）"),
    );
    Application::with_platform(platform)
}

/// 打开主窗口并进入事件循环。
pub fn run() -> ! {
    install_dev_crash_logger();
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

/// 仅 **debug** 构建：把 panic 信息写到 `%TEMP%\SpaceReclaimer-crash.log`。
///
/// 作用：release 用 `panic = "abort"`（任何 panic 立即杀进程），线上「闪退」
/// 看不到任何线索。debug 构建加这个钩子，方便复现时一眼看到 panic 位置。
/// release 下是空操作 —— 不打印、不写文件，保持绿色单 exe 的干净行为。
fn install_dev_crash_logger() {
    #[cfg(debug_assertions)]
    {
        std::panic::set_hook(Box::new(|info| {
            use std::io::Write;
            let dir = std::env::temp_dir();
            let path = dir.join("SpaceReclaimer-crash.log");
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                let _ = writeln!(f, "=== panic ===\n{info}\n");
            }
        }));
    }
    #[cfg(not(debug_assertions))]
    {
        // release：不做任何事（避免控制台输出 / 额外文件）。
    }
}
