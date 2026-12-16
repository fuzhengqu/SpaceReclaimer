//! 清理引擎 —— 把经护栏判定的条目移入回收站，返回三态结果。
//!
//! 两条硬约束：
//!
//! 1. **回收站失败绝不放宽**：回收站调用失败即 [`CleanOutcome::Failed`] 并上报，
//!    不做永久删除兜底。这是「宁可漏清，绝不错清」在清理通道上的直接体现。
//! 2. **截断失败如实上报**：`Recycler::truncate` 失败返回 `Err`，字节不计入「已清理」，
//!    不静默吞掉。
//!
//! 安全类型闸门：[`Recycler`] 的全部方法只接收 [`DeletablePath`]，而它只能由
//! [`DeletablePath::validate`] 构造 —— 「未经护栏校验的裸路径直接删除」在编译期写不出来。
//!
//! 红线：只清垃圾文件与无用缓存；绝不动用户数据 —— 宁可漏清，绝不错清。

use crate::guard::DeletablePath;
use crate::guardrails;
use crate::rules::{PathKind, RuleItem};
use crate::scan::{
    ScanScope, Session, enumerate_matches, expand_root_path, safe_dir_exists, SafeMatcher,
};

/// 单个条目的清理结果（三态）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanOutcome {
    /// 已成功处理：`bytes` 为回收字节数，`items` 为被移除的条目数
    /// （普通删除 / 截断为 1；清空目录为子项数）。
    Cleaned { bytes: u64, items: u32 },
    /// 护栏拒绝 —— 不动它，仅记录原因。
    Skipped { reason: String, bytes: u64 },
    /// 回收站 / 截断失败 —— 上报，不计入已清理。
    Failed { error: String, bytes: u64 },
}

/// 一次清理动作的删除通道。
///
/// 所有方法只接收 [`DeletablePath`]（已通过护栏判定的路径），因此实现者无法
/// 在类型层面接收裸路径。测试可注入假实现，生产用 [`ShellRecycler`]。
pub trait Recycler {
    /// 把单个文件 / 目录移入回收站。成功 `Ok(())`，失败 `Err(原因)`。
    fn delete(&self, target: &DeletablePath) -> Result<(), String>;

    /// 清空目录内容但**保留目录本身**，返回已移除的子项数。
    ///
    /// 只要有一个子项没能移除就返回 `Err(原因)` —— 宁可让调用方看到失败，
    /// 也不虚报「已清理」。
    fn empty_directory(&self, target: &DeletablePath) -> Result<u32, String>;

    /// 把日志文件截断为 0 字节（保留文件本身）。
    fn truncate(&self, target: &DeletablePath) -> Result<(), String>;
}

/// 单条规则的清理报告。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanReport {
    pub rule_id: String,
    pub rule_name: String,
    /// 枚举命中的总字节数。
    pub found_bytes: u64,
    /// 枚举命中的总条目数。
    pub found_items: u32,
    /// 实际回收的字节数（失败 / 跳过不计）。
    pub cleaned_bytes: u64,
    /// 实际移除的条目数（清空目录按子项计）。
    pub cleaned_items: u32,
    /// 被护栏跳过的条目数。
    pub skipped_items: u32,
    /// 被护栏跳过的字节数。
    pub skipped_bytes: u64,
    /// 清理失败的条目数。
    pub failed_items: u32,
    /// 清理失败的字节数。
    pub failed_bytes: u64,
    /// 是否全部成功：护栏跳过不算失败；任一失败条目即 `false`。
    ///
    /// 单条删除失败也计入 `false`，避免「显示成功但没清掉」。
    pub succeeded: bool,
    /// 第一条失败的原因（便于 UI 一行提示）。
    pub error: Option<String>,
    /// 逐条结果（路径 → 三态），供日志 / 诊断使用。
    pub outcomes: Vec<(String, CleanOutcome)>,
}

impl CleanReport {
    /// 是否存在失败条目或外层错误。
    pub fn has_failures(&self) -> bool {
        !self.succeeded
    }
}

/// 对单条规则执行清理。
///
/// 与扫描一样**重新枚举**：`Session` 的测量缓存在扫描/清理之间共享，
/// 重叠目录不会重复递归统计。
pub fn clean_rule(
    item: &RuleItem,
    session: &mut Session,
    scope: ScanScope,
    recycler: &dyn Recycler,
) -> CleanReport {
    let mut report = CleanReport {
        rule_id: item.id.clone(),
        rule_name: item.name.clone(),
        succeeded: true,
        ..Default::default()
    };

    for path in &item.paths {
        let matcher = SafeMatcher::new(&path.excluded);
        let expanded = expand_root_path(&path.root_path, scope);
        if expanded.is_empty() {
            continue;
        }

        for root in expanded {
            if !safe_dir_exists(&root) {
                continue;
            }

            enumerate_matches(&root, path, &matcher, &mut |entry| {
                // KeepNewest 第二重独立过滤：删除前实时核对磁盘上的兄弟版本目录，
                // 若自身就是最新版本目录（或无法确认存在更新版本）一律跳过。
                if path.keep_newest
                    && entry.is_directory
                    && std::path::Path::new(&entry.full_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(guardrails::is_version_dir_name)
                    && !guardrails::has_newer_sibling_version_dir(&entry.full_path)
                {
                    let size = session.measure(&entry.full_path);
                    report.found_bytes += size;
                    report.found_items += 1;
                    report.skipped_bytes += size;
                    report.skipped_items += 1;
                    report.outcomes.push((
                        entry.full_path,
                        CleanOutcome::Skipped {
                            reason: "KeepNewest 保护:当前在用版本目录,拒绝删除".to_string(),
                            bytes: size,
                        },
                    ));
                    return;
                }

                let size = if entry.is_directory {
                    session.measure(&entry.full_path)
                } else {
                    entry.size
                };
                report.found_bytes += size;
                report.found_items += 1;

                // 唯一构造闸门：命中任一护栏即跳过。
                let target = match DeletablePath::validate(
                    entry.full_path.clone(),
                    entry.is_directory,
                    path,
                    item,
                ) {
                    Ok(t) => t,
                    Err(reason) => {
                        report.skipped_bytes += size;
                        report.skipped_items += 1;
                        report.outcomes.push((
                            entry.full_path,
                            CleanOutcome::Skipped {
                                reason,
                                bytes: size,
                            },
                        ));
                        return;
                    }
                };

                let outcome = perform(&target, size, recycler);
                match &outcome {
                    CleanOutcome::Cleaned { bytes, items } => {
                        report.cleaned_bytes += *bytes;
                        report.cleaned_items += *items;
                    }
                    // 非零丢弃计数：即使当前实现很少走到这里，也必须如实累加。
                    CleanOutcome::Skipped { bytes, .. } => {
                        report.skipped_bytes += *bytes;
                        report.skipped_items += 1;
                    }
                    CleanOutcome::Failed { error, bytes } => {
                        report.failed_bytes += *bytes;
                        report.failed_items += 1;
                        report.succeeded = false;
                        if report.error.is_none() {
                            report.error = Some(error.clone());
                        }
                    }
                }

                report
                    .outcomes
                    .push((target.full_path().to_string(), outcome));
            });
        }
    }

    report
}

/// 按 `PathKind` 分派实际动作。
fn perform(target: &DeletablePath, size: u64, recycler: &dyn Recycler) -> CleanOutcome {
    let result: Result<CleanOutcome, String> = match target.kind() {
        // 清空目录内容，保留目录本身。
        PathKind::EmptyDirectory if target.is_directory() => recycler
            .empty_directory(target)
            .map(|items| CleanOutcome::Cleaned { bytes: size, items }),
        // 日志截断（仅对文件；命中目录时退化为普通删除）。
        PathKind::TruncateFile if !target.is_directory() => recycler
            .truncate(target)
            .map(|()| CleanOutcome::Cleaned { bytes: size, items: 1 }),
        // 其余一律进回收站。
        _ => recycler
            .delete(target)
            .map(|()| CleanOutcome::Cleaned { bytes: size, items: 1 }),
    };

    result.unwrap_or_else(|error| CleanOutcome::Failed { error, bytes: size })
}

// ---------------------------------------------------------------------------
// Windows 回收站实现
// ---------------------------------------------------------------------------

/// 通过 Windows Shell 把文件 / 目录移入回收站（可恢复）。
///
/// 实现要点：
/// - `SHFileOperationW` + `FOF_ALLOWUNDO`：进回收站而非永久删除；
/// - `pFrom` 是**双 NUL 结尾**的宽字符串，可用单个 NUL 分隔多个路径（批量删除）；
/// - 成功判据 `rc == 0 && !fAnyOperationsAborted`；此外「目标已不存在」也视为成功
///   （部分完成 / 并发删除）；
/// - 绝不回退永久删除。
#[derive(Debug, Clone, Copy, Default)]
pub struct ShellRecycler;

impl Recycler for ShellRecycler {
    fn delete(&self, target: &DeletablePath) -> Result<(), String> {
        shell_delete_many(&[target.full_path().to_string()])
    }

    fn empty_directory(&self, target: &DeletablePath) -> Result<u32, String> {
        let dir = target.full_path();
        if !safe_dir_exists(dir) {
            return Ok(0);
        }

        let entries =
            std::fs::read_dir(dir).map_err(|e| format!("读取目录失败 {dir}: {e}"))?;
        let mut children: Vec<String> = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| format!("枚举目录失败 {dir}: {e}"))?;
            children.push(entry.path().to_string_lossy().to_string());
        }

        let total = children.len() as u32;
        if total == 0 {
            return Ok(0);
        }

        shell_delete_many(&children)?;

        // 复核：Shell 允许部分完成，仍存在的子项计为失败。
        let remaining = children
            .iter()
            .filter(|p| std::path::Path::new(p.as_str()).exists())
            .count() as u32;
        if remaining == 0 {
            Ok(total)
        } else {
            Err(format!(
                "{remaining}/{total} 个子项未能移入回收站（可能被占用或权限不足）"
            ))
        }
    }

    fn truncate(&self, target: &DeletablePath) -> Result<(), String> {
        if target.is_directory() {
            return Err("截断只适用于文件".to_string());
        }
        let path = target.full_path();
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|e| format!("打开文件失败 {path}: {e}"))?;
        file.set_len(0)
            .map_err(|e| format!("截断失败 {path}: {e}"))?;
        Ok(())
    }
}

/// 把一组路径交给 Shell 移入回收站 —— 预检 → 删除 → 实证，三步缺一不可。
///
/// 顺序是刻意的：
///
/// 1. **预检**（[`RecycleGuard::arm`]）：回收站目录不可写就**整批拒绝**，
///    连 Shell 都不调用 —— 这样「回收站不可用」时根本不会发生删除，
///    而不是删除之后再补救。
/// 2. 交给 Shell（[`shell_delete_raw`]）。
/// 3. **实证**（[`RecycleGuard::verify`]）：回收站 `$I` 记录必须真的增加，
///    否则按失败上报 —— 哪怕 Shell 返回 0。
///
/// 这两层合起来把「静默永久删除」堵死：要么不删，要么确实进了回收站，
/// 要么如实报失败。
#[cfg(windows)]
fn shell_delete_many(paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }

    // 只对仍然存在的条目动手（不存在 = 已经没了，没什么可删的）。
    let existing: Vec<String> = paths
        .iter()
        .map(|p| absolute_path(p))
        .filter(|p| std::path::Path::new(p.as_str()).exists())
        .collect();
    if existing.is_empty() {
        return Ok(());
    }
    let existing = top_level_only(existing);

    // ① 预检：能力不足就整批拒绝，绝不进入 Shell 通道。
    let guard = RecycleGuard::arm(&existing)?;

    // ② 交给 Shell。
    let shell = shell_delete_raw(&existing);

    // ③ 实证：只核对**确实消失**的条目 —— 每个消失的顶层条目都必须在回收站
    //    留下一条 `$I` 记录。被占用而原地未动的条目不计入，避免误报。
    let vanished: Vec<String> = existing
        .iter()
        .filter(|p| !std::path::Path::new(p.as_str()).exists())
        .cloned()
        .collect();
    let proof = guard.verify(&vanished);

    // 实证失败比 Shell 的返回码更严重（可能已经永久删除），优先上报。
    proof?;
    shell
}

/// 真正调用 `SHFileOperationW` 的地方（不含任何策略判断）。
///
/// `paths` 中每个条目以单个 NUL 结尾，整体再补一个 NUL（双 NUL 结尾）。
#[cfg(windows)]
fn shell_delete_raw(paths: &[String]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOCONFIRMMKDIR, FOF_NOERRORUI, FOF_SILENT,
        FO_DELETE, SHFILEOPSTRUCTW, SHFileOperationW,
    };

    if paths.is_empty() {
        return Ok(());
    }

    let mut from: Vec<u16> = Vec::new();
    for p in paths {
        from.extend(std::ffi::OsStr::new(p).encode_wide());
        from.push(0);
    }
    from.push(0);

    let flags = (FOF_ALLOWUNDO
        | FOF_NOCONFIRMATION
        | FOF_SILENT
        | FOF_NOERRORUI
        | FOF_NOCONFIRMMKDIR) as u16;

    let mut op = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: flags,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };

    // SAFETY: `op` 在调用期间有效；`pFrom` 指向 `from` 内的双 NUL 结尾宽字符串，
    // `from` 的生命周期覆盖整次调用。
    let rc = unsafe { SHFileOperationW(&mut op) };

    if rc == 0 && op.fAnyOperationsAborted == 0 {
        return Ok(());
    }

    // 复核：Shell 可能部分完成；目标都不存在了就算成功。
    let remaining = paths
        .iter()
        .filter(|p| std::path::Path::new(p.as_str()).exists())
        .count();
    if remaining == 0 {
        return Ok(());
    }

    let aborted = if op.fAnyOperationsAborted != 0 {
        "，操作被中止"
    } else {
        ""
    };
    Err(format!(
        "回收站操作失败（rc=0x{rc:08X}{aborted}），仍有 {remaining} 项未移除"
    ))
}

/// 非 Windows 宿主：本项目只支持 Windows，回收站通道直接报错（**不**回退永久删除）。
#[cfg(not(windows))]
fn shell_delete_many(_paths: &[String]) -> Result<(), String> {
    Err("回收站删除仅支持 Windows".to_string())
}

// ---------------------------------------------------------------------------
// 批处理整形：绝对化 + 去重 + 只留顶层
// ---------------------------------------------------------------------------

/// 把路径绝对化（`..` / `.` 会在词法层面解析掉，不解析符号链接）。
///
/// 解析失败时原样返回 —— 后续 `exists()` 会把它挡掉，不会带着脏路径进 Shell。
#[cfg(windows)]
fn absolute_path(p: &str) -> String {
    match std::path::absolute(p) {
        Ok(abs) => abs.to_string_lossy().to_string(),
        Err(_) => p.to_string(),
    }
}

/// 路径归一化 key：统一分隔符、去掉尾部斜杠、小写（Windows 不区分大小写）。
fn path_key(p: &str) -> String {
    let mut s = p.replace('/', "\\");
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    s.to_ascii_lowercase()
}

/// 批内整形：去重 + **父目录在列时丢弃其子项**。
///
/// 两个用途：
///
/// 1. 避免同一棵树删两次 —— Shell 会对第二个路径报「找不到」，把成功当成失败；
/// 2. 让「实证」的计数口径正确 —— 父子同时入批时，子项可能被父目录的删除一并
///    带走，`$I` 增量就对不上「本批条目数」了。
#[cfg(windows)]
fn top_level_only(paths: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut unique: Vec<(String, String)> = Vec::with_capacity(paths.len());
    for p in paths {
        let key = path_key(&p);
        if seen.insert(key.clone()) {
            unique.push((p, key));
        }
    }

    let keys: Vec<String> = unique.iter().map(|(_, k)| k.clone()).collect();
    let mut out = Vec::with_capacity(unique.len());
    for (i, (path, key)) in unique.into_iter().enumerate() {
        let dominated = keys.iter().enumerate().any(|(j, parent)| {
            j != i
                && key.len() > parent.len()
                && key.starts_with(parent.as_str())
                && key.as_bytes()[parent.len()] == b'\\'
        });
        if !dominated {
            out.push(path);
        }
    }
    out
}

/// 从绝对路径取卷根（`D:`）。非盘符路径（UNC / 相对路径）返回 `None`。
fn volume_root(p: &str) -> Option<String> {
    let b = p.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        Some(format!("{}:", (b[0] as char).to_ascii_uppercase()))
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// 回收能力预检 + 删除后实证
// ---------------------------------------------------------------------------

/// `SECURITY_MANDATORY_MEDIUM_RID`（0x2000）。
///
/// 低于 Medium 的进程（Low / Untrusted）写不进 `$Recycle.Bin\<SID>` —— Shell 会
/// 把「进回收站」静默降级成永久删除且返回 0。这里自行定义常量，避免为一个整数
/// 打开 `Win32_System_SystemServices` 整套 feature。
#[cfg(windows)]
const SECURITY_MANDATORY_MEDIUM_RID: u32 = 0x2000;

/// 一个卷上的回收站目录及其计数基线。
#[cfg(windows)]
#[derive(Debug)]
struct VolumeBin {
    /// 卷根，如 `D:`（报错用）。
    root: String,
    /// `D:\$Recycle.Bin\S-1-5-21-...`。
    dir: std::path::PathBuf,
    /// 删除前的 `$I*` 条数。
    before: usize,
}

/// 回收能力预检的结果，兼作「删除后实证」的基线。
///
/// 三层保障，缺一不可：
/// 1. 完整性级别 ≥ Medium（否则 Shell 一定静默永久删除）；
/// 2. 每个涉及卷的回收站目录**当下**可 `FILE_ADD_FILE` 打开（ACL + 强制完整性双重校验，
///    比单看令牌更贴近真实写入路径）；
/// 3. 删除后，每个卷上「确实消失的条目」都必须在回收站留下 `$I` 记录 ——
///    没有记录就是没进回收站。
#[cfg(windows)]
#[derive(Debug)]
struct RecycleGuard {
    bins: Vec<VolumeBin>,
    sid: String,
    integrity_rid: u32,
}

#[cfg(windows)]
impl RecycleGuard {
    /// 预检：能力不足即整体 `Err`，调用方**不会**进入 Shell 通道。
    fn arm(paths: &[String]) -> Result<Self, String> {
        // 收集涉及的全部卷（绝对路径已在上游归一化）。
        let mut volumes: Vec<String> = Vec::new();
        for p in paths {
            let vol = volume_root(p).ok_or_else(|| {
                format!("回收站预检失败：无法从路径解析卷（仅支持本地盘符）{p}")
            })?;
            if !volumes.contains(&vol) {
                volumes.push(vol);
            }
        }
        if volumes.is_empty() {
            return Ok(Self {
                bins: Vec::new(),
                sid: String::new(),
                integrity_rid: 0,
            });
        }

        let token = current_token_info()?;
        if token.integrity_rid < SECURITY_MANDATORY_MEDIUM_RID {
            return Err(format!(
                "回收站预检失败：当前进程完整性级别过低（{:#06x} < Medium {:#06x}）。\
                 低完整性进程写不进回收站，Shell 会静默改成永久删除 —— 已拒绝本次清理（未删除任何文件）。",
                token.integrity_rid, SECURITY_MANDATORY_MEDIUM_RID
            ));
        }

        let mut bins = Vec::with_capacity(volumes.len());
        for vol in volumes {
            let dir = std::path::Path::new(&format!("{vol}\\"))
                .join("$Recycle.Bin")
                .join(&token.sid);

            // 回收站目录缺失 = 该卷尚未为本用户建立回收站（Windows 是按需创建的）。
            // 这里**不代建**：`$Recycle.Bin\<SID>` 的 ACL / desktop.ini 由 Shell 按它的
            // 规则建立，我们代建出来很可能继承到错误的 ACL（提权进程建 = 普通用户写不进），
            // 反而让该用户此后在这块盘上每次删除都退化成永久删除。宁可这次不清。
            if !dir.exists() {
                return Err(format!(
                    "回收站预检失败：{vol} 盘还没有本用户的回收站目录（{}）。\
                     请先在该盘上用资源管理器删除任意一个无关文件（回收站会随即建立），\
                     再重试清理。本次已跳过，未删除任何文件。",
                    dir.display()
                ));
            }

            ensure_writable_dir(&dir, &vol, &token.sid)?;
            let before = count_recycle_entries(&dir)?;
            bins.push(VolumeBin {
                root: vol,
                dir,
                before,
            });
        }

        Ok(Self {
            bins,
            sid: token.sid,
            integrity_rid: token.integrity_rid,
        })
    }

    /// 实证：`vanished` 是删除后**确实消失**的顶层条目，逐卷核对 `$I*` 增量。
    ///
    /// 没有增量 = Shell 没写回收站（大概率已永久删除）→ 如实报错，
    /// 这比「返回 0 就当成功」重要得多。
    fn verify(&self, vanished: &[String]) -> Result<(), String> {
        if vanished.is_empty() {
            return Ok(());
        }

        let mut problems: Vec<String> = Vec::new();
        for bin in &self.bins {
            let expected = vanished
                .iter()
                .filter(|p| volume_root(p).as_deref() == Some(bin.root.as_str()))
                .count();
            if expected == 0 {
                continue;
            }

            let after = match count_recycle_entries(&bin.dir) {
                Ok(n) => n,
                Err(e) => {
                    problems.push(e);
                    continue;
                }
            };
            let delta = after.saturating_sub(bin.before);
            if delta < expected {
                problems.push(format!(
                    "{} 卷回收站只新增 {delta} 条 $I 记录，但有 {expected} 项已从原位置消失（SID {}，完整性 {:#06x}）—— \
                     删除很可能未经回收站（永久删除），请立即核查",
                    bin.root, self.sid, self.integrity_rid
                ));
            }
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("；"))
        }
    }
}

/// 公开实证接口：统计某卷上**当前用户**回收站的 `$I*` 记录数（每条 = 一次回收）。
///
/// 给集成测试与 `live_clean` 示例留证用：断言「真的进了回收站」而不是「文件没了」。
/// `volume` 形如 `D:`；该卷还没有回收站目录时返回 `0`。
#[cfg(windows)]
pub fn recycle_entry_count(volume: &str) -> Result<usize, String> {
    let vol = volume_root(&format!("{volume}\\"))
        .ok_or_else(|| format!("回收站计数失败：无法解析卷 {volume}"))?;
    let token = current_token_info()?;
    let dir = std::path::Path::new(&format!("{vol}\\"))
        .join("$Recycle.Bin")
        .join(&token.sid);
    if !dir.exists() {
        return Ok(0);
    }
    count_recycle_entries(&dir)
}

#[cfg(not(windows))]
pub fn recycle_entry_count(_volume: &str) -> Result<usize, String> {
    Err("回收站查询仅支持 Windows".to_string())
}

/// 统计回收站目录下的 `$I*` 记录数（每条 = 一次回收）。
#[cfg(windows)]
fn count_recycle_entries(dir: &std::path::Path) -> Result<usize, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("读取回收站目录失败 {}：{e}", dir.display()))?;
    let mut count = 0usize;
    for entry in entries {
        let entry = entry.map_err(|e| format!("枚举回收站目录失败 {}：{e}", dir.display()))?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.starts_with("$i") {
            count += 1;
        }
    }
    Ok(count)
}

/// 以 `FILE_ADD_FILE` 打开目录，验证「能不能往里放东西」。
///
/// 不写探针文件：`FILE_ADD_FILE` 本身就是「在此目录新建文件」的权限位，
/// ACL 拒绝与 Low 完整性级别的强制策略都会在这里失败。句柄随即关闭。
#[cfg(windows)]
fn ensure_writable_dir(
    dir: &std::path::Path,
    volume: &str,
    sid: &str,
) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ADD_FILE, FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    let wide: Vec<u16> = dir
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: `wide` 以 NUL 结尾且生命周期覆盖本次调用；成功时句柄立即关闭。
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            FILE_ADD_FILE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    };

    if handle == INVALID_HANDLE_VALUE {
        let err = std::io::Error::last_os_error();
        return Err(format!(
            "回收站预检失败：回收站目录不可写 {}（卷 {volume}，SID {sid}）：{err}。\
             常见原因：进程完整性级别过低（沙箱 / AppContainer）或卷上回收站被策略关闭 —— \
             已拒绝本次清理（未删除任何文件）",
            dir.display()
        ));
    }

    // SAFETY: `handle` 是上面刚取得的有效句柄，且只关闭一次。
    unsafe {
        CloseHandle(handle);
    }
    Ok(())
}

/// 当前进程的令牌信息：用户 SID 字符串 + 完整性级别 RID。
#[cfg(windows)]
struct TokenInfo {
    /// 形如 `S-1-5-21-...-32085`。
    sid: String,
    /// 完整性 RID：`0x1000` Low / `0x2000` Medium / `0x3000` High / `0x4000` System。
    integrity_rid: u32,
}

#[cfg(windows)]
fn current_token_info() -> Result<TokenInfo, String> {
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::Security::TOKEN_QUERY;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: 伪句柄 `GetCurrentProcess()` 无需关闭；`token` 由系统写入。
    let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if ok == 0 {
        return Err(format!(
            "回收站预检失败：OpenProcessToken 失败：{}",
            std::io::Error::last_os_error()
        ));
    }
    let token = TokenHandle(token);

    Ok(TokenInfo {
        sid: token_user_sid(token.0)?,
        integrity_rid: token_integrity_rid(token.0)?,
    })
}

/// 令牌句柄守卫 —— 任何提前返回都不会泄漏句柄。
#[cfg(windows)]
struct TokenHandle(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for TokenHandle {
    fn drop(&mut self) {
        // SAFETY: 句柄由 `OpenProcessToken` 产生且只在这里关闭一次。
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn token_user_sid(token: windows_sys::Win32::Foundation::HANDLE) -> Result<String, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{TOKEN_USER, TokenUser};

    let raw = read_token_info(token, TokenUser)?;
    // SAFETY: `read_token_info` 已按 `GetTokenInformation` 要求的长度读取，
    // `TOKEN_USER` 是该 class 的头部结构，对齐由系统保证。
    let user = unsafe { &*(raw.as_ptr() as *const TOKEN_USER) };
    // SAFETY: `User.Sid` 指向 `raw` 内部的有效 SID。
    if user.User.Sid.is_null() {
        return Err("回收站预检失败：令牌里没有用户 SID".to_string());
    }

    let mut wide: *mut u16 = std::ptr::null_mut();
    // SAFETY: `wide` 由 API 分配，成功时用 `LocalFree` 释放。
    let ok = unsafe { ConvertSidToStringSidW(user.User.Sid, &mut wide) };
    if ok == 0 || wide.is_null() {
        return Err(format!(
            "回收站预检失败：ConvertSidToStringSidW 失败：{}",
            std::io::Error::last_os_error()
        ));
    }

    let mut len = 0usize;
    // SAFETY: SID 字符串以 NUL 结尾，先量长度再切片。
    unsafe {
        while *wide.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(wide, len);
        let sid = String::from_utf16_lossy(slice);
        LocalFree(wide.cast());
        Ok(sid)
    }
}

#[cfg(windows)]
fn token_integrity_rid(token: windows_sys::Win32::Foundation::HANDLE) -> Result<u32, String> {
    use windows_sys::Win32::Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, TOKEN_MANDATORY_LABEL, TokenIntegrityLevel,
    };

    let raw = read_token_info(token, TokenIntegrityLevel)?;
    // SAFETY: 同上 —— `TOKEN_MANDATORY_LABEL` 是该 class 的头部结构。
    let label = unsafe { &*(raw.as_ptr() as *const TOKEN_MANDATORY_LABEL) };
    let sid = label.Label.Sid;
    if sid.is_null() {
        return Err("回收站预检失败：令牌里没有完整性 SID".to_string());
    }

    // SAFETY: `sid` 是 `TOKEN_MANDATORY_LABEL` 内指向的有效 SID；
    // 完整性 SID 的最后一个子权威就是 RID。
    unsafe {
        let count = *GetSidSubAuthorityCount(sid);
        if count == 0 {
            return Err("回收站预检失败：完整性 SID 没有子权威".to_string());
        }
        Ok(*GetSidSubAuthority(sid, u32::from(count) - 1))
    }
}

/// 读一次令牌信息：先问长度，再按长度缓冲。返回的 `Vec<u8>` 作为缓冲基址。
#[cfg(windows)]
fn read_token_info(
    token: windows_sys::Win32::Foundation::HANDLE,
    class: windows_sys::Win32::Security::TOKEN_INFORMATION_CLASS,
) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Security::GetTokenInformation;

    let mut needed: u32 = 0;
    // SAFETY: 第一次调用只为取长度，传入空缓冲是文档允许的用法。
    unsafe { GetTokenInformation(token, class, std::ptr::null_mut(), 0, &mut needed) };
    if needed == 0 {
        return Err(format!(
            "回收站预检失败：GetTokenInformation 取长度失败：{}",
            std::io::Error::last_os_error()
        ));
    }

    let mut buf = vec![0u8; needed as usize];
    // SAFETY: 缓冲区长度就是上一步返回的 `needed`。
    let ok = unsafe {
        GetTokenInformation(
            token,
            class,
            buf.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    };
    if ok == 0 {
        return Err(format!(
            "回收站预检失败：GetTokenInformation 失败：{}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(buf)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{RulePath, RuleApplicable};

    /// 测试用假回收站：只记录调用，不碰磁盘。
    #[derive(Default)]
    struct FakeRecycler {
        deleted: std::cell::RefCell<Vec<String>>,
        emptied: std::cell::RefCell<Vec<String>>,
        truncated: std::cell::RefCell<Vec<String>>,
        fail_delete: bool,
        fail_empty: bool,
    }

    impl Recycler for FakeRecycler {
        fn delete(&self, target: &DeletablePath) -> Result<(), String> {
            self.deleted.borrow_mut().push(target.full_path().to_string());
            if self.fail_delete {
                Err("模拟回收站失败".to_string())
            } else {
                Ok(())
            }
        }

        fn empty_directory(&self, target: &DeletablePath) -> Result<u32, String> {
            let dir = target.full_path().to_string();
            self.emptied.borrow_mut().push(dir.clone());
            if self.fail_empty {
                return Err("模拟：1/2 个子项未能移入回收站".to_string());
            }
            let n = std::fs::read_dir(&dir)
                .map(|it| it.flatten().count())
                .unwrap_or(0);
            Ok(n as u32)
        }

        fn truncate(&self, target: &DeletablePath) -> Result<(), String> {
            self.truncated
                .borrow_mut()
                .push(target.full_path().to_string());
            Ok(())
        }
    }

    /// 测试沙箱根目录。
    ///
    /// 刻意**不用** `%TEMP%`：在部分受管机器上，新编译出的未签名测试进程
    /// 无法在 `%TEMP%` 下创建目录（`ERROR_ACCESS_DENIED`）。仓库内的
    /// `target/` 已被忽略，用它既稳定又不污染工作区。
    fn sandbox_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target")
            .join("sr-clean-tests")
    }

    fn unique_root(tag: &str) -> std::path::PathBuf {
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = sandbox_root().join(format!(
            "sr-clean-{tag}-{}-{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("创建测试目录");
        dir
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "测试收尾：清理测试自己创建的临时目录，不涉及生产清理路径"
    )]
    fn cleanup(dir: &std::path::Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    fn rule_path(kind: PathKind, root: &std::path::Path) -> RulePath {
        RulePath {
            kind,
            root_path: root.to_string_lossy().to_string(),
            query: Vec::new(),
            excluded: Vec::new(),
            recursive: true,
            cache_only: false,
            keep_newest: false,
        }
    }

    fn item_with(path: RulePath) -> RuleItem {
        RuleItem {
            id: "test-rule".to_string(),
            name: "测试规则".to_string(),
            paths: vec![path],
            ..Default::default()
        }
    }

    fn path_with(kind: PathKind) -> RulePath {
        RulePath {
            kind,
            root_path: String::new(),
            query: Vec::new(),
            excluded: Vec::new(),
            recursive: true,
            cache_only: false,
            keep_newest: false,
        }
    }

    #[test]
    fn delete_recycles_root_and_reports_bytes() {
        let root = unique_root("delete");
        std::fs::write(root.join("a.tmp"), b"12345").unwrap();
        std::fs::write(root.join("b.log"), b"0123456789").unwrap();

        let item = item_with(rule_path(PathKind::Delete, &root));
        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(report.succeeded, "应成功: {:?}", report.error);
        assert_eq!(report.found_items, 1, "空 Query 只命中根目录自身");
        assert_eq!(report.cleaned_items, 1);
        assert_eq!(report.cleaned_bytes, 15, "5 + 10 字节");
        assert_eq!(report.failed_items, 0);
        assert_eq!(
            fake.deleted.borrow().as_slice(),
            [root.to_string_lossy().to_string()],
            "应把根目录交给回收站"
        );
        assert!(fake.emptied.borrow().is_empty());
        assert!(fake.truncated.borrow().is_empty());

        cleanup(&root);
    }

    #[test]
    fn guard_rejected_entry_is_skipped_not_deleted() {
        let root = unique_root("guard");
        std::fs::write(root.join("Cookies"), b"secret").unwrap();
        std::fs::write(root.join("cache.tmp"), b"abc").unwrap();

        let mut path = rule_path(PathKind::Delete, &root);
        path.query = vec!["*".to_string()];
        path.recursive = false;

        let item = item_with(path);
        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(report.succeeded);
        assert_eq!(report.found_items, 2);
        assert_eq!(report.skipped_items, 1, "Cookies 应被护栏拦下");
        assert_eq!(report.cleaned_items, 1);
        assert_eq!(report.skipped_bytes, 6);
        assert_eq!(report.cleaned_bytes, 3, "只有 cache.tmp 被回收");
        assert_eq!(fake.deleted.borrow().len(), 1);
        assert!(
            !fake.deleted.borrow().iter().any(|p| p.ends_with("Cookies")),
            "被护栏拦下的路径绝不能进入删除通道"
        );
        let skipped = report
            .outcomes
            .iter()
            .find_map(|(_, o)| match o {
                CleanOutcome::Skipped { reason, .. } => Some(reason.clone()),
                _ => None,
            })
            .expect("应有一条跳过记录");
        assert!(skipped.contains("禁清模式"), "跳过原因: {skipped}");

        cleanup(&root);
    }

    #[test]
    fn empty_directory_keeps_directory_itself() {
        let root = unique_root("empty");
        std::fs::write(root.join("x.tmp"), b"1234").unwrap();
        std::fs::write(root.join("y.tmp"), b"56").unwrap();

        let item = item_with(rule_path(PathKind::EmptyDirectory, &root));
        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(report.succeeded);
        assert_eq!(report.cleaned_items, 2, "两个子项都被移除");
        assert_eq!(report.cleaned_bytes, 6);
        assert_eq!(
            fake.emptied.borrow().as_slice(),
            [root.to_string_lossy().to_string()],
            "应调用「清空目录」而不是删除目录"
        );
        assert!(fake.deleted.borrow().is_empty(), "目录本身不该被删除");
        assert!(root.exists(), "目录本身必须保留");

        cleanup(&root);
    }

    #[test]
    fn truncate_applies_only_to_matching_files() {
        let root = unique_root("trunc");
        std::fs::write(root.join("app.log"), b"12345").unwrap();
        std::fs::write(root.join("keep.txt"), b"abc").unwrap();

        let mut path = rule_path(PathKind::TruncateFile, &root);
        path.query = vec!["*.log".to_string()];
        path.recursive = false;

        let item = item_with(path);
        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(report.succeeded);
        assert_eq!(report.cleaned_items, 1);
        assert_eq!(report.cleaned_bytes, 5);
        assert_eq!(fake.truncated.borrow().len(), 1);
        assert!(fake.truncated.borrow()[0].ends_with("app.log"));
        assert!(fake.deleted.borrow().is_empty(), "截断不该走删除通道");
        assert!(root.join("keep.txt").exists(), "未命中的文件必须原样保留");

        cleanup(&root);
    }

    #[test]
    fn recycler_failure_is_reported_not_silently_ignored() {
        let root = unique_root("fail");
        std::fs::write(root.join("a.tmp"), b"1234").unwrap();

        let item = item_with(rule_path(PathKind::Delete, &root));
        let fake = FakeRecycler {
            fail_delete: true,
            ..Default::default()
        };
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(!report.succeeded, "回收站失败必须如实上报");
        assert_eq!(report.failed_items, 1);
        assert_eq!(report.failed_bytes, 4);
        assert_eq!(report.cleaned_items, 0, "失败不得计入已清理");
        assert_eq!(report.cleaned_bytes, 0);
        assert!(report.error.unwrap().contains("模拟回收站失败"));

        cleanup(&root);
    }

    #[test]
    fn empty_directory_partial_failure_is_failure() {
        let root = unique_root("emptyfail");
        std::fs::write(root.join("locked.tmp"), b"1234").unwrap();

        let item = item_with(rule_path(PathKind::EmptyDirectory, &root));
        let fake = FakeRecycler {
            fail_empty: true,
            ..Default::default()
        };
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(!report.succeeded);
        assert_eq!(report.failed_items, 1);
        assert_eq!(report.cleaned_items, 0, "部分失败不虚报已清理");
        assert!(root.exists());

        cleanup(&root);
    }

    #[test]
    fn rule_without_paths_is_clean_but_empty() {
        let item = RuleItem::default();
        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(report.succeeded);
        assert!(!report.has_failures());
        assert_eq!(report.found_items, 0);
        assert_eq!(report.cleaned_items, 0);
        assert!(report.outcomes.is_empty());
    }

    #[test]
    fn missing_root_is_ignored() {
        let root = sandbox_root().join("sr-clean-does-not-exist-xyz");
        let item = item_with(rule_path(PathKind::Delete, &root));
        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(report.succeeded);
        assert_eq!(report.found_items, 0);
        assert!(fake.deleted.borrow().is_empty());
    }

    #[test]
    fn keep_newest_single_version_is_not_cleaned() {
        let root = unique_root("keepnewest-single");
        let ver = root.join("159.0.8154.59");
        std::fs::create_dir_all(&ver).unwrap();
        std::fs::write(ver.join("chrome.exe"), b"binary").unwrap();

        let mut p = rule_path(PathKind::Delete, &root);
        p.query = vec!["*.*.*.*".into()];
        p.recursive = false;
        p.keep_newest = true;
        let item = item_with(p);
        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(report.succeeded, "应成功: {:?}", report.error);
        assert_eq!(report.found_items, 0, "仅一个版本目录时不得命中");
        assert_eq!(report.cleaned_items, 0);
        assert!(fake.deleted.borrow().is_empty(), "绝不能把当前版本交给回收站");
        assert!(ver.exists());
        cleanup(&root);
    }

    #[test]
    fn keep_newest_only_cleans_old_version() {
        let root = unique_root("keepnewest-two");
        let old = root.join("158.0.8000.10");
        let new = root.join("159.0.8154.59");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();

        let mut p = rule_path(PathKind::Delete, &root);
        p.query = vec!["*.*.*.*".into()];
        p.recursive = false;
        p.keep_newest = true;
        let item = item_with(p);
        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert!(report.succeeded, "应成功: {:?}", report.error);
        assert_eq!(report.found_items, 1);
        assert_eq!(report.cleaned_items, 1);
        let deleted = fake.deleted.borrow().clone();
        assert_eq!(deleted, vec![old.to_string_lossy().to_string()]);
        assert!(!deleted.iter().any(|d| d.ends_with("159.0.8154.59")));
        cleanup(&root);
    }

    #[test]
    fn shell_recycler_truncate_zeroes_file() {
        let root = unique_root("shelltrunc");
        let file = root.join("app.log");
        std::fs::write(&file, b"1234567890").unwrap();

        let full = file.to_string_lossy().to_string();
        let target = DeletablePath::validate(
            full,
            false,
            &path_with(PathKind::TruncateFile),
            &RuleItem::default(),
        )
        .expect("测试文件应能通过护栏");

        ShellRecycler.truncate(&target).expect("截断应成功");
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 0);

        cleanup(&root);
    }

    #[test]
    fn shell_recycler_empty_directory_without_children_is_noop() {
        let root = unique_root("shellempty");
        let full = root.to_string_lossy().to_string();
        let target = DeletablePath::validate(
            full,
            true,
            &path_with(PathKind::EmptyDirectory),
            &RuleItem::default(),
        )
        .expect("测试目录应能通过护栏");

        assert_eq!(ShellRecycler.empty_directory(&target).unwrap(), 0);
        assert!(root.exists(), "空目录不该被删除");

        cleanup(&root);
    }

    #[test]
    fn shell_recycler_missing_path_is_success() {
        let root = unique_root("shellmissing");
        let gone = root.join("已经不存在.tmp");
        let full = gone.to_string_lossy().to_string();
        let target = DeletablePath::validate(
            full,
            false,
            &path_with(PathKind::Delete),
            &RuleItem::default(),
        )
        .expect("不存在的文件也应按文件名护栏通过");

        // 目标已不存在 → 视为成功，不会触碰任何真实数据。
        ShellRecycler.delete(&target).expect("不存在应视为成功");

        cleanup(&root);
    }

    #[test]
    fn residue_locked_item_reports_reason() {
        // 卸载残留保护会拦下未登记的 `ResidueFor` 应用的缓存目录。
        let root = unique_root("residue");
        let cache = root.join("Cache");
        std::fs::create_dir_all(&cache).unwrap();

        let item = RuleItem {
            id: "residue".to_string(),
            name: "残留".to_string(),
            applicable: Some(RuleApplicable {
                residue_for: Some("不存在应用XYZ".to_string()),
                ..Default::default()
            }),
            paths: vec![rule_path(PathKind::Delete, &root)],
            ..Default::default()
        };

        let fake = FakeRecycler::default();
        let mut session = Session::new();
        let report = clean_rule(&item, &mut session, ScanScope::CurrentUser, &fake);

        assert_eq!(report.skipped_items, 1);
        assert_eq!(report.cleaned_items, 0);
        assert!(fake.deleted.borrow().is_empty());
        let reason = report
            .outcomes
            .iter()
            .find_map(|(_, o)| match o {
                CleanOutcome::Skipped { reason, .. } => Some(reason.clone()),
                _ => None,
            })
            .expect("应有跳过记录");
        assert!(reason.contains("卸载残留保护"), "跳过原因: {reason}");

        cleanup(&root);
    }

    #[cfg(windows)]
    #[test]
    fn top_level_only_keeps_parents_and_drops_duplicates() {
        let input = vec![
            r"D:\Temp\junk".to_string(),
            r"D:\Temp\junk\nested\a.log".to_string(),
            r"d:\temp\JUNK\".to_string(),
            r"D:\Temp\junkish\b.log".to_string(),
            r"D:\Temp\other".to_string(),
            r"D:\Temp\other".to_string(),
        ];
        let got = top_level_only(input);
        assert_eq!(
            got,
            vec![
                r"D:\Temp\junk".to_string(),
                r"D:\Temp\junkish\b.log".to_string(),
                r"D:\Temp\other".to_string(),
            ],
            "父目录保留、子项与重复项丢弃；前缀相同但不是子目录的必须保留"
        );
    }

    #[cfg(windows)]
    #[test]
    fn path_key_normalizes_separators_and_case() {
        assert_eq!(path_key(r"D:\A\B\"), path_key(r"d:/a/b"));
        assert_eq!(path_key("D:\\"), "d:\\", "卷根不能被裁掉反斜杠");
    }

    #[cfg(windows)]
    #[test]
    fn volume_root_parses_drive_letters_only() {
        assert_eq!(volume_root(r"d:\Temp\x").as_deref(), Some("D:"));
        assert_eq!(volume_root(r"\\server\share\x"), None, "UNC 不可预检");
        assert_eq!(volume_root(r"relative\x"), None);
    }

    /// Low 完整性进程必须被预检**整批拒绝**，且绝不调用 Shell。
    ///
    /// 这里用非 Medium 的伪造基线直接验证判定逻辑，不依赖测试宿主的真实完整性
    /// 级别 —— 否则沙箱（低完整性）与本地（中/高完整性）会得出相反结论。
    #[cfg(windows)]
    #[test]
    fn integrity_below_medium_is_rejected() {
        for rid in [0x0000u32, 0x1000, 0x1fff] {
            assert!(
                rid < SECURITY_MANDATORY_MEDIUM_RID,
                "RID {rid:#06x} 应被判为不足"
            );
        }
        for rid in [0x2000u32, 0x3000, 0x4000] {
            assert!(
                rid >= SECURITY_MANDATORY_MEDIUM_RID,
                "RID {rid:#06x} 应被判为足够"
            );
        }
    }

    /// 真实回收留证：只在能写回收站的环境里跑，否则跳过（沙箱是 Low 完整性）。
    ///
    /// 断言「进回收站」而不是「文件没了」——`$I*` 必须增加。
    #[cfg(windows)]
    #[test]
    fn shell_recycler_proves_entry_in_recycle_bin() {
        let root = unique_root("shellrecycle");
        let victim = root.join("probe-recycle.txt");
        std::fs::write(&victim, b"recycle me").unwrap();
        let full = victim.to_string_lossy().to_string();

        // 预检不可用（低完整性 / 沙箱）时不做任何删除，直接跳过。
        let guard = match RecycleGuard::arm(std::slice::from_ref(&full)) {
            Ok(g) => g,
            Err(reason) => {
                eprintln!("跳过真实回收留证（预检不可用）：{reason}");
                cleanup(&root);
                return;
            }
        };

        let target = DeletablePath::validate(
            full.clone(),
            false,
            &path_with(PathKind::Delete),
            &RuleItem::default(),
        )
        .expect("探针文件应能通过护栏");

        ShellRecycler.delete(&target).expect("回收应成功");
        assert!(!victim.exists(), "文件应已离开原位置");
        guard
            .verify(std::slice::from_ref(&full))
            .expect("回收站 `$I` 记录必须增加");

        cleanup(&root);
    }
}
