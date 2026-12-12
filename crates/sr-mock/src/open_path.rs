//! 「打开所在位置」的路径解析 —— **纯只读**，只做字符串处理与 `Path::exists` 探测。
//!
//! 规则的 `path_pattern` 是**路径模式**（可能含 `%VAR%` 环境变量与 `*`/`?` 通配段），
//! 不能直接交给 `explorer.exe` 打开。本模块把它尽力解析成一个**真实存在的目录**：
//!
//! 1. 展开 `%VAR%` 形式的环境变量；
//! 2. 剥掉第一个通配段（`*` / `?`）及其之后的所有段 —— 通配段本身不是目录名；
//! 3. 从最深一层向外回溯，返回**第一个存在的目录**；
//! 4. 都不存在则返回 `None`。
//!
//! 整个过程只读取文件系统（`Path::exists`），**不创建、不写入、不删除**，
//! 符合红线「只清垃圾、绝不动用户数据」。
//!
//! MVP 阶段放在 `sr-mock`；P1 引擎落地后整体搬去 `sr-core`，`sr-ui` 无需改动。

use std::path::{Path, PathBuf};

/// 把一个路径模式解析成可打开的真实目录。
///
/// 返回 `None` 表示模式无法落到任何存在的目录上（调用方应给出轻提示，而非报错）。
pub fn resolve_open_target(pattern: &str) -> Option<PathBuf> {
    let expanded = expand_env_vars(pattern);
    let trimmed = expanded.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 先在完整展开路径上试一次（模式可能不含通配符，直接就是目录）。
    let full = PathBuf::from(trimmed);
    if full.is_dir() {
        return Some(full);
    }

    // 剥掉第一个通配段及其之后，得到「确定的父前缀」。
    let prefix = strip_at_first_wildcard(trimmed);
    if prefix.is_empty() {
        return None;
    }

    // 从最深一层向外回溯，找第一个存在的目录。
    let mut probe = PathBuf::from(&prefix);
    loop {
        if probe.is_dir() {
            return Some(probe);
        }
        if !probe.pop() {
            return None;
        }
    }
}

/// 展开 `%VAR%` 形式的环境变量（Windows 常见写法）。
///
/// 未定义的环境变量保留原样（`%VAR%`），交由后续 `exists` 判定自然失败。
fn expand_env_vars(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            // 找配对的右 %。
            if let Some(rel) = chars[i + 1..].iter().position(|c| *c == '%') {
                let name: String = chars[i + 1..i + 1 + rel].iter().collect();
                if !name.is_empty()
                    && let Ok(val) = std::env::var(&name)
                {
                    out.push_str(&val);
                    i = i + 1 + rel + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 返回第一个通配段（`*` 或 `?`）之前的路径前缀；无通配符时返回原串。
///
/// 例：`C:\Users\x\AppData\Local\Foo\*\Cache` → `C:\Users\x\AppData\Local\Foo`
fn strip_at_first_wildcard(s: &str) -> String {
    let mut acc = String::with_capacity(s.len());
    for seg in s.split('\\') {
        if seg.contains('*') || seg.contains('?') {
            break;
        }
        if !acc.is_empty() {
            acc.push('\\');
        }
        acc.push_str(seg);
    }
    // 正斜杠写法的兜底：若无反斜杠但含正斜杠，同样按段处理。
    if acc == s && s.contains('/') {
        let mut acc2 = String::with_capacity(s.len());
        for seg in s.split('/') {
            if seg.contains('*') || seg.contains('?') {
                break;
            }
            if !acc2.is_empty() {
                acc2.push('/');
            }
            acc2.push_str(seg);
        }
        return acc2;
    }
    acc
}

/// 便捷判定：模式是否能解析到一个可打开的目录。
pub fn can_open(pattern: &str) -> bool {
    resolve_open_target(pattern).is_some()
}

/// 把路径解析成「可交给 explorer 的参数」。
///
/// `explorer.exe <dir>` 打开的是该目录本身；若目录不存在返回 `None`。
pub fn explorer_target(pattern: &str) -> Option<PathBuf> {
    resolve_open_target(pattern).filter(|p| Path::new(p).is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_dir_resolves() {
        // `%TEMP%` 在正常环境下必然存在。
        let got = resolve_open_target("%TEMP%");
        assert!(got.is_some(), "%TEMP% 应能解析出一个存在的目录");
        assert!(got.unwrap().is_dir());
    }

    #[test]
    fn wildcard_is_stripped() {
        // 含通配段的模式应剥到通配段之前的父前缀。
        let pattern = format!("{}\\*\\Cache", std::env::temp_dir().display());
        let got = resolve_open_target(&pattern);
        assert!(got.is_some(), "通配段之前的父目录存在，应解析成功");
        // 解析结果不应再包含通配符。
        let s = got.unwrap().to_string_lossy().to_string();
        assert!(!s.contains('*'), "解析结果不应含通配符：{s}");
    }

    #[test]
    fn nonexistent_returns_none() {
        assert!(
            resolve_open_target("Z:\\definitely\\not\\a\\real\\path\\*\\x").is_none(),
            "不存在的深层路径应返回 None"
        );
    }

    #[test]
    fn env_vars_expand_in_prefix() {
        let pattern = "%TEMP%\\sr_open_path_test_\\*";
        // 通配段之前的 `%TEMP%` 本身存在，应解析到 TEMP 目录。
        let got = resolve_open_target(pattern);
        assert!(got.is_some());
    }
}
