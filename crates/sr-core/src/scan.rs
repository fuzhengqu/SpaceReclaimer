//! 只读扫描引擎 —— 把一条规则展开、枚举、测量为可清理条目。
//!
//! 本模块**只读**：`std::fs` 仅用 `read_dir` / `metadata` / `exists` 类调用，
//! 不做任何创建/写入/删除。删除路径在 `guard.rs` 由其构造闸门把关。
//!
//! 主要职责：
//!
//! - 路径展开：[`expand_root_path`] / [`expand_wildcards`] / [`substitute_user_tokens`] /
//!   [`enumerate_user_profiles`]（`%USERPROFILE%` 等多用户令牌）。
//! - 命中枚举：[`enumerate_matches`]（`SafeMatcher` 做通配 / 前后缀匹配）。
//! - 体积测量：[`Session::measure`]（会话级缓存，重叠目录只递归统计一次）。
//! - 单条规则入口：[`scan_rule`]。
//!
//! 红线：只清垃圾文件与无用缓存；绝不动用户数据 —— 宁可漏清，绝不错清。

use crate::guardrails;
use crate::rules::{RuleItem, RulePath};
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 目录体积测量缓存上限（会话级）。超过则不再写入，避免内存膨胀。
pub const MEASURE_CACHE_LIMIT: usize = 8192;

/// 扫描范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScanScope {
    /// 只扫当前用户。
    #[default]
    CurrentUser,
    /// 整机：多用户展开（`%USERPROFILE%` 等按每个用户目录替换）。
    Machine,
}

/// 一条被枚举命中的条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub full_path: String,
    pub is_directory: bool,
    pub size: u64,
}

/// 单条规则的扫描结果（只读投影）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleScanResult {
    pub rule_id: String,
    pub rule_name: String,
    /// 命中总字节数。
    pub found_bytes: u64,
    /// 命中总条目数。
    pub found_items: u32,
    /// 命中的条目明细（路径 + 大小），供清理阶段复用与 UI 展开。
    pub entries: Vec<Entry>,
}

/// 默认并发度下限。
pub const DOP_MIN: usize = 2;
/// 默认并发度上限（核数 `clamp(2, 16)`）。
pub const DOP_MAX: usize = 16;
/// 并发度环境变量覆盖上限（防误配过高）。
pub const DOP_HARD_CAP: usize = 64;

/// 计算扫描并发度。
///
/// 优先读环境变量 `SPACERECLAIMER_DOP`（显式正数且 ≤ [`DOP_HARD_CAP`] 才生效），
/// 否则取可用并行度 `clamp(cores, 2, 16)`。
pub fn degree_of_parallelism() -> usize {
    if let Ok(v) = std::env::var("SPACERECLAIMER_DOP")
        && let Ok(n) = v.trim().parse::<usize>()
        && (1..=DOP_HARD_CAP).contains(&n)
    {
        return n;
    }
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(DOP_MIN);
    cores.clamp(DOP_MIN, DOP_MAX)
}

/// 会话级状态：持有测量缓存。一次扫描/清理共用一个 `Session`。
#[derive(Debug, Default)]
pub struct Session {
    measure_cache: HashMap<String, u64>,
}

impl Session {
    /// 新建会话（空缓存）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 清空会话级测量缓存。
    pub fn begin(&mut self) {
        self.measure_cache.clear();
    }

    /// 递归测量目录体积（字节）；结果在会话内缓存，同一目录只算一次。
    ///
    /// 任何 IO 失败都吞掉（视为 0）——扫描必须健壮、不因个别
    /// 无权限目录中断整条规则。
    pub fn measure(&mut self, dir: &str) -> u64 {
        if let Some(&cached) = self.measure_cache.get(dir) {
            return cached;
        }
        let mut total: u64 = 0;
        let mut stack: Vec<PathBuf> = vec![PathBuf::from(dir)];
        while let Some(d) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                if meta.is_dir() {
                    stack.push(entry.path());
                } else {
                    total += meta.len();
                }
            }
        }
        if self.measure_cache.len() < MEASURE_CACHE_LIMIT {
            self.measure_cache.insert(dir.to_string(), total);
        }
        total
    }
}

/// 对单条规则执行扫描（只读）。
pub fn scan_rule(item: &RuleItem, session: &mut Session, scope: ScanScope) -> RuleScanResult {
    let mut result = RuleScanResult {
        rule_id: item.id.clone(),
        rule_name: item.name.clone(),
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
                let size = if entry.is_directory {
                    session.measure(&entry.full_path)
                } else {
                    entry.size
                };
                result.found_bytes += size;
                result.found_items += 1;
                result.entries.push(entry);
            });
        }
    }

    result
}

/// 展开根路径：环境变量 + 整机模式下多用户展开 + 通配。
pub fn expand_root_path(raw: &str, scope: ScanScope) -> Vec<String> {
    let trimmed = raw.replace('/', "\\");
    let trimmed = trimmed.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    // 整机模式：把 %USERPROFILE%/%LOCALAPPDATA%/%APPDATA% 展开到所有用户目录。
    if scope == ScanScope::Machine && contains_user_token(trimmed) {
        let mut list = Vec::new();
        for profile in enumerate_user_profiles() {
            let p = substitute_user_tokens(trimmed, &profile);
            list.extend(expand_wildcards(&p));
        }
        return list;
    }

    let expanded = crate::guardrails::expand_env(trimmed);
    expand_wildcards(&expanded)
}

/// 是否含 `%USERPROFILE%` / `%LOCALAPPDATA%` / `%APPDATA%`（大小写不敏感）。
pub fn contains_user_token(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("%userprofile%")
        || lower.contains("%localappdata%")
        || lower.contains("%appdata%")
}

/// 把用户令牌替换为指定 profile 目录。
pub fn substitute_user_tokens(s: &str, profile: &str) -> String {
    let local = Path::new(profile).join("AppData").join("Local");
    let roaming = Path::new(profile).join("AppData").join("Roaming");
    replace_ci(
        &replace_ci(
            &replace_ci(s, "%userprofile%", profile),
            "%localappdata%",
            &local.to_string_lossy(),
        ),
        "%appdata%",
        &roaming.to_string_lossy(),
    )
}

/// 大小写不敏感替换（把 haystack 与 needle 都转小写定位，再按原串切片替换）。
fn replace_ci(haystack: &str, needle: &str, with: &str) -> String {
    let lower_h = haystack.to_ascii_lowercase();
    let lower_n = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(haystack.len());
    let mut cursor = 0usize;
    while let Some(pos) = lower_h[cursor..].find(&lower_n) {
        let start = cursor + pos;
        out.push_str(&haystack[cursor..start]);
        out.push_str(with);
        cursor = start + needle.len();
    }
    out.push_str(&haystack[cursor..]);
    out
}

/// 当前用户 profile 起，再枚举 `%SystemDrive%\Users` 下的目录。
/// 排除 `Public` / `Default` / `All Users`。
pub fn enumerate_user_profiles() -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    if let Some(home) = current_user_profile() {
        list.push(home);
    }
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let users_root = Path::new(&drive).join("Users");
    if let Ok(entries) = std::fs::read_dir(&users_root) {
        for entry in entries.flatten() {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.eq_ignore_ascii_case("Public")
                || name.eq_ignore_ascii_case("Default")
                || name.eq_ignore_ascii_case("All Users")
            {
                continue;
            }
            let dir = entry.path().to_string_lossy().to_string();
            if !list.iter().any(|p| p.eq_ignore_ascii_case(&dir)) {
                list.push(dir);
            }
        }
    }
    list
}

/// 当前用户 profile 目录（`%USERPROFILE%`）。
fn current_user_profile() -> Option<String> {
    if let Ok(p) = std::env::var("USERPROFILE")
        && !p.trim().is_empty()
    {
        return Some(p);
    }
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let users = Path::new(&drive).join("Users");
    let user = std::env::var("USERNAME").ok()?;
    Some(users.join(user).to_string_lossy().to_string())
}

/// 一级目录通配展开：仅在路径含 `*` / `?` 时对 `父目录 \ 末段模式` 做
/// 一层 `read_dir` 过滤，避免无节制递归。不含通配直接原样返回。
pub fn expand_wildcards(path: &str) -> Vec<String> {
    if !path.contains('*') && !path.contains('?') {
        return vec![path.to_string()];
    }
    let p = Path::new(path);
    let dir = p.parent().map(|d| d.to_string_lossy().to_string());
    let pattern = p.file_name().map(|f| f.to_string_lossy().to_string());
    let (Some(dir), Some(pattern)) = (dir, pattern) else {
        return Vec::new();
    };
    if !safe_dir_exists(&dir) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if wildcard_match(&pattern, &name) {
            out.push(entry.path().to_string_lossy().to_string());
        }
    }
    out
}

/// 目录是否存在（吞掉异常）。
pub fn safe_dir_exists(path: &str) -> bool {
    std::fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false)
}

/// 枚举 `root` 下命中的条目（`Query` 为空时处理 `root` 自身）。
///
/// - `Query` 为空 → 等价 `["*"]`，且命中项为 `root` 本身；
/// - 含 `*`/`?` → 按 `Recursive` 递归或仅顶层枚举；
/// - 否则 → `root \ query` 存在才算命中。
///
/// **KeepNewest**：`path.keep_newest == true` 时，在命中条目中识别严格版本号目录
/// （`is_version_dir_name`），丢弃版本号最大的版本目录（当前在用版本）——
/// 仅当存在至少 2 个版本目录时才会真的有旧版本可清；只有一个版本目录时命中归零。
pub fn enumerate_matches(
    root: &str,
    path: &RulePath,
    matcher: &SafeMatcher,
    on_match: &mut dyn FnMut(Entry),
) {
    let queries: Vec<String> = if path.query.is_empty() {
        vec!["*".to_string()]
    } else {
        path.query.clone()
    };

    let mut entries: Vec<Entry> = Vec::new();
    for query in &queries {
        let has_wildcard = query.contains('*') || query.contains('?');

        if query == "*" && path.query.is_empty() {
            // 处理 root 自身。
            if !matcher.is_excluded(root, root) {
                let is_dir = safe_dir_exists(root);
                entries.push(Entry {
                    full_path: root.to_string(),
                    is_directory: is_dir,
                    size: if is_dir { 0 } else { file_size(root) },
                });
            }
            continue;
        }

        if has_wildcard {
            walk(root, path.recursive, &mut |full, is_dir| {
                if wildcard_match(query, &leaf(full)) && !matcher.is_excluded(full, root) {
                    entries.push(Entry {
                        full_path: full.to_string(),
                        is_directory: is_dir,
                        size: if is_dir { 0 } else { file_size(full) },
                    });
                }
            });
        } else {
            let candidate = Path::new(root).join(query);
            if candidate.exists() {
                let full = candidate.to_string_lossy().to_string();
                if !matcher.is_excluded(&full, root) {
                    let is_dir = candidate.is_dir();
                    let size = if is_dir { 0 } else { file_size(&full) };
                    entries.push(Entry {
                        full_path: full,
                        is_directory: is_dir,
                        size,
                    });
                }
            }
        }
    }

    for entry in drop_newest_version_dirs(entries, path.keep_newest) {
        on_match(entry);
    }
}

/// KeepNewest 过滤（扫描与清理共用同一语义）：
/// `keep_newest == true` 时丢掉版本号最大的版本目录（当前在用版本），保留其余条目。
pub fn drop_newest_version_dirs(entries: Vec<Entry>, keep_newest: bool) -> Vec<Entry> {
    if !keep_newest {
        return entries;
    }
    let max_key = entries
        .iter()
        .filter(|e| e.is_directory)
        .filter_map(|e| guardrails::version_key(&leaf(&e.full_path)))
        .max();
    let Some(max_key) = max_key else {
        return entries;
    };
    entries
        .into_iter()
        .filter(|e| {
            if !e.is_directory {
                return true;
            }
            match guardrails::version_key(&leaf(&e.full_path)) {
                Some(k) => k < max_key,
                None => true,
            }
        })
        .collect()
}

/// 递归/顶层遍历目录，回调每个子项（不含根自身）。
fn walk<F: FnMut(&str, bool)>(root: &str, recursive: bool, f: &mut F) {
    let mut stack: Vec<PathBuf> = vec![PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let full = entry.path().to_string_lossy().to_string();
            f(&full, is_dir);
            if recursive && is_dir {
                stack.push(entry.path());
            }
        }
    }
}

/// 取路径末段名（去结尾分隔符）。
fn leaf(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    match trimmed.rfind(['\\', '/']) {
        Some(i) => trimmed[i + 1..].to_string(),
        None => trimmed.to_string(),
    }
}

/// 文件大小（失败为 0）。
fn file_size(path: &str) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// 简易通配匹配：`*` 任意串、`?` 单字符（大小写不敏感）。
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pat: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let txt: Vec<char> = text.to_ascii_lowercase().chars().collect();
    wc(&pat, &txt)
}

fn wc(pat: &[char], txt: &[char]) -> bool {
    if pat.is_empty() {
        return txt.is_empty();
    }
    match pat[0] {
        '*' => wc(&pat[1..], txt) || (!txt.is_empty() && wc(pat, &txt[1..])),
        '?' => !txt.is_empty() && wc(&pat[1..], &txt[1..]),
        c => !txt.is_empty() && txt[0] == c && wc(&pat[1..], &txt[1..]),
    }
}

/// 预编译的排除匹配器（性能路径）：把 `Excluded` glob 一次性编译成
/// 大小写不敏感的正则，避免递归枚举时对每个条目反复编译。
pub struct SafeMatcher {
    regexes: Vec<Regex>,
}

impl SafeMatcher {
    /// 由排除 glob 列表构造。
    ///
    /// 每个 glob 编译为 `^…$` 正则：`*` → `.*`、`?` → `.`，大小写不敏感；
    /// 对 `Path.GetFileName(fullPath)` 与
    /// `Path.GetRelativePath(root, fullPath)` **任一命中即排除**。
    pub fn new(excluded: &[String]) -> Self {
        let regexes = excluded
            .iter()
            .filter_map(|g| {
                let escaped = regex::escape(g);
                let body = escaped.replace(r"\*", ".*").replace(r"\?", ".");
                let pattern = format!("^{body}$");
                Regex::new(&format!("(?i){pattern}")).ok()
            })
            .collect();
        Self { regexes }
    }

    /// 该条目是否应被排除。
    pub fn is_excluded(&self, full_path: &str, root: &str) -> bool {
        if self.regexes.is_empty() {
            return false;
        }
        let name = leaf(full_path);
        let rel = relative_path(root, full_path);
        self.regexes
            .iter()
            .any(|re| re.is_match(&name) || re.is_match(&rel))
    }
}

/// 相对路径（大小写语义按 Windows 平台，`..` 时不匹配则原样返回）。
fn relative_path(root: &str, full: &str) -> String {
    let root_p = Path::new(root);
    let full_p = Path::new(full);
    match full_p.strip_prefix(root_p) {
        Ok(rel) => rel.to_string_lossy().to_string(),
        Err(_) => full.to_string(),
    }
}

/// 扫描前的适用性判定 + 扫描。不适用的规则返回零命中占位结果（保留 id/name）。
///
/// 单独抽出来是因为顺序路径与并行路径都要用，且判据必须**只有一处**——
/// 避免两条路径对「不适用」给出不同结果。
fn scan_one(item: &RuleItem, session: &mut Session, scope: ScanScope) -> RuleScanResult {
    if crate::applicable::is_applicable(item) {
        scan_rule(item, session, scope)
    } else {
        RuleScanResult {
            rule_id: item.id.clone(),
            rule_name: item.name.clone(),
            ..Default::default()
        }
    }
}

/// 对一批规则**并发**执行只读扫描，返回与输入**同序**的结果。
///
/// 用 `dop` 个线程共同消费共享的规则索引（原子取号），每条规则用**独立的
/// `Session`**（线程私有测量缓存，避免跨线程共享可变状态）。任何单条规则内的
/// IO 失败都被吞掉，不影响其他规则，也不 panic。
///
/// **适用性过滤**：扫描前先过 [`crate::applicable::is_applicable`]，不适用的规则
/// 返回零命中占位结果（保留 `rule_id` / `rule_name`），从而保持输入顺序不被破坏。
///
/// 红线：只读枚举，无删除、无写入。
pub fn scan_batch_parallel(items: &[RuleItem], scope: ScanScope, dop: usize) -> Vec<RuleScanResult> {
    scan_batch_parallel_with_progress(items, scope, dop, |_| {})
}

/// 与 [`scan_batch_parallel`] 相同，另外在**每条规则完成时**回报累计完成条数。
///
/// `on_rule_done` 收到的是已完成条数（从 1 到 `items.len()`）。它在**工作线程**上
/// 被调用，因此必须轻量且线程安全：只做原子写之类的小动作，**不要**在里面读盘、
/// 加锁或阻塞 —— 它处在扫描热路径上。
///
/// 多线程下送达顺序**不保证**严格递增（先取到号未必先调用），接收方若要单调
/// 进度应自行取最大值（如 `AtomicUsize::fetch_max`）。50ms 节流由调用方
/// （UI）负责，本函数不做节流。
pub fn scan_batch_parallel_with_progress<F>(
    items: &[RuleItem],
    scope: ScanScope,
    dop: usize,
    on_rule_done: F,
) -> Vec<RuleScanResult>
where
    F: Fn(usize) + Sync,
{
    if items.is_empty() {
        return Vec::new();
    }
    let dop = dop.max(1).min(items.len());
    if dop == 1 {
        let mut session = Session::new();
        session.begin();
        let mut out = Vec::with_capacity(items.len());
        for (i, it) in items.iter().enumerate() {
            out.push(scan_one(it, &mut session, scope));
            on_rule_done(i + 1);
        }
        return out;
    }

    // 结果按输入顺序占位。工作线程用原子递增领取输入号（工作窃取式负载均衡，
    // 两个超慢规则不会把其他线程饿着），拿到结果后短暂加锁写回自己的槽位
    // ——每条规则只加锁一次，共 ~N 次锁竞争，开销可忽略。
    let slots: std::sync::Mutex<Vec<Option<RuleScanResult>>> =
        std::sync::Mutex::new({
            let mut v = Vec::with_capacity(items.len());
            v.resize_with(items.len(), || None);
            v
        });
    let next = std::sync::atomic::AtomicUsize::new(0);
    let completed = std::sync::atomic::AtomicUsize::new(0);

    std::thread::scope(|s| {
        for _ in 0..dop {
            let next_ref = &next;
            let slots_ref = &slots;
            let completed_ref = &completed;
            let on_done_ref = &on_rule_done;
            s.spawn(move || {
                let mut session = Session::new();
                session.begin();
                loop {
                    let i = next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    let r = scan_one(&items[i], &mut session, scope);
                    if let Ok(mut guard) = slots_ref.lock() {
                        guard[i] = Some(r);
                    }
                    let n = completed_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                    on_done_ref(n);
                }
            });
        }
    });

    let slots = slots.into_inner().unwrap_or_default();

    slots
        .into_iter()
        .map(|s| s.unwrap_or_default())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_match_basic() {
        assert!(wildcard_match("*.log", "app.log"));
        assert!(wildcard_match("*", "anything"));
        assert!(wildcard_match("ca?he", "cache"));
        assert!(wildcard_match("*.LOG", "app.log")); // 大小写不敏感
        assert!(!wildcard_match("*.log", "app.txt"));
        assert!(!wildcard_match("cache", "cache2"));
    }

    #[test]
    fn contains_user_token_ci() {
        assert!(contains_user_token(r"%USERPROFILE%\x"));
        assert!(contains_user_token(r"%userprofile%\x"));
        assert!(contains_user_token(r"%LOCALAPPDATA%\x"));
        assert!(!contains_user_token(r"%TEMP%\x"));
    }

    #[test]
    fn substitute_user_tokens_replaces_all() {
        let s = substitute_user_tokens(r"%USERPROFILE%\%LOCALAPPDATA%\%APPDATA%", r"C:\Users\me");
        assert_eq!(
            s,
            r"C:\Users\me\C:\Users\me\AppData\Local\C:\Users\me\AppData\Roaming"
        );
    }

    #[test]
    fn relative_path_strips_root() {
        assert_eq!(
            relative_path(r"C:\a\b", r"C:\a\b\c\d.txt"),
            r"c\d.txt"
        );
    }

    #[test]
    fn safe_matcher_matches_name_and_relative() {
        let m = SafeMatcher::new(&["*.tmp".to_string(), r"sub\keep.dat".to_string()]);
        assert!(m.is_excluded(r"C:\root\x.tmp", r"C:\root"));
        assert!(m.is_excluded(r"C:\root\sub\keep.dat", r"C:\root"));
        assert!(!m.is_excluded(r"C:\root\sub\other.dat", r"C:\root"));
    }

    #[test]
    fn empty_matcher_excludes_nothing() {
        let m = SafeMatcher::new(&[]);
        assert!(!m.is_excluded(r"C:\root\x", r"C:\root"));
    }

    #[test]
    fn scan_empty_paths_returns_zero() {
        let item = RuleItem {
            id: "t".into(),
            ..Default::default()
        };
        let mut session = Session::new();
        let r = scan_rule(&item, &mut session, ScanScope::CurrentUser);
        assert_eq!(r.found_bytes, 0);
        assert_eq!(r.found_items, 0);
    }

    #[test]
    fn dop_within_bounds() {
        let d = degree_of_parallelism();
        assert!((1..=DOP_HARD_CAP).contains(&d));
    }

    #[test]
    fn parallel_batch_preserves_order_and_shape() {
        let items: Vec<RuleItem> = (0..8)
            .map(|i| RuleItem {
                id: format!("r{i}"),
                name: format!("n{i}"),
                ..Default::default()
            })
            .collect();
        let out = scan_batch_parallel(&items, ScanScope::CurrentUser, 4);
        assert_eq!(out.len(), items.len());
        for (i, r) in out.iter().enumerate() {
            assert_eq!(r.rule_id, format!("r{i}"), "结果顺序应与输入一致");
            assert_eq!(r.found_bytes, 0, "无路径规则应 0 命中");
        }
    }

    #[test]
    fn parallel_batch_single_worker_ok() {
        let items: Vec<RuleItem> = vec![RuleItem {
            id: "only".into(),
            ..Default::default()
        }];
        let out = scan_batch_parallel(&items, ScanScope::CurrentUser, 1);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rule_id, "only");
    }

    #[test]
    fn parallel_batch_empty_ok() {
        let out = scan_batch_parallel(&[], ScanScope::CurrentUser, 4);
        assert!(out.is_empty());
    }

    #[test]
    fn progress_callback_fires_once_per_rule_and_reaches_total() {
        // 每条规则都指向一个必然存在的绝对目录（非递归、命中很少），
        // 这样回调次数只取决于规则条数，与磁盘内容无关。
        let items: Vec<RuleItem> = (0..8)
            .map(|i| RuleItem {
                id: format!("p{i}"),
                paths: vec![RulePath {
                    root_path: r"C:\Windows".to_string(),
                    query: vec!["*.dialog.log".to_string()],
                    recursive: false,
                    ..Default::default()
                }],
                ..Default::default()
            })
            .collect();

        for dop in [1usize, 3] {
            let seen = std::sync::Mutex::new(Vec::new());
            let out = scan_batch_parallel_with_progress(&items, ScanScope::CurrentUser, dop, |n| {
                seen.lock().unwrap().push(n);
            });
            assert_eq!(out.len(), items.len(), "dop={dop}: 结果条数应等于规则条数");
            let mut v = seen.into_inner().unwrap();
            v.sort_unstable();
            assert_eq!(
                v,
                (1..=items.len()).collect::<Vec<_>>(),
                "dop={dop}: 每条规则完成时应恰好回报一次，且累计值覆盖 1..=N"
            );
        }
    }

    #[test]
    fn inapplicable_rule_yields_zero_hit_but_keeps_slot() {
        use crate::rules::model::RuleApplicable;

        // 中间一条「文件不存在」→ 整条不适用；两侧正常规则应照常扫描。
        let items = vec![
            RuleItem {
                id: "a".into(),
                name: "A".into(),
                ..Default::default()
            },
            RuleItem {
                id: "b".into(),
                name: "B".into(),
                applicable: Some(RuleApplicable {
                    file_exist: vec![r"%SystemRoot%\no-such-file-for-applicable-test.xyz".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
            RuleItem {
                id: "c".into(),
                name: "C".into(),
                ..Default::default()
            },
        ];

        for dop in [1, 3] {
            let out = scan_batch_parallel(&items, ScanScope::CurrentUser, dop);
            assert_eq!(out.len(), 3, "dop={dop}: 不适用规则也必须占位，不得缩短结果");
            assert_eq!(out[0].rule_id, "a");
            assert_eq!(out[1].rule_id, "b", "dop={dop}: 顺序应保持");
            assert_eq!(out[1].rule_name, "B");
            assert_eq!(out[2].rule_id, "c");
            assert_eq!(out[1].found_items, 0, "dop={dop}: 不适用规则应 0 命中");
            assert_eq!(out[1].found_bytes, 0);
        }
    }

    // ---- KeepNewest：绝不误删当前在用版本目录 ----

    fn keep_sandbox(tag: &str) -> std::path::PathBuf {
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target")
            .join("sr-scan-tests")
            .join(format!("sr-scan-{tag}-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("创建测试目录");
        dir
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "测试收尾：清理测试自己创建的临时目录，不涉及生产清理路径"
    )]
    fn keep_cleanup(dir: &std::path::Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    fn keep_newest_path(root: &std::path::Path, query: &str) -> RulePath {
        RulePath {
            kind: crate::rules::model::PathKind::Delete,
            root_path: root.to_string_lossy().to_string(),
            query: vec![query.to_string()],
            recursive: false,
            cache_only: false,
            keep_newest: true,
            excluded: vec![],
        }
    }

    fn collect_matches(root: &std::path::Path, path: &RulePath) -> Vec<String> {
        let matcher = SafeMatcher::new(&path.excluded);
        let mut out = Vec::new();
        let root_str = root.to_string_lossy().to_string();
        enumerate_matches(&root_str, path, &matcher, &mut |e| {
            out.push(e.full_path);
        });
        out
    }

    #[test]
    fn keep_newest_single_version_dir_hits_nothing() {
        let root = keep_sandbox("single");
        std::fs::create_dir_all(root.join("159.0.8154.59")).unwrap();
        std::fs::create_dir_all(root.join("SetupMetrics")).unwrap();
        let hits = collect_matches(&root, &keep_newest_path(&root, "*.*.*.*"));
        assert!(
            hits.is_empty(),
            "仅存在一个版本目录时不得命中任何条目: {hits:?}"
        );
        keep_cleanup(&root);
    }

    #[test]
    fn keep_newest_two_versions_only_old_one_hits() {
        let root = keep_sandbox("two");
        std::fs::create_dir_all(root.join("158.0.8000.10")).unwrap();
        std::fs::create_dir_all(root.join("159.0.8154.59")).unwrap();
        let hits = collect_matches(&root, &keep_newest_path(&root, "*.*.*.*"));
        assert_eq!(hits.len(), 1, "只应命中旧版本目录: {hits:?}");
        assert!(hits[0].ends_with("158.0.8000.10"));
        keep_cleanup(&root);
    }

    #[test]
    fn keep_newest_compares_numerically_not_lexically() {
        let root = keep_sandbox("numeric");
        std::fs::create_dir_all(root.join("9.0.0.0")).unwrap();
        std::fs::create_dir_all(root.join("10.0.0.0")).unwrap();
        let hits = collect_matches(&root, &keep_newest_path(&root, "*.*.*.*"));
        assert_eq!(hits.len(), 1, "应保留 10.x 而非 9.x: {hits:?}");
        assert!(hits[0].ends_with("9.0.0.0"));
        keep_cleanup(&root);
    }

    #[test]
    fn keep_newest_leaves_non_version_entries_untouched() {
        let root = keep_sandbox("nonver");
        std::fs::create_dir_all(root.join("159.0.8154.59")).unwrap();
        std::fs::create_dir_all(root.join("158.0.8000.10")).unwrap();
        std::fs::create_dir_all(root.join("SetupMetrics")).unwrap();
        std::fs::write(root.join("chrome.exe"), b"x").unwrap();

        // 版本通配只命中版本号目录，且只命中旧的。
        let strict = collect_matches(&root, &keep_newest_path(&root, "*.*.*.*"));
        assert_eq!(strict.len(), 1);
        assert!(strict[0].ends_with("158.0.8000.10"));

        // 全量通配时，非版本号条目不受 KeepNewest 影响，最新版本仍被保留。
        let all = collect_matches(&root, &keep_newest_path(&root, "*"));
        assert!(all.iter().any(|h| h.ends_with("SetupMetrics")));
        assert!(all.iter().any(|h| h.ends_with("chrome.exe")));
        assert!(all.iter().any(|h| h.ends_with("158.0.8000.10")));
        assert!(!all.iter().any(|h| h.ends_with("159.0.8154.59")));
        keep_cleanup(&root);
    }
}
