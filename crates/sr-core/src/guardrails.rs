//! 护栏 —— 三层护栏之二：缓存语义白名单 + 禁清模式。
//!
//! 编译内置、只读，规则无法绕过。
//! 红线：只清垃圾文件与无用缓存；绝不动用户数据 —— 宁可漏清，绝不错清。
//!
//! 本模块是 `src/Rules/Guardrails.cs` 的 1:1 搬迁，语义（含大小写不敏感、路径前缀判定）
//! 必须与旧版逐条对齐。

use regex::Regex;
use std::sync::OnceLock;

/// 环境变量展开（`%VAR%`）—— 护栏判定前必须先把路径展开为绝对路径。
///
/// 只处理 `%NAME%` 形式；未定义的变量按 Windows 约定**原样保留**（`ExpandEnvironmentVariables`
/// 的行为），以便后续对未展开路径做保守判定（宁可漏清）。
pub fn expand_env(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = String::with_capacity(path.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            // 找下一个 '%'
            if let Some(rel) = path[i + 1..].find('%') {
                let name = &path[i + 1..i + 1 + rel];
                if !name.is_empty()
                    && !name.contains('\\')
                    && !name.contains('/')
                    && let Ok(val) = std::env::var(name)
                {
                    out.push_str(&val);
                    i = i + 1 + rel + 1;
                    continue;
                }
            }
        }
        // 非变量：按 UTF-8 字符推进
        let ch = path[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 去掉结尾的 `\` 或 `/`（对应 C# 的 `TrimEnd('\\','/')`）。
fn trim_end_sep(s: &str) -> &str {
    s.trim_end_matches(['\\', '/'])
}

// ---------------------------------------------------------------------------
// 缓存语义目录名白名单
// ---------------------------------------------------------------------------

/// 已知「缓存语义」目录名白名单（大小写不敏感）。
const CACHE_DIRECTORY_NAMES: &[&str] = &[
    // Chromium / CEF / Electron 通用
    "Cache", "Cache_Data", "Code Cache", "GPUCache", "ShaderCache",
    "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "GraphiteDawnCache",
    "CachedData", "CachedExtensions", "CachedExtensionVSIXs",
    "GrShaderCache", "component_crx_cache",
    "Service Worker", "ScriptCache", "blob_storage",
    "CacheStorage", "Managed Extension Cache", "Extension Scripts",
    // 通讯/办公
    "WxWorkCefCache", "Avator", "Avatar", "AvatarFiles", "Emotion", "defEmotion",
    "resource_cache", "ImageFiles", "Video", "Image", "Pic", "Temp", "temp", "TEMP",
    "Log", "logs", "Logs", "log",
    // 通讯/办公常见临时与日志变体
    "SetupLogs", "SSOTemp", "nt_temp", "TempCache", "cache_data",
    // 通用临时/编译缓存
    "__pycache__", ".cache", "tmp", "installcache", "tmpinstall",
    "Thumbnails", "thumbnails", "Prefetch",
    // 浏览器专属缓存目录
    "cache2", "startupCache", "OfflineCache",
    // 崩溃转储缓存
    "Crashpad", "CrashDumps", "crashreports", "Crash Reports",
];

/// 缓存语义目录名模式（正则，大小写不敏感）。
const CACHE_NAME_PATTERNS: &[&str] = &[
    r"^_?cache(_data|_storage)?$",
    r"cache$",
    r"^logs?$",
    r"logs?$",
    r"^temp\d*$",
    r"temp$",
];

fn cache_name_regexes() -> &'static [Regex] {
    static RE: OnceLock<Vec<Regex>> = OnceLock::new();
    RE.get_or_init(|| {
        CACHE_NAME_PATTERNS
            .iter()
            .map(|p| Regex::new(&format!("(?i){p}")).expect("内置缓存名正则必须合法"))
            .collect()
    })
}

/// 判断某名称是否为可清缓存目录名。
pub fn is_cache_directory_name(name: &str) -> bool {
    if name.trim().is_empty() {
        return false;
    }
    let trimmed = trim_end_sep(name);
    if trimmed.is_empty() {
        return false;
    }
    if CACHE_DIRECTORY_NAMES
        .iter()
        .any(|n| n.eq_ignore_ascii_case(trimmed))
    {
        return true;
    }
    cache_name_regexes().iter().any(|re| re.is_match(trimmed))
}

// ---------------------------------------------------------------------------
// 禁清文件 / 目录模式
// ---------------------------------------------------------------------------

/// 禁清文件模式（命中即拒绝：用户数据 / 凭据 / 数据库 / 密钥）。
const FORBIDDEN_FILE_PATTERNS: &[&str] = &[
    r"\.db(-wal|-shm)?$",
    r"\.sqlite3?(-wal|-shm)?$",
    r"\.vscdb$",
    r"^Cookies(-journal)?$",
    r"^Login Data( For Account)?$",
    r"^(History|Bookmarks|places\.sqlite|logins\.json|key4\.db|cookies\.sqlite)$",
    r"^(Local Storage|Session Storage|IndexedDB|leveldb)$",
    r"(^|[\\/])\.env($|\.)",
    r"key",
    r"token",
    r"credential",
    r"^settings.*\.json$",
    r"config.*\.(json|ya?ml|ini)$",
];

/// 禁清目录名模式（命中即拒绝：模型 / 输出 / 用户数据 / 数据库 / 附件）。
const FORBIDDEN_DIRECTORY_PATTERNS: &[&str] = &[
    r"^models?$",
    r"^outputs?$",
    r"^(output|userdata|user_data|MachineData)$",
    r"^(File|Files|FileRecv|FileStorage|Msg|MsgAttach|nt_db|DBFiles|Storage|DB|Data|data)$",
    r"^db_storage$",
    r"(^|[\\/])\.claude($|[\\/])",
    r"(^|[\\/])\.codex($|[\\/])",
    r"^sessions?$",
    r"^cascade$",
    r"^projects$",
    r"^blobs$",
    r"^manifests$",
];

fn compile_all(patterns: &[&str]) -> Vec<Regex> {
    patterns
        .iter()
        .map(|p| Regex::new(&format!("(?i){p}")).expect("内置禁清模式正则必须合法"))
        .collect()
}

fn forbidden_file_regexes() -> &'static [Regex] {
    static RE: OnceLock<Vec<Regex>> = OnceLock::new();
    RE.get_or_init(|| compile_all(FORBIDDEN_FILE_PATTERNS))
}

fn forbidden_dir_regexes() -> &'static [Regex] {
    static RE: OnceLock<Vec<Regex>> = OnceLock::new();
    RE.get_or_init(|| compile_all(FORBIDDEN_DIRECTORY_PATTERNS))
}

/// 判断文件名是否落入禁清模式（空名一律拒绝）。
pub fn is_forbidden_file(file_name: &str) -> bool {
    if file_name.trim().is_empty() {
        return true;
    }
    forbidden_file_regexes().iter().any(|re| re.is_match(file_name))
}

/// 判断目录名是否落入禁清模式（空名一律拒绝）。
pub fn is_forbidden_directory(dir_name: &str) -> bool {
    if dir_name.trim().is_empty() {
        return true;
    }
    forbidden_dir_regexes().iter().any(|re| re.is_match(dir_name))
}

// ---------------------------------------------------------------------------
// 禁清目录名的「已核实安全」精确路径白名单
// ---------------------------------------------------------------------------

/// 禁清目录名的已核实安全精确路径（与常见用户数据目录同名，但经核实仅存放日志/缓存）。
const FORBIDDEN_DIRECTORY_ALLOWED_PATHS: &[&str] = &[
    // 百度网盘内核日志目录（仅存放 *.log 历史日志）
    r"%APPDATA%\BaiduYunKernel\Data",
    // Codex CLI 日志子目录（仅存放 *.log 诊断日志）
    r"%USERPROFILE%\.codex\log",
    r"%USERPROFILE%\.codex\logs",
];

/// 绝对路径是否为「禁清目录名但已核实安全」的精确路径（自身或子路径）。
pub fn is_forbidden_directory_allowed_path(absolute_path: &str) -> bool {
    let expanded = trim_end_sep(&expand_env(absolute_path)).to_string();
    for allowed in FORBIDDEN_DIRECTORY_ALLOWED_PATHS {
        let a = trim_end_sep(&expand_env(allowed)).to_string();
        if eq_ignore_case(&expanded, &a) || starts_with_sep_ignore_case(&expanded, &a) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// 安装源保护
// ---------------------------------------------------------------------------

/// 「安装源」目录 / 文件名白名单。删除后会破坏对应软件的卸载 / 修复。
const UNINSTALL_SOURCE_NAMES: &[&str] = &[
    // Office / ClickToRun / MSI
    "MSOCache", "ClickToRun", "SetupCache",
    // Java / 驱动安装源缓存
    "installcache", "tmpinstall",
    "Installer2",     // NVIDIA 安装源
    "Package Cache",  // Intel / ProgramData 安装源缓存（需走官方路由）
    // 通用安装源语义目录
    "InstallSource", "Install Sources", "SetupBootstrap",
];

/// 判断某目录名是否为「安装源」语义目录。
pub fn is_uninstall_source_name(name: &str) -> bool {
    if name.trim().is_empty() {
        return false;
    }
    let trimmed = trim_end_sep(name);
    if trimmed.is_empty() {
        return false;
    }
    UNINSTALL_SOURCE_NAMES
        .iter()
        .any(|n| n.eq_ignore_ascii_case(trimmed))
}

/// 绝对路径是否含「安装源」语义目录（任一段命中即真）。
pub fn is_uninstall_source_path(absolute_path: &str) -> bool {
    if absolute_path.trim().is_empty() {
        return false;
    }
    let normalized = absolute_path.replace('/', "\\");
    let normalized = normalized.trim_end_matches('\\');
    normalized
        .split('\\')
        .filter(|s| !s.is_empty())
        .any(is_uninstall_source_name)
}

// ---------------------------------------------------------------------------
// 受保护系统根
// ---------------------------------------------------------------------------

/// 受保护的系统根：禁止直接文件删除，必须走官方 API。
const PROTECTED_SYSTEM_ROOTS: &[&str] = &[
    r"%SystemRoot%\WinSxS",
    r"%SystemRoot%\Installer",
    r"%SystemRoot%\System32",
    r"%SystemRoot%\SysWOW64",
    r"%ProgramData%\Package Cache",
    r"%ProgramData%\Microsoft\Network\Downloader",
    r"%SystemRoot%\SoftwareDistribution",
    r"%SystemRoot%\servicing",
    r"%SystemRoot%\assembly",
];

/// 受保护根之下「明确安全、可普通删除」的叶子子路径白名单。
const PROTECTED_SYSTEM_ROOT_ALLOWED_SUBPATHS: &[&str] = &[
    r"%SystemRoot%\WinSxS\ManifestCache",
    r"%SystemRoot%\assembly\Temp",
    r"%SystemRoot%\assembly\tmp",
    r"%SystemRoot%\assembly\NativeImages_v4.0.30319_64\Temp",
    // 内核实时故障报告
    r"%SystemRoot%\System32\LogFiles\LiveKernelReports",
];

/// 绝对路径是否位于受保护系统根之下（需走官方路由）。
pub fn is_protected_system_path(absolute_path: &str) -> bool {
    let expanded = trim_end_sep(&expand_env(absolute_path)).to_string();
    for root in PROTECTED_SYSTEM_ROOTS {
        let r = trim_end_sep(&expand_env(root)).to_string();
        if eq_ignore_case(&expanded, &r) || starts_with_sep_ignore_case(&expanded, &r) {
            return true;
        }
    }
    false
}

/// 绝对路径是否为「受保护根之下、明确安全」的叶子子路径（允许普通删除）。
pub fn is_protected_system_allowed_subpath(absolute_path: &str) -> bool {
    let expanded = trim_end_sep(&expand_env(absolute_path)).to_string();
    for sub in PROTECTED_SYSTEM_ROOT_ALLOWED_SUBPATHS {
        let s = trim_end_sep(&expand_env(sub)).to_string();
        if eq_ignore_case(&expanded, &s) || starts_with_sep_ignore_case(&expanded, &s) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Windows 路径比较助手（大小写不敏感，'/' 与 '\' 等价）
// ---------------------------------------------------------------------------

/// 归一化：统一分隔符为 `\`，去尾分隔符，转小写（仅 ASCII，Windows 路径比较足够）。
fn normalize_for_compare(path: &str) -> String {
    let s = path.replace('/', "\\");
    s.trim_end_matches('\\').to_ascii_lowercase()
}

fn eq_ignore_case(a: &str, b: &str) -> bool {
    normalize_for_compare(a) == normalize_for_compare(b)
}

/// `path` 是否等于 `base` 或位于 `base\` 之下。
fn starts_with_sep_ignore_case(path: &str, base: &str) -> bool {
    let p = normalize_for_compare(path);
    let b = normalize_for_compare(base);
    if b.is_empty() {
        return false;
    }
    p.len() > b.len() && p.starts_with(&b) && p.as_bytes()[b.len()] == b'\\'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_names_hit() {
        assert!(is_cache_directory_name("Cache"));
        assert!(is_cache_directory_name("GPUCache"));
        assert!(is_cache_directory_name("Code Cache"));
        assert!(is_cache_directory_name("temp12"));
        assert!(is_cache_directory_name("mycache"));
        assert!(is_cache_directory_name("SetupLogs"));
        assert!(!is_cache_directory_name("Documents"));
        assert!(!is_cache_directory_name(""));
    }

    #[test]
    fn forbidden_files_hit() {
        assert!(is_forbidden_file("cookies.db"));
        assert!(is_forbidden_file("Login Data"));
        assert!(is_forbidden_file("History"));
        assert!(is_forbidden_file("key4.db"));
        assert!(is_forbidden_file("settings.json"));
        assert!(is_forbidden_file(""));
        assert!(!is_forbidden_file("cache.dat"));
    }

    #[test]
    fn forbidden_dirs_hit() {
        assert!(is_forbidden_directory("Models"));
        assert!(is_forbidden_directory("Outputs"));
        assert!(is_forbidden_directory("sessions"));
        assert!(is_forbidden_directory("projects"));
        assert!(!is_forbidden_directory("Cache"));
    }

    #[test]
    fn uninstall_source() {
        assert!(is_uninstall_source_name("MSOCache"));
        assert!(is_uninstall_source_name("Package Cache"));
        assert!(is_uninstall_source_path(r"C:\ProgramData\Package Cache\x"));
        assert!(!is_uninstall_source_path(r"C:\ProgramData\AppCache"));
    }

    #[test]
    fn protected_roots() {
        // 用环境变量展开后的真实判定依赖宿主系统；此处只测「不允许子路径」逻辑本身。
        let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let p = format!(r"{sysroot}\WinSxS\some");
        assert!(is_protected_system_path(&p));
        let ok = format!(r"{sysroot}\WinSxS\ManifestCache\deeper");
        assert!(is_protected_system_allowed_subpath(&ok));
        assert!(!is_protected_system_allowed_subpath(&p));
    }

    #[test]
    fn expand_env_passthrough() {
        // 未定义变量原样保留。
        assert_eq!(expand_env("%NOT_DEFINED_VAR_XYZ%\\a"), "%NOT_DEFINED_VAR_XYZ%\\a");
        assert_eq!(expand_env("plain"), "plain");
    }
}
