//! 把 `app.manifest`、应用图标与版本信息嵌入可执行文件。
//!
//! 旧 C# 版通过 `<ApplicationManifest>` / `<ApplicationIcon>` 声明这两件事；Rust 侧
//! 的等价做法是把资源编成 `.res` 再交给链接器，因此本脚本负责：
//!
//! 1. 找 `rc.exe`（Windows SDK 里，MSVC 14.5x 起已不再随 VC 工具目录分发）；
//! 2. 生成一个临时 `.rc`，引入 `app.manifest`（RT_MANIFEST id=1）、图标与 VERSIONINFO；
//! 3. 把编好的 `.res` 作为 link-arg 交给 bin 目标，并用 `/MANIFEST:NO` 关掉
//!    link.exe 默认生成的 asInvoker 清单，避免和我们的清单抢 id=1。
//!
//! 清单内容：`requireAdministrator`（系统级规则必须提权）、`permonitorv2` DPI 感知
//! （gpui 按物理像素排版）、`longPathAware`（>260 字符路径）。

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    // 只在 Windows 目标上嵌资源；其它平台（含 docs/测试）直接跳过。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-env-changed=RC");

    let manifest = Path::new("app.manifest");
    let icon = Path::new("assets/app.ico");
    for p in [manifest, icon] {
        assert!(p.exists(), "缺少资源输入文件：{}", p.display());
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR 未设置"));
    let rc_file = out_dir.join("space_reclaimer.rc");
    let res_file = out_dir.join("space_reclaimer.res");

    write_rc(&rc_file, &rc_source(manifest, icon)).expect("写入 .rc 失败");

    let rc = find_rc().unwrap_or_else(|| {
        panic!(
            "找不到 rc.exe（Windows SDK 资源编译器）。\
             可安装 Windows SDK，或设置环境变量 RC 指向 rc.exe 的完整路径。"
        )
    });

    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
        .unwrap_or_else(|e| panic!("无法执行 {}：{e}", rc.display()));
    assert!(status.success(), "rc.exe 编译资源失败：{status}");

    // bin 目标链接时加入资源，并禁止 link.exe 再自动生成清单。
    println!("cargo:rustc-link-arg-bins={}", res_file.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}

/// 以 UTF-16LE + BOM 写出 `.rc`。
///
/// rc.exe 默认按「无 BOM 时的默认码页」解析源文件，而这个默认值随 SDK 版本变
/// （本机 10.0.26100 恰好是 UTF-8，换台机器就可能按 GBK/CP1252 解，中文串全乱）。
/// 两条看起来更聪明的路都被实测否掉了：
///   - `#pragma code_page(65001)`：rc 会把字符串按 UTF-8 **字节**写进
///     `040904b0`（lang 0x0409 / codepage 1200 = Unicode）块，消费端按 UTF-16LE
///     读这些字节 → 满屏乱码；
///   - 直接写 UTF-8 无 BOM：依赖 rc 的默认码页，不可移植。
///
/// 所以最终选定 UTF-16LE + BOM：rc 明确支持的源文件编码，且与资源里存的
/// UTF-16 一致，无歧义。
fn write_rc(path: &Path, text: &str) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(2 + text.len() * 2);
    bytes.extend_from_slice(&[0xFF, 0xFE]);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(path, bytes)
}

/// 生成资源脚本：清单（id=1）、图标（id=1）、版本信息。
fn rc_source(manifest: &Path, icon: &Path) -> String {
    let manifest = abs(manifest).display().to_string().replace('\\', "/");
    let icon = abs(icon).display().to_string().replace('\\', "/");

    // 0.6.0 → 0,6,0,0（VERSIONINFO 只接受 4 段数字）。
    let mut parts: Vec<u32> = std::env::var("CARGO_PKG_VERSION")
        .unwrap_or_else(|_| "0.0.0".into())
        .split('.')
        .map(|s| s.parse().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    let ver = format!("{},{},{},{}", parts[0], parts[1], parts[2], parts[3]);
    let version_string = format!("{}.{}.{}", parts[0], parts[1], parts[2]);

    format!(
        r#"1 24 "{manifest}"
1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {ver}
PRODUCTVERSION {ver}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "SpaceReclaimer - 垃圾文件清理工具"
      VALUE "FileVersion", "{version_string}"
      VALUE "InternalName", "SpaceReclaimer"
      VALUE "OriginalFilename", "SpaceReclaimer.exe"
      VALUE "ProductName", "SpaceReclaimer"
      VALUE "ProductVersion", "{version_string}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}

fn abs(p: &Path) -> PathBuf {
    let full = std::fs::canonicalize(p)
        .unwrap_or_else(|e| panic!("解析 {} 的绝对路径失败：{e}", p.display()));
    // rc.exe 不认 `\\?\` 长路径前缀，会把它当成非法字符吃掉反斜杠。
    match full.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) => PathBuf::from(rest),
        None => full,
    }
}

/// 按优先级找 `rc.exe`：`RC` 环境变量 → Windows SDK（取最高版本）→ `PATH` → MSVC 工具目录。
fn find_rc() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("RC") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }

    for root in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        let mut versions: Vec<PathBuf> = std::fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.join("x64").join("rc.exe").is_file())
            .collect();
        versions.sort();
        if let Some(best) = versions.pop() {
            return Some(best.join("x64").join("rc.exe"));
        }
    }

    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // MSVC 14.4x 及更早版本的 VC 工具目录里仍带 rc.exe。
    for root in [
        r"C:\Program Files\Microsoft Visual Studio",
        r"C:\Program Files (x86)\Microsoft Visual Studio",
    ] {
        let mut hits: Vec<PathBuf> = Vec::new();
        for vs in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let msvc = vs.path().join("VC").join("Tools").join("MSVC");
            for toolset in std::fs::read_dir(msvc).into_iter().flatten().flatten() {
                let candidate = toolset.path().join("bin").join("Hostx64").join("x64").join("rc.exe");
                if candidate.is_file() {
                    hits.push(candidate);
                }
            }
        }
        hits.sort();
        if let Some(best) = hits.pop() {
            return Some(best);
        }
    }

    None
}
