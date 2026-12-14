//! 官方接口处理器 —— `src/Engine/OfficialHandlers.cs` 的 1:1 搬迁。
//!
//! 每个处理器把一条规则的 `Action` 映射为对微软**官方** CLI 的安全调用
//! （DISM / pnputil / wevtutil / vssadmin / msiexec / PowerShell 官方 cmdlet）。
//!
//! 红线：受保护系统根（WinSxS / Installer / Package Cache 等）一律经此层，
//! 绝不直接手删。处理器名单与 [`crate::rules::validate::is_known_handler`] 共用
//! 同一份 [`NAMES`]，避免两份名单漂移。
//!
//! | C#                  | Rust              |
//! |---------------------|-------------------|
//! | `Names` / `IsKnown` | [`NAMES`] / [`is_known`] |
//! | `Execute`           | [`execute`]       |
//! | `BuildCommand`      | [`build_command`] |
//! | `RunProcess`        | [`run_process`]   |

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 已知处理器名（Ordinal 精确比较，与旧版 `StringComparer.Ordinal` 一致）。
pub const NAMES: &[&str] = &[
    "DismComponentCleanup",
    "DismAppxsCleanup",
    "DismDriverCleanup",
    "NCInstallerFolderCleanup",
    "NCSRPointOnlineCleanup",
    "NCWinEventLogOnlineCleanup",
    "NCDOCacheOnlineCleanup",
    "NCPackageCacheFolderCleanup",
    "NCVSPackageCacheCleanup",
    "NCCorruptedAppXOnlineCleanup",
    "VssAdminCleanup",
    "WevtUtilCleanup",
    "DeliveryOptimizationCleanup",
    "DismRestoreHealth",
    "SfcScan",
    "PnPUtilDriverCleanup",
    "MsiCacheOrphanCleanup",
    "RecycleBinEmpty",
    "RestorePointCreate",
    "CrashDumpCleanup",
    "WindowsOldCleanup",
    "ExternalTool",
];

/// 单次外部命令调用的结果（对应 C# `ProcessOutcome`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutcome {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl ProcessOutcome {
    /// 退出码为 0 即成功。
    pub fn ok(&self) -> bool {
        self.exit_code == 0
    }

    /// 标准输出与标准错误按顺序合并（空段忽略）。
    pub fn combined(&self) -> String {
        [self.stdout.as_str(), self.stderr.as_str()]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 进程启动/读取失败时的统一结果（对应 C# catch 分支）。
    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            exit_code: -1,
            stdout: String::new(),
            stderr: message.into(),
        }
    }
}

/// 处理器名是否已登记（大小写敏感，与旧版一致）。
pub fn is_known(handler: &str) -> bool {
    NAMES.contains(&handler)
}

/// 执行处理器并返回命令结果。`dry_run = true` 时只返回将执行的命令行，不实际执行。
pub fn execute(handler: &str, arguments: Option<&str>, dry_run: bool) -> ProcessOutcome {
    let (exe, args) = build_command(handler, arguments);
    if exe.is_empty() {
        return ProcessOutcome::failed(format!("未知处理器或无命令: {handler}"));
    }
    if dry_run {
        return ProcessOutcome {
            exit_code: 0,
            stdout: format!("[dry-run] {exe} {args}"),
            stderr: String::new(),
        };
    }
    run_process(&exe, &args)
}

/// 把处理器映射为命令行（仅使用公开、受支持的官方接口）。
///
/// 逐条对齐 `OfficialHandlers.BuildCommand`（`OfficialHandlers.cs` 46–99），
/// 包括 `DismComponentCleanup` 的 `ResetBase` 分支与 `NCCorruptedAppXOnlineCleanup`
/// 的多行 PowerShell 脚本。
pub fn build_command(handler: &str, arguments: Option<&str>) -> (String, String) {
    let extra = arguments.unwrap_or("");
    let exe = "powershell.exe";
    let pair = |exe: &str, args: &str| (exe.to_string(), args.to_string());
    match handler {
        "DismComponentCleanup" => pair(
            "dism.exe",
            &format!(
                "/Online /Cleanup-Image /StartComponentCleanup{}",
                if extra.contains("ResetBase") {
                    " /ResetBase"
                } else {
                    ""
                }
            ),
        ),
        "DismAppxsCleanup" => pair("dism.exe", "/Online /Cleanup-Image /StartComponentCleanup"),
        "DismDriverCleanup" => pair("pnputil.exe", "/enum-drivers"),
        "DismRestoreHealth" => pair("dism.exe", "/Online /Cleanup-Image /RestoreHealth"),
        "SfcScan" => pair("sfc.exe", "/scannow"),
        "NCSRPointOnlineCleanup" => pair("vssadmin.exe", "delete shadows /all /quiet"),
        "NCWinEventLogOnlineCleanup" => pair("wevtutil.exe", "clear-log System"),
        "NCDOCacheOnlineCleanup" => pair(
            exe,
            "-NoProfile -Command \"Delete-DeliveryOptimizationCache -Force\"",
        ),
        "NCPackageCacheFolderCleanup" => {
            pair("dism.exe", "/Online /Cleanup-Image /StartComponentCleanup")
        }
        "NCVSPackageCacheCleanup" => {
            pair("dism.exe", "/Online /Cleanup-Image /StartComponentCleanup")
        }
        // #6 修复：上游只「枚举」损坏的 AppX，从不真正移除。此处改为真正清理
        // 「经校验确实损坏」的包：仅针对清单不可解析或安装目录缺失的包，
        // 先用 `Get-AppxPackageManifest` 逐包校验，清单可解析的一律不动。
        "NCCorruptedAppXOnlineCleanup" => pair(exe, CORRUPT_APPX_PS),
        // 孤儿 MSI 由 MsiCacheOrphanCleanup 处理，此处仅保号。
        "NCInstallerFolderCleanup" => pair("msiexec.exe", "/?"),
        "VssAdminCleanup" => pair("vssadmin.exe", "delete shadows /all /quiet"),
        "WevtUtilCleanup" => pair("wevtutil.exe", "clear-log Application"),
        "DeliveryOptimizationCleanup" => pair(
            exe,
            "-NoProfile -Command \"Delete-DeliveryOptimizationCache -Force\"",
        ),
        "PnPUtilDriverCleanup" => pair("pnputil.exe", "/enum-drivers"),
        "MsiCacheOrphanCleanup" => pair("msiexec.exe", "/?"),
        "RecycleBinEmpty" => pair(
            exe,
            "-NoProfile -Command \"Clear-RecycleBin -Force -ErrorAction SilentlyContinue\"",
        ),
        "RestorePointCreate" => pair(
            exe,
            "-NoProfile -Command \"Checkpoint-Computer -Description 'SpaceReclaimer' -RestorePointType MODIFY_SETTINGS\"",
        ),
        "CrashDumpCleanup" => pair("cleanmgr.exe", "/verylowdisk"),
        "WindowsOldCleanup" => pair("cleanmgr.exe", "/verylowdisk"),
        // `ExternalTool` / 未知处理器 → 空命令行（由上层判定为「无命令」）。
        _ => pair("", ""),
    }
}

/// `NCCorruptedAppXOnlineCleanup` 的 PowerShell 脚本（逐包校验后仅移除损坏包）。
const CORRUPT_APPX_PS: &str = concat!(
    "-NoProfile -ExecutionPolicy Bypass -Command \"",
    "$corrupt=@();",
    "foreach($p in Get-AppxPackage -AllUsers){",
    "  $bad=$false;",
    "  try{$m=Get-AppxPackageManifest $p -ErrorAction Stop; if($null -eq $m){$bad=$true}}",
    "  catch{$bad=$true};",
    "  if(-not $bad -and $p.InstallLocation){ if(-not (Test-Path $p.InstallLocation)){$bad=$true} };",
    "  if($bad){$corrupt+=$p}",
    "};",
    "foreach($p in $corrupt){",
    "  try{Remove-AppxPackage -Package $p.PackageFullName -AllUsers -ErrorAction SilentlyContinue}catch{};",
    "  try{Remove-AppxPackage -Package $p.PackageFullName -ErrorAction SilentlyContinue}catch{}",
    "};",
    "Write-Output ('CorruptAppxRemoved=' + $corrupt.Count)\""
);

/// 外部进程等待上限（毫秒），对应旧版 `WaitForExit(600_000)`。
pub const PROCESS_TIMEOUT_MS: u64 = 600_000;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 启动外部进程并读取输出（对应 C# `RunProcess`）。
///
/// - 标准输出/错误并发读取，避免任一管道写满导致死锁；
/// - 启动失败或超时统一返回 `exit_code = -1` 并写明原因（绝不吞掉）。
fn run_process(exe: &str, args: &str) -> ProcessOutcome {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;

    let mut cmd = Command::new(exe);
    if !args.is_empty() {
        #[cfg(windows)]
        cmd.raw_arg(args);
        #[cfg(not(windows))]
        cmd.arg(args);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return ProcessOutcome::failed(e.to_string()),
    };

    let out_handle = child.stdout.take().map(spawn_reader);
    let err_handle = child.stderr.take().map(spawn_reader);

    let deadline = Instant::now() + Duration::from_millis(PROCESS_TIMEOUT_MS);
    let mut timed_out = false;
    let exit_code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(-1),
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break -1;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let stderr = format!("等待进程失败: {e}");
                return ProcessOutcome {
                    exit_code: -1,
                    stdout: join_reader(out_handle),
                    stderr,
                };
            }
        }
    };

    let mut stdout = join_reader(out_handle);
    let mut stderr = join_reader(err_handle);
    if timed_out {
        let msg = format!("等待进程退出超时({PROCESS_TIMEOUT_MS} ms)");
        stderr = if stderr.is_empty() {
            msg
        } else {
            format!("{stderr}\n{msg}")
        };
        stdout.clear();
    }

    ProcessOutcome {
        exit_code,
        stdout,
        stderr,
    }
}

type ReaderHandle = std::thread::JoinHandle<String>;

fn spawn_reader<R: Read + Send + 'static>(mut reader: R) -> ReaderHandle {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = reader.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).into_owned()
    })
}

fn join_reader(handle: Option<ReaderHandle>) -> String {
    handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_csharp_registry() {
        assert_eq!(NAMES.len(), 22);
        assert!(is_known("DismComponentCleanup"));
        assert!(is_known("ExternalTool"));
        assert!(!is_known("FileEngine")); // 纯文件引擎不在官方处理器名单内
        assert!(!is_known("dismcomponentcleanup")); // Ordinal
    }

    #[test]
    fn build_command_dism_resetbase_branch() {
        let (exe, args) = build_command("DismComponentCleanup", None);
        assert_eq!(exe, "dism.exe");
        assert_eq!(args, "/Online /Cleanup-Image /StartComponentCleanup");

        let (_, with_reset) = build_command("DismComponentCleanup", Some("/ResetBase"));
        assert!(with_reset.ends_with(" /ResetBase"));
    }

    #[test]
    fn build_command_representative_handlers() {
        assert_eq!(
            build_command("NCSRPointOnlineCleanup", None),
            (
                "vssadmin.exe".to_string(),
                "delete shadows /all /quiet".to_string()
            )
        );
        assert_eq!(
            build_command("WevtUtilCleanup", None),
            ("wevtutil.exe".to_string(), "clear-log Application".to_string())
        );
        assert_eq!(
            build_command("DismRestoreHealth", None),
            (
                "dism.exe".to_string(),
                "/Online /Cleanup-Image /RestoreHealth".to_string()
            )
        );
        assert_eq!(
            build_command("SfcScan", None),
            ("sfc.exe".to_string(), "/scannow".to_string())
        );
        assert_eq!(
            build_command("NCInstallerFolderCleanup", None),
            ("msiexec.exe".to_string(), "/?".to_string())
        );
        assert_eq!(
            build_command("CrashDumpCleanup", None),
            ("cleanmgr.exe".to_string(), "/verylowdisk".to_string())
        );
        assert_eq!(
            build_command("RecycleBinEmpty", None),
            (
                "powershell.exe".to_string(),
                "-NoProfile -Command \"Clear-RecycleBin -Force -ErrorAction SilentlyContinue\""
                    .to_string()
            )
        );
    }

    #[test]
    fn corrupted_appx_script_is_single_wrapped_command() {
        let (exe, args) = build_command("NCCorruptedAppXOnlineCleanup", None);
        assert_eq!(exe, "powershell.exe");
        assert!(args.starts_with("-NoProfile -ExecutionPolicy Bypass -Command \""));
        assert!(args.ends_with('"'));
        assert!(args.contains("Get-AppxPackageManifest"));
        assert!(args.contains("CorruptAppxRemoved="));
        assert!(args.contains("Remove-AppxPackage"));
        // 逐包校验：只有校验失败才移除。
        assert!(args.contains("$bad"));
    }

    #[test]
    fn unknown_and_external_tool_have_no_command() {
        assert_eq!(build_command("ExternalTool", None), (String::new(), String::new()));
        assert_eq!(build_command("NoSuchHandler", None), (String::new(), String::new()));

        let out = execute("ExternalTool", None, true);
        assert_eq!(out.exit_code, -1);
        assert!(out.stderr.contains("未知处理器或无命令"));
        assert!(!out.ok());

        let out = execute("NoSuchHandler", None, true);
        assert_eq!(out.exit_code, -1);
        assert!(out.stderr.contains("NoSuchHandler"));
    }

    #[test]
    fn dry_run_never_spawns_process() {
        let out = execute("DismComponentCleanup", Some("ResetBase"), true);
        assert!(out.ok());
        assert!(out.stdout.starts_with("[dry-run] dism.exe "));
        assert!(out.stdout.contains("/ResetBase"));
        assert!(out.stderr.is_empty());
    }

    #[test]
    fn outcome_helpers() {
        let out = ProcessOutcome {
            exit_code: 0,
            stdout: "a".into(),
            stderr: "  ".into(),
        };
        assert!(out.ok());
        assert_eq!(out.combined(), "a");

        let failed = ProcessOutcome::failed("boom");
        assert_eq!(failed.exit_code, -1);
        assert_eq!(failed.combined(), "boom");
    }
}
