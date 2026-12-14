//! SpaceReclaimer 单 exe 入口（v0.03 起只保留一套界面）。
//!
//! `windows_subsystem = "windows"`：绿色单 exe 不应弹出黑色控制台窗口
//! （否则会出现一个可见的 `ConsoleWindowClass` 窗口）。

#![windows_subsystem = "windows"]

fn main() {
    sr_app::run();
}
