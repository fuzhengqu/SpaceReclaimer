//! 规则适用性判据 —— `CleanOrchestrator.IsApplicable` 的 1:1 搬迁。
//!
//! 旧版（`CleanOrchestrator.cs` 103–131）在扫描与清理两个入口都先调 `IsApplicable`，
//! 不适用就整条跳过并记为 0 命中。本模块复刻同一套判据：
//!
//! | 条件 | 语义 |
//! |------|------|
//! | `Applicable == None` | 恒适用 |
//! | `MinOsVersion` | 当前 OS 版本 < 要求 → 不适用 |
//! | `MaxOsVersion` | 当前 OS 版本 ≥ 上限 → 不适用 |
//! | `FileExist` | 展开 `%VAR%` 后**文件与目录都不存在** → 不适用 |
//! | `ResidueFor` | 对应应用**仍已安装** → 整条不适用（在用，别清） |
//!
//! **刻意不判定**的字段（与旧版一致，避免自行加严或放宽语义）：
//! `RegExist`、`PerUserOnly`、`MachineOnly` —— 旧版 `IsApplicable` 不消费它们。
//!
//! 红线：本模块只做**只读**探测（注册表 / `fs::metadata`），不写、不删。

use crate::guard::residue_guard;
use crate::guardrails::expand_env;
use crate::rules::model::RuleItem;

/// 一条规则在当前环境是否适用。
pub fn is_applicable(item: &RuleItem) -> bool {
    let Some(a) = item.applicable.as_ref() else {
        return true; // 无条件 → 恒适用。
    };

    let current = current_os_version();
    if let Some(min) = a.min_os_version.as_deref()
        && compare_os(current, min) < 0
    {
        return false;
    }
    if let Some(max) = a.max_os_version.as_deref()
        && compare_os(current, max) >= 0
    {
        return false;
    }

    for f in &a.file_exist {
        let expanded = expand_env(f);
        if !std::path::Path::new(&expanded).exists() {
            return false; // `Path::exists()` 同时覆盖文件与目录，等价于 File.Exists || Directory.Exists
        }
    }

    // 卸载残留：应用仍已安装 = 正在使用，整条跳过。
    // （逐目录的「久未写入 + 缓存语义子目录」二次判据在 clean/scan 的残留护栏里。）
    if let Some(app) = a.residue_for.as_deref()
        && !app.trim().is_empty()
        && residue_guard::is_app_installed(app)
    {
        return false;
    }

    true
}

/// 三段式版本号（缺省位按 0 补齐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OsVersion {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
}

impl OsVersion {
    pub const fn new(major: u32, minor: u32, build: u32) -> Self {
        Self {
            major,
            minor,
            build,
        }
    }
}

/// 比较当前系统版本与规则要求的版本（`-1 / 0 / 1`）。
///
/// **解析失败返回 0**（视为相等），与旧版 `Version.TryParse` 失败即 `return 0` 一致
/// ——即「看不懂的要求不拦路」，宁可漏判也不误封规则。
pub fn compare_os(current: OsVersion, required: &str) -> i32 {
    match parse_version(required) {
        Some(req) => match current.cmp(&req) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        },
        None => 0,
    }
}

/// 解析 `"10.0.22631"` 这类点分版本号；任一段非数字即整体失败。
///
/// 只取前 3 段（多余段忽略，与 `System.Version` 的常见用法一致）。
pub fn parse_version(s: &str) -> Option<OsVersion> {
    let mut parts = [0u32; 3];
    let mut count = 0usize;
    for seg in s.trim().split('.') {
        if count == 3 {
            break;
        }
        let seg = seg.trim();
        if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts[count] = seg.parse().ok()?;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    Some(OsVersion::new(parts[0], parts[1], parts[2]))
}

/// 当前 Windows 版本。
///
/// 取注册表 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion`：
/// `CurrentMajorVersionNumber` / `CurrentMinorVersionNumber`（DWORD）+ `CurrentBuildNumber`（字符串）。
/// 旧系统（Win7 之前无 Major/Minor DWORD）回落到 `CurrentVersion` 字符串（如 `6.1`）。
/// 全部失败时返回 `0.0.0` —— 后果是所有带 `MinOsVersion` 的规则被判定为「不适用」（保守，宁可漏清）。
fn current_os_version() -> OsVersion {
    static CACHED: std::sync::OnceLock<OsVersion> = std::sync::OnceLock::new();
    *CACHED.get_or_init(|| {
        #[cfg(windows)]
        {
            if let Some(v) = read_current_version_from_registry() {
                return v;
            }
        }
        OsVersion::new(0, 0, 0)
    })
}

#[cfg(windows)]
fn read_current_version_from_registry() -> Option<OsVersion> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()?;

    let major: Result<u32, _> = key.get_value("CurrentMajorVersionNumber");
    let minor: Result<u32, _> = key.get_value("CurrentMinorVersionNumber");
    let build: Result<String, _> = key.get_value("CurrentBuildNumber");

    if let (Ok(major), Ok(minor)) = (major, minor) {
        let build = build
            .ok()
            .and_then(|b| b.trim().parse::<u32>().ok())
            .unwrap_or(0);
        return Some(OsVersion::new(major, minor, build));
    }

    // 旧系统：`CurrentVersion` = "6.1" 这类，build 单独取。
    let legacy: Result<String, _> = key.get_value("CurrentVersion");
    let base = parse_version(&legacy.ok()?)?;
    let build = build
        .ok()
        .and_then(|b| b.trim().parse::<u32>().ok())
        .unwrap_or(base.build);
    Some(OsVersion::new(base.major, base.minor, build))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;
    use crate::rules::model::{RuleApplicable, RuleItem};

    fn item(app: Option<RuleApplicable>) -> RuleItem {
        RuleItem {
            id: "t".into(),
            name: "t".into(),
            level: Level::L1,
            applicable: app,
            ..Default::default()
        }
    }

    #[test]
    fn no_applicable_block_is_always_applicable() {
        assert!(is_applicable(&item(None)));
    }

    #[test]
    fn empty_applicable_block_is_applicable() {
        assert!(is_applicable(&item(Some(RuleApplicable::default()))));
    }

    #[test]
    fn parse_version_handles_common_shapes() {
        assert_eq!(parse_version("10.0.22631"), Some(OsVersion::new(10, 0, 22631)));
        assert_eq!(parse_version("10.0"), Some(OsVersion::new(10, 0, 0)));
        assert_eq!(parse_version(" 6.1 "), Some(OsVersion::new(6, 1, 0)));
        assert_eq!(parse_version("10.0.1.2"), Some(OsVersion::new(10, 0, 1)));
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("10.0.beta"), None);
        assert_eq!(parse_version("abc"), None);
    }

    #[test]
    fn compare_os_orders_three_segments() {
        let cur = OsVersion::new(10, 0, 22631);
        assert_eq!(compare_os(cur, "10.0.0"), 1);
        assert_eq!(compare_os(cur, "10.0.22631"), 0);
        assert_eq!(compare_os(cur, "10.0.30000"), -1);
        assert_eq!(compare_os(cur, "6.1"), 1);
        // 解析失败 → 0（视为相等，不拦路）。
        assert_eq!(compare_os(cur, "not-a-version"), 0);
        assert_eq!(compare_os(cur, ""), 0);
    }

    #[test]
    fn min_os_version_below_current_rejects() {
        let mut it = item(Some(RuleApplicable {
            min_os_version: Some("99.0.0".into()),
            ..Default::default()
        }));
        // 本机会被判定为不适用（99 > 当前任何版本）。
        assert!(!is_applicable(&it));

        it.applicable = Some(RuleApplicable {
            min_os_version: Some("1.0.0".into()),
            ..Default::default()
        });
        assert!(is_applicable(&it));
    }

    #[test]
    fn max_os_version_at_or_above_rejects() {
        let mut it = item(Some(RuleApplicable {
            max_os_version: Some("1.0.0".into()),
            ..Default::default()
        }));
        assert!(!is_applicable(&it));

        it.applicable = Some(RuleApplicable {
            max_os_version: Some("99.0.0".into()),
            ..Default::default()
        });
        assert!(is_applicable(&it));
    }

    #[test]
    fn file_exist_missing_path_rejects() {
        let it = item(Some(RuleApplicable {
            file_exist: vec![r"%SystemRoot%\System32\definitely-no-such-file-xyz.dll".into()],
            ..Default::default()
        }));
        assert!(!is_applicable(&it), "不存在的路径应判定为不适用");
    }

    #[test]
    fn file_exist_directory_counts_as_existing() {
        // 目录也存在 → 适用（`File.Exists || Directory.Exists` 语义）。
        let it = item(Some(RuleApplicable {
            file_exist: vec![r"%SystemRoot%".into()],
            ..Default::default()
        }));
        assert!(is_applicable(&it), "系统目录存在，应判定为适用");
    }

    #[test]
    fn residue_for_unregistered_app_is_installed_so_rejected() {
        // 未登记应用 → `is_app_installed` 保守返回 true → 规则不适用。
        let it = item(Some(RuleApplicable {
            residue_for: Some("NoSuchAppRegistered".into()),
            ..Default::default()
        }));
        assert!(!is_applicable(&it));
    }

    #[test]
    fn reg_exist_and_scope_flags_are_not_judged() {
        // 与旧版一致：`RegExist` / `PerUserOnly` / `MachineOnly` 不参与适用性判定。
        let it = item(Some(RuleApplicable {
            reg_exist: vec![r"HKLM\SOFTWARE\Definitely\NoSuchKey".into()],
            per_user_only: Some(true),
            machine_only: Some(true),
            ..Default::default()
        }));
        assert!(is_applicable(&it));
    }
}
