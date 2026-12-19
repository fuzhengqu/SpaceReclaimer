//! 规则勾选状态的「记忆」存储。
//!
//! 两条语义共用这一个文件：
//!
//! 1. **勾选状态持久化（0.1 起）**：**所有**级别（L0/L1/L2/L3）的规则，用户勾/取消勾
//!    都写进这里（`id → bool`）。下次启动 / 下次扫描直接按记忆预勾，不再依赖扫描是否命中，
//!    也不把用户主动取消勾的项又勾回来。
//! 2. **L3 不再弹窗（0.09 起）**：某条 L3 在确认弹窗里被点「确定」后记成 `true`，
//!    之后遇到它直接按「允许清理」放行，不再逐条弹窗（见 [`ConfirmMemory::is_remembered`]）。
//!
//! 存储位置：`%LOCALAPPDATA%\SpaceReclaimer\confirm_remember.json`。
//! 跨启动、跨版本保留；写入失败（目录只读 / 磁盘满）**静默降级** ——
//! 记忆是体验优化，绝不是清理流程的必经环节，坏掉也不能影响清理红线。
//!
//! **向后兼容**：0.09 及更早的旧格式是一组「已确认」id 的字符串数组
//! （`{"remembered":["id1","id2"]}`）。0.1 解析旧格式时把这些 id 一律视为
//! **已勾选（`true`）**，避免升级后把用户先前确认过的项丢掉。
//!
//! 这里是**纯读写函数**：文件路径从环境变量推导，序列化用最小手写 JSON
//! （一个 `id → bool` 的对象），不引入新依赖。无头测试直接针对 [`parse`] / [`serialize`]。

use std::collections::BTreeMap;
use std::path::PathBuf;

/// 记忆文件名（放在 `SpaceReclaimer` 配置目录下）。
const FILE_NAME: &str = "confirm_remember.json";

/// 配置目录名（`%LOCALAPPDATA%\SpaceReclaimer`）。
const APP_DIR: &str = "SpaceReclaimer";

/// 记忆集合 —— `规则 id → 是否勾选` 的映射。
///
/// 用 [`BTreeMap`] 保证序列化顺序稳定（写入内容可复现，便于测试与人工核对）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfirmMemory {
    checked: BTreeMap<String, bool>,
}

impl ConfirmMemory {
    /// 空记忆。
    pub fn new() -> Self {
        Self::default()
    }

    /// 该规则是否已被记住为「已允许清理、不再弹窗」。
    ///
    /// 只认 `checked == Some(true)`：用户取消勾（写 `false`）或从未记录，
    /// 都算「没被记住」，下次遇到仍会按正常流程弹窗。
    pub fn is_remembered(&self, rule_id: &str) -> bool {
        self.checked.get(rule_id).copied() == Some(true)
    }

    /// 该规则的记忆勾选状态：`Some(true)` 勾、`Some(false)` 明确取消勾、`None` 无记录。
    pub fn is_checked(&self, rule_id: &str) -> Option<bool> {
        self.checked.get(rule_id).copied()
    }

    /// 记住一条规则的勾选状态（幂等）。
    pub fn set_checked(&mut self, rule_id: &str, checked: bool) {
        self.checked.insert(rule_id.to_string(), checked);
    }

    /// 记住一条 L3 为「允许清理、不再弹窗」（等价 `set_checked(id, true)`）。
    pub fn remember(&mut self, rule_id: &str) {
        self.set_checked(rule_id, true);
    }

    /// 已记住（有记录）的规则条数。
    pub fn len(&self) -> usize {
        self.checked.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.checked.is_empty()
    }

    /// 已记录的 `(id, 是否勾选)`（有序，便于展示 / 调试）。
    pub fn iter(&self) -> impl Iterator<Item = (&str, bool)> {
        self.checked.iter().map(|(k, v)| (k.as_str(), *v))
    }
}

/// 记忆文件的完整路径（`%LOCALAPPDATA%\SpaceReclaimer\confirm_remember.json`）。
///
/// 推导不出（无 `LOCALAPPDATA`）时返回 `None`，调用方据此跳过读写。
pub fn memory_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    if base.is_empty() {
        return None;
    }
    let mut p = PathBuf::from(base);
    p.push(APP_DIR);
    p.push(FILE_NAME);
    Some(p)
}

/// 从磁盘加载记忆。任何错误（文件不存在 / 坏 JSON / 权限不足）都返回空记忆。
///
/// **绝不因为读记忆失败而阻断清理** —— 读不到就是「没有记忆」，回到弹窗路径。
pub fn load() -> ConfirmMemory {
    match memory_path().and_then(|p| std::fs::read_to_string(p).ok()) {
        Some(text) => parse(&text),
        None => ConfirmMemory::new(),
    }
}

/// 把记忆写回磁盘。创建父目录；失败时静默返回 `false`（不影响调用方）。
pub fn save(memory: &ConfirmMemory) -> bool {
    let Some(path) = memory_path() else {
        return false;
    };
    if let Some(dir) = path.parent()
        && std::fs::create_dir_all(dir).is_err()
    {
        return false;
    }
    std::fs::write(path, serialize(memory)).is_ok()
}

/// 把记忆序列化成 JSON：`{"checked":{"id1":true,"id2":false}}`。
///
/// 只序列化字符串键 + 布尔的映射，转义按 JSON 最小规则（`\` `"` 与控制字符）处理。
pub fn serialize(memory: &ConfirmMemory) -> String {
    let mut s = String::from("{\n  \"checked\": {");
    for (i, (id, checked)) in memory.checked.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str("\n    ");
        s.push_str(&json_string(id));
        s.push_str(": ");
        s.push_str(if *checked { "true" } else { "false" });
    }
    if memory.checked.is_empty() {
        s.push_str("}\n}\n");
    } else {
        s.push_str("\n  }\n}\n");
    }
    s
}

/// 解析记忆 JSON。手写最小解析器，**同时兼容新旧两种格式**：
///
/// - 新格式（0.1 起）：`{"checked": {"id1": true, "id2": false}}` —— `id → bool`。
/// - 旧格式（0.09 及更早）：`{"remembered": ["id1", "id2"]}` —— 字符串数组。
///   旧 id 一律视为**已勾选（`true`）**，避免升级后丢掉用户先前的确认。
///
/// 坏内容一律忽略（多余空白、换行、尾逗号、缺键都不 panic）。
pub fn parse(text: &str) -> ConfirmMemory {
    let mut memory = ConfirmMemory::new();
    // 优先认新格式 `"checked"`。
    if parse_checked_object(text, &mut memory) {
        return memory;
    }
    // 回落旧格式 `"remembered": [ ... ]`（老文件升级）。
    parse_remembered_array(text, &mut memory);
    memory
}

/// 解析新格式 `"checked": { "id": true, ... }`。命中键并成功取到对象返回 `true`。
fn parse_checked_object(text: &str, memory: &mut ConfirmMemory) -> bool {
    let Some(key) = text.find("\"checked\"") else {
        return false;
    };
    let rest = &text[key + "\"checked\"".len()..];
    let Some(open) = rest.find('{') else {
        return false;
    };
    let rest = &rest[open + 1..];
    let Some(close) = rest.find('}') else {
        return false;
    };
    let body = &rest[..close];
    for pair in split_top_level(body, ',') {
        let trimmed = pair.trim();
        if trimmed.is_empty() {
            continue;
        }
        // 每个 pair 形如 `"id": true`。按第一个冒号切「键 : 值」。
        let Some(colon) = find_key_value_colon(trimmed) else {
            continue;
        };
        let key_part = &trimmed[..colon];
        let val_part = trimmed[colon + 1..].trim();
        let Some(id) = unquote(key_part.trim()) else {
            continue;
        };
        // 值只认 true/false；其它（缺值 / 坏值）算「未勾选」但保留记录。
        let checked = val_part.starts_with("true");
        memory.set_checked(&id, checked);
    }
    true
}

/// 解析旧格式 `"remembered": [ "id1", "id2" ]` —— 旧 id 一律记为已勾选。
fn parse_remembered_array(text: &str, memory: &mut ConfirmMemory) {
    let Some(key) = text.find("\"remembered\"") else {
        return;
    };
    let rest = &text[key + "\"remembered\"".len()..];
    let Some(open) = rest.find('[') else {
        return;
    };
    let rest = &rest[open + 1..];
    let Some(close) = rest.find(']') else {
        return;
    };
    let body = &rest[..close];
    for item in split_json_array(body) {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(v) = unquote(trimmed) {
            // 旧格式：出现在数组里 = 已被用户确认过 = 已勾选。
            memory.set_checked(&v, true);
        }
    }
}

/// 在 `"id": true` 里找到「键右引号之后」的那个冒号（跳过键内部的字符）。
fn find_key_value_colon(s: &str) -> Option<usize> {
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_str => escaped = true,
            '"' => in_str = !in_str,
            ':' if !in_str => return Some(i),
            _ => {}
        }
    }
    None
}

/// 按顶层分隔符切分（引号/转义内的分隔符不切 —— 简易状态机）。
fn split_top_level(body: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_str = false;
    let mut escaped = false;
    let mut depth = 0i32;
    for ch in body.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_str => {
                cur.push(ch);
                escaped = true;
            }
            '"' => {
                in_str = !in_str;
                cur.push(ch);
            }
            '{' | '[' if !in_str => {
                depth += 1;
                cur.push(ch);
            }
            '}' | ']' if !in_str => {
                depth -= 1;
                cur.push(ch);
            }
            c if c == sep && !in_str && depth == 0 => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// 按顶层逗号切分数组体（字符串内的逗号不切 —— 简易状态机）。
fn split_json_array(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_str = false;
    let mut escaped = false;
    for ch in body.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_str => {
                cur.push(ch);
                escaped = true;
            }
            '"' => {
                in_str = !in_str;
                cur.push(ch);
            }
            ',' if !in_str => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// 去掉首尾双引号并还原转义；不是被引号包裹的字符串则返回 `None`。
fn unquote(s: &str) -> Option<String> {
    let s = s.trim();
    if s.len() < 2 || !s.starts_with('"') || !s.ends_with('"') {
        return None;
    }
    let inner = &s[1..s.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => break,
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

/// 把一个字符串编码成 JSON 字面量（含双引号）。
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
