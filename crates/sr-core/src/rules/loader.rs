//! 规则加载 —— 读取并合并 `*.rules.xml` 片段。
//!
//! 只扫描目录**顶层**的 `*.rules.xml`，按 `OrdinalIgnoreCase` 文件名排序后**合并**为
//! 统一规则集。解析为手写 `quick-xml` reader（XML 里属性与子元素混用，且元素名与
//! 展示文本都存在，故手写更可控）。
//!
//! 一个 `RuleDocument` 对应一个片段文件；合并时把 `source_file` 填成文件名。

use std::fs;
use std::path::{Path, PathBuf};

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::category::RuleCategory;
use crate::level::Level;
use crate::rules::model::{PathKind, RuleAction, RuleApplicable, RuleDocument, RuleItem, RulePath, RuleSource};

/// 从一个目录加载全部顶层 `*.rules.xml` 片段并合并为一个规则文档。
///
/// 返回 `(文档, 解析错误列表)`。解析错误以 `Err(消息)` 形式返回并收集进
/// `ValidationResult.Issues`。
pub fn load_directory(dir: &Path) -> (RuleDocument, Vec<String>) {
    let mut merged = RuleDocument::default();
    let mut errors = Vec::new();

    if !dir.is_dir() {
        errors.push(format!("规则目录不存在: {}", dir.display()));
        return (merged, errors);
    }

    let mut files = match collect_top_level(dir) {
        Ok(v) => v,
        Err(e) => {
            errors.push(format!("枚举规则目录失败: {} ({e})", dir.display()));
            return (merged, errors);
        }
    };
    // OrdinalIgnoreCase：Windows 上文件名比较用 ASCII 大小写不敏感的字节序。
    files.sort_by(|a, b| {
        let an = a.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let bn = b.file_name().and_then(|s| s.to_str()).unwrap_or("");
        an.to_ascii_lowercase().cmp(&bn.to_ascii_lowercase())
    });

    for file in &files {
        match parse_file(file) {
            Ok(mut doc) => {
                doc.source_file = file.file_name().and_then(|s| s.to_str()).map(str::to_string);
                merged.items.extend(doc.items);
            }
            Err(msg) => errors.push(msg),
        }
    }

    (merged, errors)
}

/// 仅列出目录顶层的普通文件，且文件名以 `.rules.xml` 结尾（大小写不敏感）。
fn collect_top_level(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = match path.file_name().and_then(|s| s.to_str()) {
            Some(n) => n,
            None => continue,
        };
        if name.len() >= ".rules.xml".len() && name.to_ascii_lowercase().ends_with(".rules.xml") {
            out.push(path);
        }
    }
    Ok(out)
}

/// 解析单个规则文件。
fn parse_file(path: &Path) -> Result<RuleDocument, String> {
    let bytes =
        fs::read(path).map_err(|e| format!("读取 {} 失败: {e}", file_name_of(path)))?;
    let text =
        String::from_utf8(bytes).map_err(|e| format!("读取 {} 失败: 非 UTF-8 ({e})", file_name_of(path)))?;
    parse_str(&text).map_err(|e| format!("无法解析规则文件 {}: {e}", file_name_of(path)))
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("<unknown>")
        .to_string()
}

/// 解析 XML 文本为 `RuleDocument`。
pub fn parse_str(xml: &str) -> Result<RuleDocument, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    // 忽略注释。
    let mut doc = RuleDocument::default();

    let mut buf = Vec::new();
    // 当前正在解析的 Item（若在 `<Item>` 内）。
    let mut cur: Option<RuleItem> = None;
    // 当前正在解析的 RulePath / RuleAction / Applicable 之一。
    let mut cur_path: Option<RulePath> = None;
    let mut cur_action: Option<RuleAction> = None;
    let mut cur_applicable: Option<RuleApplicable> = None;
    // 当前文本累积（遇到 Start/End 时冲刷）。
    let mut text = String::new();
    // 记录当前 inside 的顶层子容器名，用于把文本路由到正确字段。
    let mut ctx = Ctx::None;

    loop {
        match reader.read_event_into(&mut buf) {
            Err(e) => return Err(format!("{e}")),
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                let name = local_name(e.name().as_ref());
                text.clear();
                handle_start(
                    &name,
                    attrs_of(&e),
                    &mut doc,
                    &mut cur,
                    &mut cur_path,
                    &mut cur_action,
                    &mut cur_applicable,
                    &mut ctx,
                )?;
            }
            Ok(Event::Empty(e)) => {
                let name = local_name(e.name().as_ref());
                text.clear();
                handle_start(
                    &name,
                    attrs_of(&e),
                    &mut doc,
                    &mut cur,
                    &mut cur_path,
                    &mut cur_action,
                    &mut cur_applicable,
                    &mut ctx,
                )?;
                // 自闭合：立即结束（例如 `<Applicable MinOsVersion=".." />`）。
                handle_end(
                    &name,
                    &text,
                    &mut doc,
                    &mut cur,
                    &mut cur_path,
                    &mut cur_action,
                    &mut cur_applicable,
                    &mut ctx,
                )?;
            }
            Ok(Event::End(e)) => {
                let name = local_name(e.name().as_ref());
                handle_end(
                    &name,
                    &text,
                    &mut doc,
                    &mut cur,
                    &mut cur_path,
                    &mut cur_action,
                    &mut cur_applicable,
                    &mut ctx,
                )?;
                text.clear();
            }
            Ok(Event::Text(t)) => {
                let txt = t.unescape().map_err(|e| format!("{e}"))?;
                if !txt.trim().is_empty() {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(txt.trim());
                }
            }
            Ok(Event::CData(t)) => {
                let txt = String::from_utf8_lossy(t.as_ref()).to_string();
                if !txt.trim().is_empty() {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(txt.trim());
                }
            }
            // 注释 / 声明 / 处理指令 / DOCTYPE 一律忽略。
            Ok(_) => {}
        }
        buf.clear();
    }

    Ok(doc)
}

/// 解析上下文 —— 当前文本应归属到哪个字段。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    None,
    Description,
    Warning,
    Query,
    Excluded,
    FileExist,
    RegExist,
}

#[allow(clippy::too_many_arguments)]
fn handle_start(
    name: &str,
    attrs: Vec<(String, String)>,
    doc: &mut RuleDocument,
    cur: &mut Option<RuleItem>,
    cur_path: &mut Option<RulePath>,
    cur_action: &mut Option<RuleAction>,
    cur_applicable: &mut Option<RuleApplicable>,
    ctx: &mut Ctx,
) -> Result<(), String> {
    match name {
        "Rules" => {
            for (k, v) in attrs {
                if k == "SchemaVersion" {
                    doc.schema_version = v;
                } else if k == "SourceFile" {
                    doc.source_file = Some(v);
                }
            }
        }
        "Item" => {
            let mut item = RuleItem::default();
            for (k, v) in attrs {
                match k.as_str() {
                    "Id" => item.id = v,
                    "Name" => item.name = v,
                    "Level" => item.level = Level::parse(&v).unwrap_or_default(),
                    "Category" => item.category = RuleCategory::parse(&v).unwrap_or_default(),
                    "Source" => item.source = RuleSource::parse(&v).unwrap_or_default(),
                    "BaselineNo" => item.baseline_no = v.parse().ok(),
                    "Group" => item.group = Some(v),
                    "RequireBreakTest" => item.require_break_test = parse_bool(&v),
                    "DefaultCheckedOverride" => item.default_checked_override = Some(parse_bool(&v)),
                    _ => {}
                }
            }
            *cur = Some(item);
        }
        "Description" => *ctx = Ctx::Description,
        "Warning" => *ctx = Ctx::Warning,
        "Applicable" => {
            let mut ap = RuleApplicable::default();
            for (k, v) in attrs {
                match k.as_str() {
                    "MinOsVersion" => ap.min_os_version = Some(v),
                    "MaxOsVersion" => ap.max_os_version = Some(v),
                    "ResidueFor" => ap.residue_for = Some(v),
                    "PerUserOnly" => ap.per_user_only = Some(parse_bool(&v)),
                    "MachineOnly" => ap.machine_only = Some(parse_bool(&v)),
                    _ => {}
                }
            }
            *cur_applicable = Some(ap);
            *ctx = Ctx::None;
        }
        "FileExist" => *ctx = Ctx::FileExist,
        "RegExist" => *ctx = Ctx::RegExist,
        "RulePath" => {
            let mut p = RulePath {
                recursive: true,
                ..Default::default()
            };
            for (k, v) in attrs {
                match k.as_str() {
                    "Kind" => p.kind = PathKind::parse(&v).unwrap_or_default(),
                    "RootPath" => p.root_path = v,
                    "Recursive" => p.recursive = parse_bool(&v),
                    "CacheOnly" => p.cache_only = parse_bool(&v),
                    "KeepNewest" => p.keep_newest = parse_bool(&v),
                    other => {
                        return Err(format!(
                            "RulePath 含未知属性 {other}（Query/Excluded 必须写成子元素，避免被静默忽略）"
                        ));
                    }
                }
            }
            *cur_path = Some(p);
        }
        "Query" => *ctx = Ctx::Query,
        "Excluded" => *ctx = Ctx::Excluded,
        "RuleAction" => {
            let mut a = RuleAction {
                require_elevation: true,
                ..Default::default()
            };
            for (k, v) in attrs {
                match k.as_str() {
                    "Handler" => a.handler = v,
                    "Arguments" => a.arguments = Some(v),
                    "RequireElevation" => a.require_elevation = parse_bool(&v),
                    "BackupFirst" => a.backup_first = parse_bool(&v),
                    _ => {}
                }
            }
            *cur_action = Some(a);
        }
        "Paths" | "Actions" => {}
        _ => {}
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_end(
    name: &str,
    text: &str,
    _doc: &mut RuleDocument,
    cur: &mut Option<RuleItem>,
    cur_path: &mut Option<RulePath>,
    cur_action: &mut Option<RuleAction>,
    cur_applicable: &mut Option<RuleApplicable>,
    ctx: &mut Ctx,
) -> Result<(), String> {
    let t = text.trim();
    match name {
        "Description" => {
            if let Some(item) = cur.as_mut() {
                item.description = t.to_string();
            }
            *ctx = Ctx::None;
        }
        "Warning" => {
            if let Some(item) = cur.as_mut() {
                item.warning = Some(t.to_string());
            }
            *ctx = Ctx::None;
        }
        "FileExist" => {
            if let Some(ap) = cur_applicable.as_mut()
                && !t.is_empty()
            {
                ap.file_exist.push(t.to_string());
            }
            *ctx = Ctx::None;
        }
        "RegExist" => {
            if let Some(ap) = cur_applicable.as_mut()
                && !t.is_empty()
            {
                ap.reg_exist.push(t.to_string());
            }
            *ctx = Ctx::None;
        }
        "Query" => {
            if let Some(p) = cur_path.as_mut()
                && !t.is_empty()
            {
                p.query.push(t.to_string());
            }
            *ctx = Ctx::None;
        }
        "Excluded" => {
            if let Some(p) = cur_path.as_mut()
                && !t.is_empty()
            {
                p.excluded.push(t.to_string());
            }
            *ctx = Ctx::None;
        }
        "RulePath" => {
            if let (Some(item), Some(p)) = (cur.as_mut(), cur_path.take()) {
                item.paths.push(p);
            }
        }
        "RuleAction" => {
            if let (Some(item), Some(a)) = (cur.as_mut(), cur_action.take()) {
                item.actions.push(a);
            }
        }
        "Applicable" => {
            if let (Some(item), Some(ap)) = (cur.as_mut(), cur_applicable.take()) {
                item.applicable = Some(ap);
            }
        }
        "Item" => {
            if let Some(item) = cur.take() {
                _doc.items.push(item);
            }
        }
        _ => {}
    }
    Ok(())
}

/// 取元素的本地名（去掉命名空间前缀）。`Rules`/`Item` 等无前缀。
fn local_name(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw);
    match s.rsplit_once(':') {
        Some((_, local)) => local.to_string(),
        None => s.to_string(),
    }
}

fn attrs_of(e: &quick_xml::events::BytesStart<'_>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for attr in e.attributes().flatten() {
        let key = local_name(attr.key.as_ref());
        let val = attr
            .unescape_value()
            .map(|c| c.to_string())
            .unwrap_or_default();
        out.push((key, val));
    }
    out
}

/// bool 解析：接受 `true/false/1/0`（大小写不敏感）。
fn parse_bool(s: &str) -> bool {
    matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Rules SchemaVersion="1.0" SourceFile="x.rules.xml">
  <Item Id="a" Name="A" Level="Careful" Category="Obsolete" Source="DismppBaseline" BaselineNo="1" RequireBreakTest="true">
    <Description>描述</Description>
    <Warning>警告</Warning>
    <Applicable MinOsVersion="10.0.0"><RegExist>HKEY_CURRENT_USER\Software\X</RegExist></Applicable>
    <Paths>
      <RulePath Kind="Delete" RootPath="%LOCALAPPDATA%\X\Cache" CacheOnly="true">
        <Query>*</Query>
        <Excluded>*.db</Excluded>
      </RulePath>
    </Paths>
    <Actions><RuleAction Handler="FileEngine" /></Actions>
  </Item>
</Rules>"#;

    #[test]
    fn parses_minimal_item() {
        let doc = parse_str(MIN).expect("应能解析");
        assert_eq!(doc.schema_version, "1.0");
        assert_eq!(doc.source_file.as_deref(), Some("x.rules.xml"));
        assert_eq!(doc.items.len(), 1);
        let it = &doc.items[0];
        assert_eq!(it.id, "a");
        assert_eq!(it.name, "A");
        assert_eq!(it.level, Level::L2);
        assert_eq!(it.category, RuleCategory::Obsolete);
        assert_eq!(it.source, RuleSource::DismppBaseline);
        assert_eq!(it.baseline_no, Some(1));
        assert!(it.require_break_test);
        assert_eq!(it.description, "描述");
        assert_eq!(it.warning.as_deref(), Some("警告"));
        let ap = it.applicable.as_ref().unwrap();
        assert_eq!(ap.min_os_version.as_deref(), Some("10.0.0"));
        assert_eq!(ap.reg_exist, vec!["HKEY_CURRENT_USER\\Software\\X"]);
        assert_eq!(it.paths.len(), 1);
        let p = &it.paths[0];
        assert_eq!(p.kind, PathKind::Delete);
        assert_eq!(p.root_path, r"%LOCALAPPDATA%\X\Cache");
        assert!(p.cache_only);
        assert!(p.recursive);
        assert_eq!(p.query, vec!["*"]);
        assert_eq!(p.excluded, vec!["*.db"]);
        assert!(!p.keep_newest, "未声明 KeepNewest 时默认 false");
        assert_eq!(it.actions.len(), 1);
        assert_eq!(it.actions[0].handler, "FileEngine");
        assert!(it.actions[0].require_elevation);
    }

    #[test]
    fn parses_keep_newest_attribute() {
        let xml = r#"<Rules><Item Id="a" Name="A" Level="Careful" Category="System"><Description>d</Description><Paths><RulePath Kind="Delete" RootPath="%ProgramFiles%\X" KeepNewest="true"><Query>*.*.*.*</Query></RulePath></Paths></Item></Rules>"#;
        let doc = parse_str(xml).expect("应能解析");
        assert!(doc.items[0].paths[0].keep_newest);
        assert!(!doc.items[0].paths[0].cache_only);
    }

    #[test]
    fn rejects_unknown_rulepath_attribute() {
        // Query 写成属性会被旧解析器静默忽略 → query 退化为空 → 整目录被删。
        // 现在必须解析失败，从结构上杜绝此类误删。
        let xml = r#"<Rules><Item Id="a" Name="A" Level="Safe" Category="System"><Description>d</Description><Paths><RulePath Kind="Delete" RootPath="%USERPROFILE%\Documents\" Query="thumbs.db" /></Paths></Item></Rules>"#;
        let err = parse_str(xml).expect_err("Query 属性必须被拒绝");
        assert!(err.contains("未知属性"), "err={err}");
    }

    #[test]
    fn ignores_comments() {
        let xml = r#"<Rules><!-- 注释 <Item/> --><Item Id="a" Name="A" Level="Safe" Category="System"><Description>d</Description><Paths><RulePath Kind="Delete" RootPath="%TEMP%\x"><Query>*</Query></RulePath></Paths></Item></Rules>"#;
        let doc = parse_str(xml).expect("应能解析");
        assert_eq!(doc.items.len(), 1);
        assert_eq!(doc.items[0].level, Level::L0);
    }

    #[test]
    fn self_closing_applicable() {
        let xml = r#"<Rules><Item Id="a" Name="A" Level="Safe" Category="System"><Description>d</Description><Applicable MachineOnly="true" /><Paths><RulePath Kind="EmptyDirectory" RootPath="%TEMP%\x"><Query>*</Query></RulePath></Paths></Item></Rules>"#;
        let doc = parse_str(xml).expect("应能解析");
        let ap = doc.items[0].applicable.as_ref().unwrap();
        assert_eq!(ap.machine_only, Some(true));
        assert_eq!(doc.items[0].paths[0].kind, PathKind::EmptyDirectory);
    }
}
