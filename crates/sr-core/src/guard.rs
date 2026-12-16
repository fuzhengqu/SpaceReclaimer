//! 三方护栏判定 + `DeletablePath` 构造闸门。
//!
//! 护栏判定把「已通过校验」编码进类型 —— [`DeletablePath`] 只能由
//! [`DeletablePath::validate`] 构造，删除 API 只接受它。这样「绕过护栏直接删」在
//! 编译期就不可能写出来，而不是靠运行时兜底。
//!
//! 红线：只清垃圾文件与无用缓存；绝不动用户数据 —— 宁可漏清，绝不错清。

use crate::guardrails;
use crate::rules::{PathKind, RuleItem, RulePath};

/// 一条**已通过护栏判定**、允许删除的路径。
///
/// 不变量：`DeletablePath` 只可能由 [`DeletablePath::validate`] 返回 `Ok` 得到。
/// 生产代码中删除目录/文件的 API 一律接收 `&DeletablePath`，因此「未经校验的裸路径
/// 直接删除」在类型层面被禁止。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletablePath {
    full_path: String,
    is_directory: bool,
    kind: PathKind,
}

impl DeletablePath {
    /// 校验并构造：命中任一护栏即返回 `Err(跳过原因)`。
    ///
    /// `full_path` 必须是**已展开的绝对路径**；`is_directory` 由调用方枚举时确定。
    /// 这是 [`DeletablePath`] 的唯一构造入口。
    pub fn validate(
        full_path: String,
        is_directory: bool,
        path: &RulePath,
        item: &RuleItem,
    ) -> Result<Self, String> {
        if let Some(reason) = guard_reason(&full_path, is_directory, path, item) {
            return Err(reason);
        }
        Ok(DeletablePath {
            full_path,
            is_directory,
            kind: path.kind,
        })
    }

    /// 绝对路径。
    pub fn full_path(&self) -> &str {
        &self.full_path
    }

    /// 是否为目录。
    pub fn is_directory(&self) -> bool {
        self.is_directory
    }

    /// 规则声明的路径动作（Delete / EmptyDirectory / TruncateFile）。
    pub fn kind(&self) -> PathKind {
        self.kind
    }
}

/// 抽取末段名（去掉结尾分隔符后的文件名）。
fn leaf_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['\\', '/']);
    match trimmed.rfind(['\\', '/']) {
        Some(i) => &trimmed[i + 1..],
        None => trimmed,
    }
}

/// 抽取父目录名（末段的上一段）。
fn parent_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['\\', '/']);
    match trimmed.rfind(['\\', '/']) {
        Some(i) => leaf_name(&trimmed[..i]),
        None => "",
    }
}

/// 护栏判定：返回 `Some(原因)` 表示必须跳过。
///
/// 判定顺序**本身即语义，勿调整**：
///
/// - 0 卸载残留：`Applicable.ResidueFor` 非空 → 三判据（已知应用 + 未安装 + 久未写入 + 缓存语义名）；
/// - 1 受保护系统根 → 拒（须走官方 API）；
/// - 1.5 安装源：目录项命中「安装源」语义名且父目录也是安装源 → 拒（避免半卸载态）；
/// - 2 缓存限制：目录 + `CacheOnly` 且末段不在缓存白名单 → 拒；
/// - 3 禁清目录名：目录命中 → 拒；
/// - 4 禁清文件名：文件命中 → 拒。
pub fn guard_reason(
    full_path: &str,
    is_directory: bool,
    path: &RulePath,
    item: &RuleItem,
) -> Option<String> {
    let name = leaf_name(full_path);

    // 0) 卸载残留护栏（纵深防御）。
    if let Some(app) = item
        .applicable
        .as_ref()
        .and_then(|a| a.residue_for.as_deref())
        .filter(|s| !s.trim().is_empty())
        && let Err(residue_reason) = residue_guard::can_clean_residue(app, full_path)
    {
        return Some(format!("卸载残留保护:{residue_reason}"));
    }

    // 1) 受保护系统根 —— 绝不在此引擎删除。
    if guardrails::is_protected_system_path(full_path) {
        return Some("受保护系统路径,须走官方 API".to_string());
    }

    // 1.5) 安装源保护：只在「待删目录 == 安装源根」时允许，父目录也是安装源则拒绝。
    if is_directory && guardrails::is_uninstall_source_name(name) {
        let parent = parent_name(full_path);
        if guardrails::is_uninstall_source_name(parent) {
            return Some("安装源保护:禁止在安装源内部截断删除(会留下半卸载态)".to_string());
        }
    }

    if is_directory {
        // 2.5) KeepNewest 版本目录保护：只允许删除存在更高版本兄弟目录的旧版本目录，
        // 当前在用（版本号最大）的版本目录一律拒绝。
        if path.keep_newest
            && guardrails::is_version_dir_name(name)
            && !guardrails::has_newer_sibling_version_dir(full_path)
        {
            return Some("KeepNewest 保护:当前在用版本目录,拒绝删除".to_string());
        }
        // 2) 缓存语义目录限制。
        if path.cache_only && !guardrails::is_cache_directory_name(name) {
            return Some("CacheOnly 规则:目录名不在缓存白名单内".to_string());
        }
        // 3) 禁清目录名。
        if guardrails::is_forbidden_directory(name) {
            return Some("目录名命中禁清模式(用户数据/数据库/附件)".to_string());
        }
    } else {
        // 4) 禁清文件模式。
        if guardrails::is_forbidden_file(name) {
            return Some("文件名命中禁清模式(凭据/数据库/配置/密钥)".to_string());
        }
    }

    None
}

/// 卸载残留判据（`AppResidueCatalog` 的三段判定 + 缓存语义名检查）。
///
/// 单独放在子模块里，方便把「注册表 / Appx / 安装目录」这类平台相关探测隔离，
/// 也让纯逻辑（`IsResidueDirName` 等）可脱离磁盘单测。
pub mod residue_guard {
    use crate::residue;
    use std::path::Path;

    /// 「久未写入」判定窗口（天）。
    pub const STALE_DAYS: i64 = 90;

    /// 允许清理的残留子目录名（末段白名单，大小写不敏感）。
    const RESIDUE_DIR_NAMES: &[&str] = &[
        "cache", "caches", "code cache", "gpucache", "crashpad", "crashdumps", "logs", "log",
        "temp", "tmp", "updater", "update cache", "old", "backup", "cacheddata", "cache_data",
        "shadercache", "blob_storage", "service worker",
    ];

    /// 末段是否为允许清理的缓存语义目录名。
    pub fn is_residue_dir_name(name: &str) -> bool {
        let trimmed = name.trim();
        !trimmed.is_empty() && RESIDUE_DIR_NAMES.iter().any(|n| n.eq_ignore_ascii_case(trimmed))
    }

    /// 综合判定：目录是否可清理。`Err(原因)` 表示不可清理。
    pub fn can_clean_residue(app_name: &str, directory: &str) -> Result<(), String> {
        if !residue::is_known(app_name) {
            return Err("未登记的应用,不判定为残留".to_string());
        }

        let leaf = Path::new(directory.trim_end_matches(['\\', '/']))
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if !is_residue_dir_name(leaf) {
            return Err("目录名非缓存语义(仅允许 cache/log 等子目录)".to_string());
        }

        if is_app_installed(app_name) {
            return Err("应用仍处于已安装状态,跳过(可能正在使用)".to_string());
        }

        if !is_stale(directory) {
            return Err(format!("目录最近 {STALE_DAYS} 天内有写入,视为在用,跳过"));
        }

        Ok(())
    }

    /// 该应用当前是否「已安装」（注册表卸载项 + Appx + 常见安装目录；任一路命中即已安装）。
    ///
    /// 非 Windows 宿主上，注册表 / Appx 探测不可用，只有「常见安装目录」可查；
    /// 判定自然偏向「已安装」（保守，宁可漏清）。未登记应用一律保守判定为已安装。
    pub fn is_app_installed(app_name: &str) -> bool {
        let keys = residue::keys_for(app_name);
        if keys.is_empty() {
            return true; // 未登记 → 保守判定为「已安装」，不予清理。
        }
        registry_has_uninstall(keys) || appx_has_package(keys) || install_dir_exists(keys)
    }

    /// 目录最近是否「久未写入」（`STALE_DAYS` 天内无写入 → true）。
    pub fn is_stale(directory: &str) -> bool {
        let Ok(meta) = std::fs::metadata(directory) else {
            return true; // 目录不存在 → 视为陈旧。
        };
        let cutoff = std::time::SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(STALE_DAYS as u64 * 86_400));
        let Some(cutoff) = cutoff else {
            return false;
        };
        let dir_last = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        if dir_last < cutoff {
            return true;
        }
        // 先看目录自身，再看一级子项（避免「父目录刚被创建」的假新鲜）。
        let Ok(entries) = std::fs::read_dir(directory) else {
            return false;
        };
        for entry in entries.flatten() {
            let Ok(m) = entry.metadata() else {
                continue;
            };
            let t = m.modified().unwrap_or(std::time::UNIX_EPOCH);
            if t >= cutoff {
                return false;
            }
        }
        true
    }

    // ---------- 平台探测（非 Windows 一律返回 false） ----------

    #[cfg(windows)]
    fn registry_has_uninstall(keys: &[&str]) -> bool {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

        const ROOTS: &[&str] = &[
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ];
        let hives = [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER];
        for hive in hives {
            let base = RegKey::predef(hive);
            for root in ROOTS {
                let Ok(uninstall) = base.open_subkey(root) else {
                    continue;
                };
                for sub_name in uninstall.enum_keys().flatten() {
                    let Ok(sub) = uninstall.open_subkey(&sub_name) else {
                        continue;
                    };
                    let display: Result<String, _> = sub.get_value("DisplayName");
                    if let Ok(display) = display
                        && keys_match(&display, keys)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    #[cfg(not(windows))]
    fn registry_has_uninstall(_keys: &[&str]) -> bool {
        false
    }

    fn appx_has_package(keys: &[&str]) -> bool {
        let mut roots: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(pf) = std::env::var("ProgramFiles") {
            roots.push(Path::new(&pf).join("WindowsApps"));
        }
        if let Ok(lad) = std::env::var("LOCALAPPDATA") {
            roots.push(Path::new(&lad).join("Packages"));
        }
        for root in roots {
            let Ok(entries) = std::fs::read_dir(&root) else {
                continue;
            };
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && keys_match(name, keys)
                {
                    return true;
                }
            }
        }
        false
    }

    fn install_dir_exists(keys: &[&str]) -> bool {
        let mut roots: Vec<std::path::PathBuf> = Vec::new();
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Ok(v) = std::env::var(var) {
                roots.push(std::path::PathBuf::from(&v));
            }
            if let Ok(v) = std::env::var("LOCALAPPDATA") {
                roots.push(Path::new(&v).join("Programs"));
            }
        }
        for root in roots {
            let Ok(entries) = std::fs::read_dir(&root) else {
                continue;
            };
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && keys_match(name, keys)
                {
                    return true;
                }
            }
        }
        false
    }

    fn keys_match(display: &str, keys: &[&str]) -> bool {
        let lower = display.to_ascii_lowercase();
        keys.iter()
            .any(|k| lower.contains(&k.to_ascii_lowercase()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{PathKind, RuleApplicable};

    fn path_with(kind: PathKind, cache_only: bool) -> RulePath {
        RulePath {
            kind,
            root_path: String::new(),
            query: Vec::new(),
            excluded: Vec::new(),
            recursive: true,
            cache_only,
            keep_newest: false,
        }
    }

    fn item() -> RuleItem {
        RuleItem::default()
    }

    #[test]
    fn protected_system_path_is_guarded() {
        let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let p = format!(r"{sysroot}\WinSxS\Temp\x");
        assert!(guard_reason(&p, true, &path_with(PathKind::Delete, false), &item()).is_some());
    }

    #[test]
    fn forbidden_file_is_guarded() {
        let r = guard_reason(
            r"C:\tmp\Cookies",
            false,
            &path_with(PathKind::Delete, false),
            &item(),
        );
        assert!(r.is_some());
    }

    #[test]
    fn forbidden_dir_is_guarded() {
        let r = guard_reason(
            r"C:\tmp\sessions",
            true,
            &path_with(PathKind::Delete, false),
            &item(),
        );
        assert!(r.is_some());
    }

    #[test]
    fn cache_only_rejects_non_cache_dir() {
        let r = guard_reason(
            r"C:\tmp\Documents",
            true,
            &path_with(PathKind::Delete, true),
            &item(),
        );
        assert!(r.is_some());
        // 缓存名放行。
        assert!(
            guard_reason(
                r"C:\tmp\Cache",
                true,
                &path_with(PathKind::Delete, true),
                &item()
            )
            .is_none()
        );
    }

    #[test]
    fn deletable_path_gate() {
        // 干净路径可通过。
        let ok = DeletablePath::validate(
            r"C:\Users\me\AppData\Local\SomeApp\Cache".to_string(),
            true,
            &path_with(PathKind::Delete, true),
            &item(),
        );
        assert!(ok.is_ok());
        // 禁清文件被挡。
        let bad = DeletablePath::validate(
            r"C:\tmp\Login Data".to_string(),
            false,
            &path_with(PathKind::Delete, false),
            &item(),
        );
        assert!(bad.is_err());
    }

    #[test]
    fn uninstall_source_parent_rejected() {
        // 安装源根自身允许：父目录不是安装源（用非受保护根隔离 1.5 规则）。
        assert!(
            guard_reason(
                r"D:\Toolchain\MSOCache",
                true,
                &path_with(PathKind::Delete, false),
                &item()
            )
            .is_none()
        );
        // 安装源内部被拒：待删目录与父目录同为安装源语义。
        let reason = guard_reason(
            r"D:\MSOCache\SetupCache",
            true,
            &path_with(PathKind::Delete, false),
            &item(),
        );
        assert!(reason.unwrap().contains("安装源保护"));
        // 受保护系统根：无论是否安装源语义，一律先被规则 1 拦下。
        assert!(
            guard_reason(
                r"C:\ProgramData\Package Cache",
                true,
                &path_with(PathKind::Delete, false),
                &item()
            )
            .unwrap()
            .contains("受保护系统路径")
        );
    }

    #[test]
    fn residue_dir_name_whitelist() {
        use residue_guard::is_residue_dir_name;
        assert!(is_residue_dir_name("Cache"));
        assert!(is_residue_dir_name("GPUCache"));
        assert!(is_residue_dir_name("logs"));
        assert!(!is_residue_dir_name("Data"));
        assert!(!is_residue_dir_name(""));
    }

    #[test]
    fn residue_unknown_app_rejected() {
        let it = RuleItem {
            applicable: Some(RuleApplicable {
                residue_for: Some("不存在应用XYZ".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let r = guard_reason(r"C:\tmp\Cache", true, &path_with(PathKind::Delete, false), &it);
        assert!(r.unwrap().contains("卸载残留保护"));
    }

    #[test]
    fn keep_newest_guard_rejects_current_version_dir() {
        let mut p = path_with(PathKind::Delete, false);
        p.keep_newest = true;
        // 无兄弟版本目录可证明它更旧 → 拒绝（宁可漏清）。
        let r = guard_reason(r"C:\tmp\Chrome\Application\159.0.8154.59", true, &p, &item());
        assert!(r.unwrap().contains("KeepNewest 保护"));
        // 非版本号目录不受该护栏影响。
        assert!(
            guard_reason(r"D:\Toolchain\MSOCache", true, &p, &item()).is_none()
        );
    }

    #[test]
    fn keep_newest_guard_allows_old_version_dir_only() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target")
            .join("sr-guard-tests")
            .join(format!("sr-guard-keep-{}", std::process::id()));
        let old = base.join("158.0.8000.10");
        let new = base.join("159.0.8154.59");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();

        let mut p = path_with(PathKind::Delete, false);
        p.keep_newest = true;
        let old_s = old.to_string_lossy().to_string();
        let new_s = new.to_string_lossy().to_string();
        assert!(
            guard_reason(&old_s, true, &p, &item()).is_none(),
            "存在更高版本兄弟目录的旧版本应允许清理"
        );
        assert!(
            guard_reason(&new_s, true, &p, &item())
                .unwrap()
                .contains("KeepNewest 保护"),
            "最高版本目录必须被护栏拒绝"
        );

        #[allow(clippy::disallowed_methods, reason = "测试收尾：清理测试自己创建的临时目录，不涉及生产清理路径")]
        let _ = std::fs::remove_dir_all(&base);
    }
}
