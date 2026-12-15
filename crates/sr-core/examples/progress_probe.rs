//! 手动诊断：复刻 UI 的 50ms 轮询，验证真实扫描的进度是**渐进**上报的。
//!
//! `sr-ui::AppView::start_scan` 的做法是：
//!
//! 1. 后台线程跑 `sr_core::rules::builtin::items` + `sr_core::view::scan_all_with_progress`，回调里用 `fetch_max`
//!    把「已完成条数」写进共享原子计数；
//! 2. 前台每 50ms（旧版 `ProgressThrottle` 的间隔）读一次原子值，
//!    数值变化才重绘，结束时无条件上报 100%。
//!
//! 本示例用普通线程复刻同一套逻辑（不涉及 gpui），把每次观察到的新进度
//! 打印出来，用来证明进度**不是**在扫描结束时一次性跳满，而是在过程中
//! 持续可见 —— 这正是「进度条会动」的最小证据。
//!
//! 运行：
//!
//! ```text
//! cargo run -p sr-core --example progress_probe --release
//! ```

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// 与 UI 一致的进度上报间隔。
const THROTTLE_MS: u64 = 50;

fn main() {
    let total = sr_core::rules::builtin::count();
    println!("规则总数（进度分母）: {total}");
    if total == 0 {
        println!("规则未装载，跳过。");
        return;
    }

    let done = Arc::new(AtomicUsize::new(0));
    let finished = Arc::new(AtomicBool::new(false));

    let done_in_scan = Arc::clone(&done);
    let finished_in_scan = Arc::clone(&finished);
    let started = std::time::Instant::now();

    let scan = std::thread::spawn(move || {
        let items = sr_core::rules::builtin::items();
        let outcome = sr_core::view::scan_all_with_progress(items, sr_core::ScanScope::CurrentUser, |n| {
            // 多线程完成顺序不保证递增，取最大值即得单调进度。
            done_in_scan.fetch_max(n, Ordering::Relaxed);
        });
        finished_in_scan.store(true, Ordering::Release);
        outcome
    });

    // 轮询：与 UI 的节流循环同构（读原子 → 去重 → 上报）。
    let mut reported = 0usize;
    let mut observations = Vec::new();
    let mut intermediate = 0usize;
    while !finished.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(THROTTLE_MS));
        let n = done.load(Ordering::Relaxed);
        if n <= reported {
            continue;
        }
        reported = n;
        if n < total {
            intermediate += 1;
        }
        observations.push((started.elapsed(), n));
        println!(
            "{:>7.2}s  {n:>3}/{total}  {:>5.1}%",
            started.elapsed().as_secs_f64(),
            n as f64 / total as f64 * 100.0
        );
    }

    let outcome = scan.join().expect("扫描线程不应 panic");
    let elapsed = started.elapsed();

    println!("-----------------------------------------------");
    println!("扫描耗时: {:.2}s", elapsed.as_secs_f64());
    println!("上报回调次数: {}", observations.len());
    println!("其中间态（0 < 已扫 < 总数）次数: {intermediate}");
    println!(
        "命中总计: {} 项 / {}",
        outcome.total_items,
        format_bytes(outcome.total_bytes)
    );

    // 断言：必须有中间态，且最终必须到达 100%。
    if reported != total {
        println!("失败：最终进度未到 100%（{reported}/{total}）");
        std::process::exit(1);
    }
    if intermediate == 0 {
        println!("失败：全程没有中间态，进度条会从 0 直接跳到 100%。");
        std::process::exit(1);
    }
    println!("通过：进度渐进上报，且最终到达 100%。");
}

/// 与 UI 相同的字节格式化（本示例不依赖 `sr-ui`）。
fn format_bytes(b: u64) -> String {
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
