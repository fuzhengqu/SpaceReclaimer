//! 第 4 片实测：用**真实** Windows 回收站通道跑一遍清理。
//!
//! 这不是单元测试（单元测试用假 `Recycler`，绝不碰真实回收站）；本示例把
//! 沙箱目录里的垃圾文件真的送进回收站，用来留下端到端证据。
//!
//! 只在 `target/sr-clean-live/` 下动手，**绝不触碰任何用户数据**。
//! 运行后目标条目会留在回收站里（这正是「进回收站」的证据）。
//!
//! **必须在 Medium 完整性级别下运行**：从 `target\` 直接运行时，本工作区会把
//! 进程降到 Low，回收站预检会整批拒绝（这是正确行为）。做法：
//!
//! ```text
//! cargo build -p sr-core --example live_clean --release
//! copy target\release\examples\live_clean.exe %TEMP%\opencode\live_clean.exe
//! %TEMP%\opencode\live_clean.exe
//! ```

use sr_core::clean::{clean_rule, recycle_entry_count, CleanOutcome, ShellRecycler};
use sr_core::rules::{PathKind, RuleItem, RulePath};
use sr_core::scan::{ScanScope, Session};

fn sandbox() -> std::path::PathBuf {
    // 刻意用 `ancestors()` 产出**规范化**绝对路径：不带 `..` 段。
    // Shell 的回收站 API 对未规范化路径会静默退化成永久删除（实测），
    // 因此实测证据必须建立在规范化路径上。
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("仓库根目录")
        .join("target")
        .join("sr-clean-live")
}

/// 路径所在卷（`D:`）—— 回收站按卷分目录。
fn volume_of(p: &std::path::Path) -> String {
    let s = p.to_string_lossy();
    assert!(s.len() >= 2 && s.as_bytes()[1] == b':', "沙箱必须是本地盘符: {s}");
    s[..2].to_ascii_uppercase()
}

/// 当前用户在该卷回收站里的 `$I` 记录数。
fn recycle_count(volume: &str) -> usize {
    recycle_entry_count(volume)
        .unwrap_or_else(|e| panic!("无法统计回收站条目（{volume}）：{e}"))
}

fn rule_path(kind: PathKind, root: &std::path::Path, query: Vec<String>) -> RulePath {
    RulePath {
        kind,
        root_path: root.to_string_lossy().to_string(),
        query,
        excluded: Vec::new(),
        recursive: false,
        cache_only: false,
        keep_newest: false,
    }
}

fn rule(id: &str, name: &str, path: RulePath) -> RuleItem {
    RuleItem {
        id: id.to_string(),
        name: name.to_string(),
        paths: vec![path],
        ..Default::default()
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "示例准备：清掉上一次实测遗留的自建沙箱目录，不涉及生产清理路径"
)]
fn main() {
    let root = sandbox();
    let volume = volume_of(&root);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("创建沙箱");
    println!("沙箱: {}", root.display());
    println!("卷: {volume}，回收站现有 $I 记录 {} 条", recycle_count(&volume));

    // ---- 1) Delete：整目录进回收站 ----
    let del = root.join("junk-delete");
    std::fs::create_dir_all(del.join("nested")).expect("建目录");
    std::fs::write(del.join("a.tmp"), vec![b'x'; 4096]).expect("写文件");
    std::fs::write(del.join("nested/b.log"), vec![b'y'; 1024]).expect("写文件");

    let before = recycle_count(&volume);
    let item = rule("live-delete", "实测删除", rule_path(PathKind::Delete, &del, vec![]));
    let mut session = Session::new();
    let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &ShellRecycler);
    println!(
        "[Delete] 命中 {} 项 / {} B；已清理 {} 项 / {} B；跳过 {}；失败 {}；error={:?}",
        report.found_items,
        report.found_bytes,
        report.cleaned_items,
        report.cleaned_bytes,
        report.skipped_items,
        report.failed_items,
        report.error
    );
    for (path, outcome) in &report.outcomes {
        println!("  · {path} -> {outcome:?}");
    }
    assert!(report.succeeded, "删除应成功: {:?}", report.error);
    assert!(!del.exists(), "目录应已进回收站");
    let after = recycle_count(&volume);
    assert_eq!(
        after.wrapping_sub(before),
        1,
        "整目录必须**进回收站**（$I 记录 {before} -> {after}），而不是被永久删除"
    );

    // ---- 2) EmptyDirectory：清空内容但保留目录 ----
    let empty = root.join("junk-empty");
    std::fs::create_dir_all(&empty).expect("建目录");
    std::fs::write(empty.join("x.tmp"), vec![b'z'; 777]).expect("写文件");
    std::fs::write(empty.join("y.tmp"), vec![b'w'; 223]).expect("写文件");

    let before = recycle_count(&volume);
    let item = rule(
        "live-empty",
        "实测清空目录",
        rule_path(PathKind::EmptyDirectory, &empty, vec![]),
    );
    let mut session = Session::new();
    let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &ShellRecycler);
    println!(
        "[EmptyDirectory] 命中 {} 项 / {} B；已清理 {} 子项 / {} B；失败 {}；error={:?}",
        report.found_items,
        report.found_bytes,
        report.cleaned_items,
        report.cleaned_bytes,
        report.failed_items,
        report.error
    );
    assert!(report.succeeded, "清空应成功: {:?}", report.error);
    assert!(empty.exists(), "目录本身必须保留");
    let left = std::fs::read_dir(&empty).map(|it| it.count()).unwrap_or(0);
    assert_eq!(left, 0, "目录应已清空");
    let after = recycle_count(&volume);
    assert_eq!(
        after.wrapping_sub(before),
        2,
        "两个子项都必须进回收站（$I 记录 {before} -> {after}）"
    );

    // ---- 3) TruncateFile：日志截断为 0 ----
    let trunc = root.join("junk-trunc");
    std::fs::create_dir_all(&trunc).expect("建目录");
    let log = trunc.join("app.log");
    std::fs::write(&log, vec![b'q'; 1000]).expect("写文件");

    let before = recycle_count(&volume);
    let item = rule(
        "live-trunc",
        "实测截断日志",
        rule_path(PathKind::TruncateFile, &trunc, vec!["*.log".to_string()]),
    );
    let mut session = Session::new();
    let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &ShellRecycler);
    println!(
        "[TruncateFile] 命中 {} 项 / {} B；已清理 {} 项 / {} B；失败 {}；error={:?}",
        report.found_items,
        report.found_bytes,
        report.cleaned_items,
        report.cleaned_bytes,
        report.failed_items,
        report.error
    );
    assert!(report.succeeded, "截断应成功: {:?}", report.error);
    assert_eq!(
        std::fs::metadata(&log).map(|m| m.len()).unwrap_or(1),
        0,
        "日志应被截断为 0 字节"
    );
    assert!(log.exists(), "文件本身必须保留");
    assert_eq!(
        recycle_count(&volume),
        before,
        "截断不产生回收站记录（文件留在原地）"
    );

    // ---- 4) 护栏：Cookies 必须被拦下 ----
    let guard = root.join("junk-guard");
    std::fs::create_dir_all(&guard).expect("建目录");
    std::fs::write(guard.join("Cookies"), b"secret").expect("写文件");
    std::fs::write(guard.join("ok.tmp"), b"junk").expect("写文件");

    let before = recycle_count(&volume);
    let item = rule(
        "live-guard",
        "实测护栏",
        rule_path(PathKind::Delete, &guard, vec!["*".to_string()]),
    );
    let mut session = Session::new();
    let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &ShellRecycler);
    println!(
        "[护栏] 命中 {} 项；已清理 {}；跳过 {}（{} B）；error={:?}",
        report.found_items,
        report.cleaned_items,
        report.skipped_items,
        report.skipped_bytes,
        report.error
    );
    for (path, outcome) in &report.outcomes {
        match outcome {
            CleanOutcome::Skipped { reason, .. } => println!("  · 跳过 {path}: {reason}"),
            other => println!("  · {path} -> {other:?}"),
        }
    }
    assert_eq!(report.skipped_items, 1, "Cookies 必须被拦下");
    assert!(guard.join("Cookies").exists(), "Cookies 绝不能被动");
    assert!(!guard.join("ok.tmp").exists(), "普通垃圾文件应已被回收");
    assert_eq!(
        recycle_count(&volume).wrapping_sub(before),
        1,
        "只有 ok.tmp 进回收站，Cookies 不得留下任何回收记录"
    );

    println!("\n全部实测通过：真实回收站通道可用，护栏与三态符合预期。");
}
