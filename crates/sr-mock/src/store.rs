//! 数据源 —— 启动时用**真实规则**（`crates/sr-mock/src/rules.rs`）构造初始状态；
//! 规则装载失败时回落到下面的假数据（用于暴露布局问题）。
//!
//! 假数据刻意做成"有挑战的形状"：
//! - 超长中文标题 / 超长路径（测截断）
//! - L3 风险项（测 ⚠ 与默认不勾）
//! - 12 GB 巨项 与 1 KB 微项（测数字对齐）
//! - 一个空分类（测空状态）
//! - 各分类条目数不均（测虚拟列表与分组）

use sr_core::view::{ScanSummary, scan_all_with_progress};
use sr_core::{RuleItem, ScanScope};

use crate::types::{AppState, Category, IconRef, Lang, Level, Phase, RuleRow, ScanResult, TriState};

/// 构造一份完整的初始界面状态。
///
/// **规则来自真实 `rules/*.xml`**（编译期内嵌），不读盘：
/// - 规则列表 171 条，`size_bytes`/`item_count` 全 0，`phase = Ready`；
/// - 结果面板为空（真实数字要等用户点「扫描」后由 `scan_now` 回填）；
/// - 规则装载失败时回落假数据（保证界面永远可用）。
pub fn demo_state() -> AppState {
    let rules = if crate::rules::is_available() {
        crate::rules::rows()
    } else {
        demo_rules()
    };
    let mut state = AppState {
        rules,
        selected_bytes: 0,
        selected_items: 0,
        result: ScanResult::default(),
        phase: Phase::Ready,
        focused: None,
        filter: None,
        lang: Lang::ZhHans,
    };
    state.recompute_selection();
    state
}

/// 一次真实扫描的结果 —— 每条规则命中的字节数与条目数。
///
/// 只读：`sr_core::scan_all` 仅用 `std::fs` 只读枚举，无删除、无写入。
/// 这是**耗时**操作，调用方（UI）应放到后台线程执行。
pub struct ScanOutcome {
    /// 每条规则的命中：(规则 id, 字节数, 条目数)。
    pub per_rule: Vec<(String, u64, u32)>,
    /// 汇总视图（分类桶按字符串 key）。当前 UI 契约用不到，保留以便后续面板使用。
    pub summary: ScanSummary,
}

/// 规则总数 —— 进度回调的分母。
///
/// 规则未装载时返回 0（调用方应避免除零）。
pub fn rule_count() -> usize {
    crate::rules::items().len()
}

/// 对真实规则执行一次只读扫描，返回每条规则的命中量。
///
/// 规则未装载时返回空结果（调用方应保持界面为 0）。
pub fn scan_now() -> ScanOutcome {
    scan_now_with_progress(|_| {})
}

/// 与 [`scan_now`] 相同，另外把**每条规则完成**事件透传给 `on_rule_done`
/// （累计完成条数，从 1 开始）。
///
/// 并行度由 `sr-core` 的 `degree_of_parallelism()` 决定（环境变量
/// `SPACERECLAIMER_DOP` 可覆盖，默认 `clamp(cores, 2, 16)`），与旧版
/// `CleanOrchestrator` 一致。回调在扫描工作线程上执行，只应做原子写。
pub fn scan_now_with_progress<F>(on_rule_done: F) -> ScanOutcome
where
    F: Fn(usize) + Sync,
{
    let items: &[RuleItem] = crate::rules::items();
    let summary = scan_all_with_progress(items, ScanScope::CurrentUser, on_rule_done);
    let per_rule = summary
        .per_rule
        .iter()
        .map(|s| (s.rule_id.clone(), s.size_bytes, s.item_count))
        .collect();
    ScanOutcome { per_rule, summary }
}

/// 把扫描结果回填进规则列表（按 id 匹配），并重算结果面板。
///
/// 未命中的规则保持 0（真实含义：该规则下没有可清项）。
pub fn apply_outcome(state: &mut AppState, outcome: &ScanOutcome) {
    use std::collections::HashMap;
    let by_id: HashMap<&str, (u64, u32)> = outcome
        .per_rule
        .iter()
        .map(|(id, b, n)| (id.as_str(), (*b, *n)))
        .collect();
    for r in &mut state.rules {
        if let Some((b, n)) = by_id.get(r.id.as_str()) {
            r.size_bytes = *b;
            r.item_count = *n;
        } else {
            r.size_bytes = 0;
            r.item_count = 0;
        }
    }
    state.recompute_selection();
    state.result = build_result(&state.rules);
}

fn build_result(rules: &[RuleRow]) -> ScanResult {
    let total_bytes = rules.iter().map(|r| r.size_bytes).sum();
    let total_items = rules.iter().map(|r| r.item_count).sum();

    let mut by_category: Vec<(Category, u64, u32)> = Category::ALL
        .iter()
        .map(|c| {
            let b: u64 = rules
                .iter()
                .filter(|r| r.category == *c)
                .map(|r| r.size_bytes)
                .sum();
            let n: u32 = rules
                .iter()
                .filter(|r| r.category == *c)
                .map(|r| r.item_count)
                .sum();
            (*c, b, n)
        })
        .collect();
    by_category.sort_by_key(|a| std::cmp::Reverse(a.1));

    let mut top_items: Vec<RuleRow> = rules.to_vec();
    top_items.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    top_items.truncate(20);

    ScanResult {
        total_bytes,
        total_items,
        by_category,
        top_items,
    }
}

/// 按规则标题推断它属于哪个第三方程序，给出程序图标的 exe 提示名。
///
/// MVP 只填这个提示名，UI 先画占位图标；P1 由 `sr-core` 按提示名从 exe
/// 提取真实 16×16 图标。系统自身的条目返回 `None`（回落分类图标）。
fn icon_for(title: &str) -> Option<IconRef> {
    let hint = if title.starts_with("Chrome") {
        "chrome"
    } else if title.starts_with("Edge") {
        "msedge"
    } else if title.starts_with("微信") {
        "WeChat"
    } else if title.starts_with("QQ") {
        "QQ"
    } else if title.starts_with("Office") {
        "winword"
    } else if title.starts_with("Adobe") {
        "Adobe Premiere Pro"
    } else if title.starts_with("Visual Studio") {
        "Code"
    } else if title.starts_with("Spotify") {
        "Spotify"
    } else if title.starts_with("Steam") {
        "steam"
    } else if title.starts_with("NVIDIA") {
        "nvcontainer"
    } else if title.starts_with("应用商店") {
        "WinStore.App"
    } else if title.starts_with("WPS") {
        "wps"
    } else if title.starts_with("Opera") {
        "opera"
    } else {
        return None;
    };
    Some(IconRef::AppIcon {
        exe_hint: hint.to_string(),
    })
}

/// 一条构造辅助，减少重复。
#[allow(clippy::too_many_arguments)]
fn rule(
    id: u32,
    title: &str,
    generated_by: &str,
    impact: &str,
    path_pattern: &str,
    category: Category,
    level: Level,
    size_bytes: u64,
    item_count: u32,
    risky: bool,
    allow_permanent_delete: bool,
) -> RuleRow {
    RuleRow {
        id: format!("rule-{id:03}"),
        title: title.to_string(),
        generated_by: generated_by.to_string(),
        impact: impact.to_string(),
        path_pattern: path_pattern.to_string(),
        category,
        level,
        size_bytes,
        item_count,
        checked: if risky || !level.default_checked() {
            TriState::Unchecked
        } else {
            TriState::Checked
        },
        risky,
        allow_permanent_delete,
        icon: icon_for(title),
    }
}

fn demo_rules() -> Vec<RuleRow> {
    use Category::*;
    use Level::*;

    let mut v = Vec::new();
    let mut id = 1u32;
    let mut n = || {
        id += 1;
        id
    };

    // ── 系统垃圾（10 条，含 1 条 12 GB 巨项）────────────────────────
    v.push(rule(n(), "Windows 更新缓存与残留补丁包", "Windows Update 下载安装后遗留的补丁文件与旧组件存储", "清理后无法卸载已安装的更新，系统会按需重新下载；不影响正在运行的 Windows", r"C:\Windows\SoftwareDistribution\Download\*", SystemJunk, L1, 12_884_901_888, 1_204, false, false));
    v.push(rule(n(), "Windows 错误报告与转储文件", "程序崩溃时 Windows 生成的 .dmp 转储与错误报告队列", "清理后无法再向厂商分析历史崩溃；不影响系统稳定", r"C:\ProgramData\Microsoft\Windows\WER\*\*.dmp", SystemJunk, L0, 1_610_612_736, 86, false, false));
    v.push(rule(n(), "系统缩略图与图标缓存", "资源管理器为已删除图片自动重建的缩略图数据库", "首次浏览文件夹略慢，会自动重建；无数据损失", r"%LOCALAPPDATA%\Microsoft\Windows\Explorer\thumbcache_*.db", SystemJunk, L0, 356_515_840, 12, false, false));
    v.push(rule(n(), "传递优化 (Delivery Optimization) 缓存", "Windows 更新与商店应用的 P2P 分发缓存", "清理后局域网内其他设备更新会重新从互联网下载", r"C:\Windows\SoftwareDistribution\DeliveryOptimization\*", SystemJunk, L0, 892_338_176, 340, false, false));
    v.push(rule(n(), "Windows 预读取文件 (Prefetch)", "系统记录程序启动路径以加速下次启动", "清理后系统前几次启动会略慢，属正常行为", r"C:\Windows\Prefetch\*.pf", SystemJunk, L1, 48_234_496, 218, false, false));
    v.push(rule(n(), "字体缓存", "系统为已安装字体生成的渲染缓存", "清理后部分程序首次渲染文字略慢；会自动重建", r"C:\Windows\ServiceProfiles\LocalService\AppData\Local\FontCache\*", SystemJunk, L1, 122_683_392, 4, false, false));
    v.push(rule(n(), "系统日志与事件记录", "Windows 事件查看器长期累积的 .evtx 日志", "清理后无法回溯历史系统事件；不影响系统运行", r"C:\Windows\System32\winevt\Logs\*.evtx", SystemJunk, L1, 268_435_456, 62, false, false));
    v.push(rule(n(), "已卸载程序的安装残留目录", "卸载程序未清理干净的安装目录与注册表指向的空壳", "不影响已安装程序；建议清理前确认目录内容", r"C:\Program Files\*\{uninstalled}\*", SystemJunk, L2, 1_073_741_824, 47, true, false));
    v.push(rule(n(), "内存转储文件 MEMORY.DMP", "系统蓝屏时保存的完整物理内存快照", "清理后无法分析历史蓝屏原因；文件通常很大", r"C:\Windows\MEMORY.DMP", SystemJunk, L1, 2_147_483_648, 1, false, false));
    v.push(rule(n(), "Windows.old 旧系统备份", "最近一次大版本升级保留的上一版 Windows 完整副本", "清理后无法回退到升级前的 Windows 版本，请确认系统运行正常", r"C:\Windows.old\*", SystemJunk, L3, 18_253_611_008_u64, 28_400, true, false));

    // ── 应用缓存（12 条）───────────────────────────────────────────
    v.push(rule(n(), "Chrome 浏览器缓存与 Code Cache", "Chrome 浏览网页时缓存的静态资源与已编译 JS", "网页首次加载略慢，登录状态与书签不受影响", r"%LOCALAPPDATA%\Google\Chrome\User Data\*\Cache\*", AppCache, L0, 1_181_116_006, 24_580, false, false));
    v.push(rule(n(), "Edge 浏览器缓存", "Edge 浏览网页时缓存的静态资源", "网页首次加载略慢；收藏与密码不受影响", r"%LOCALAPPDATA%\Microsoft\Edge\User Data\*\Cache\*", AppCache, L0, 742_391_808, 18_220, false, false));
    v.push(rule(n(), "微信聊天图片与视频缓存", "微信接收与查看过的图片、视频缩略图副本", "重新打开聊天记录时需重新下载；聊天记录本身不受影响", r"%USERPROFILE%\Documents\WeChat Files\*\FileStorage\Cache\*", AppCache, L2, 6_442_450_944, 132_004, true, false));
    v.push(rule(n(), "QQ 聊天缓存与临时文件", "QQ 接收的图片、文件预览与临时下载", "需重新下载历史文件；聊天记录不受影响", r"%USERPROFILE%\Documents\Tencent Files\*\nt_qq\*\Cache\*", AppCache, L2, 2_684_354_560, 88_120, true, false));
    v.push(rule(n(), "Office 文档缓存与最近使用记录", "Word/Excel 的文档缩略图缓存与最近文件列表", "开始菜单的最近文档列表会清空；文档本身不受影响", r"%LOCALAPPDATA%\Microsoft\Office\16.0\OfficeFileCache\*", AppCache, L1, 187_695_104, 1_842, false, false));
    v.push(rule(n(), "Adobe 系列软件媒体缓存", "Premiere/After Effects 生成的媒体缓存与预览渲染", "再次打开工程需重新生成预览，耗时较长", r"%APPDATA%\Adobe\Common\Media Cache Files\*", AppCache, L2, 3_221_225_472, 640, true, false));
    v.push(rule(n(), "Visual Studio / VS Code 缓存", "IDE 的 IntelliSense 索引、扩展缓存与日志", "首次打开项目重建索引较慢；代码与设置不受影响", r"%LOCALAPPDATA%\Microsoft\VisualStudio\*\ComponentModelCache\*", AppCache, L1, 934_281_216, 4_412, false, false));
    v.push(rule(n(), "Spotify / 网易云音乐离线缓存", "音乐客户端为流畅播放缓存的音频流", "无网络时已缓存歌曲需重新下载；播放列表不受影响", r"%LOCALAPPDATA%\Spotify\Storage\*", AppCache, L1, 1_422_458_880, 3_206, false, false));
    v.push(rule(n(), "Steam 着色器预编译缓存", "游戏首次运行生成的 GPU 着色器缓存", "首次进入游戏加载略慢；存档与成就不受影响", r"C:\Program Files (x86)\Steam\steamapps\shadercache\*", AppCache, L1, 2_040_109_465, 12_800, false, false));
    v.push(rule(n(), "NVIDIA 着色器缓存 DXCache", "NVIDIA 驱动为游戏生成的 DirectX 着色器缓存", "下次游戏首次加载重建缓存；不影响游戏数据", r"%LOCALAPPDATA%\NVIDIA\DXCache\*", AppCache, L1, 1_932_735_283, 9_400, false, false));
    v.push(rule(n(), "应用商店残留的旧版本应用包", "Microsoft Store 更新应用后遗留的上一版本安装包", "清理后无法回退到应用旧版本；已安装应用不受影响", r"%PROGRAMFILES%\WindowsApps\.old\*", AppCache, L2, 4_509_715_660, 320, true, false));
    v.push(rule(n(), "浏览器扩展与插件的更新残留", "扩展自动更新后遗留的旧版本文件", "扩展功能不受影响，会自动使用最新版本", r"%LOCALAPPDATA%\*\*\Extensions\.old\*", AppCache, L1, 96_468_992, 240, false, false));

    // ── 日志文件（7 条，全部允许永久删除：这是唯一豁免回收站的一类）──
    v.push(rule(n(), "应用程序日志文件", "各程序写入应用数据目录的 .log 运行日志", "仅影响问题排查；程序运行不受影响", r"%LOCALAPPDATA%\*\logs\*.log", Logs, L0, 512_753_664, 4_820, false, true));
    v.push(rule(n(), "安装程序日志", "软件安装时记录的详细步骤日志", "无法回溯历史安装过程；不影响已安装软件", r"%TEMP%\MSI*.LOG", Logs, L0, 78_643_200, 1_204, false, true));
    v.push(rule(n(), "IIS / 本地服务访问日志", "本地 Web 服务记录的访问与错误日志", "无法回溯历史访问记录；服务运行不受影响", r"C:\inetpub\logs\LogFiles\*\*.log", Logs, L1, 1_288_490_188, 640, false, true));
    v.push(rule(n(), "系统崩溃与调试日志", "程序异常退出时写入的堆栈与调试信息", "无法分析历史崩溃；不影响当前运行", r"%LOCALAPPDATA%\CrashDumps\*.log", Logs, L0, 402_653_184, 188, false, true));
    v.push(rule(n(), "驱动程序安装日志", "驱动安装与回滚过程记录", "无法回溯驱动安装历史；驱动本身不受影响", r"C:\Windows\INF\setupapi.dev.log", Logs, L1, 24_117_248, 4, false, true));
    v.push(rule(n(), "浏览器控制台与调试日志", "开发者工具导出的控制台会话日志", "仅影响调试记录；浏览器数据不受影响", r"%LOCALAPPDATA%\Google\Chrome\User Data\*\chrome_debug.log", Logs, L0, 8_388_608, 42, false, true));
    v.push(rule(n(), "这是一个用于测试超长标题截断行为的规则名称，它的长度明显超过了一般规则的标题长度以便观察省略号是否正确显示", "压力测试条目：用于验证超长中文标题在列表与详情中的截断与换行表现", "本条为布局测试数据，不代表真实清理行为", r"%LOCALAPPDATA%\Example\VeryLongPathSegmentNameForTruncationTesting\*\nested\deeply\*.tmp", Logs, L1, 1_048_576, 3, false, true));

    // ── 旧版本备份（6 条，全部 Risky + 默认不勾 + 允许看到 ⚠）──────
    v.push(rule(n(), "Chrome 旧版本目录", "Chrome 升级后保留的历史版本目录（含完整浏览器主体）", "清理后无法回退 Chrome 版本；当前版本不受影响，但误删当前版本会导致浏览器无法启动", r"%PROGRAMFILES%\Google\Chrome\Application\<version>\*", OldVersions, L3, 1_610_612_736, 4_120, true, false));
    v.push(rule(n(), "Edge 旧版本目录", "Edge 升级后保留的历史版本目录", "清理后无法回退 Edge 版本；误删当前版本会导致浏览器无法启动", r"%PROGRAMFILES(X86)%\Microsoft\Edge\Application\<version>\*", OldVersions, L3, 1_395_864_371, 3_880, true, false));
    v.push(rule(n(), "WPS Office 旧版本安装目录", "WPS 升级后保留的上一版本程序文件", "清理后无法回退 WPS 版本；文档与模板不受影响", r"%LOCALAPPDATA%\Kingsoft\WPS Office\<version>\*", OldVersions, L3, 2_255_854_592, 6_240, true, false));
    v.push(rule(n(), "Opera 旧版本目录", "Opera 升级后保留的历史版本目录", "清理后无法回退 Opera 版本；误删当前版本会导致浏览器无法启动", r"%LOCALAPPDATA%\Programs\Opera\<version>\*", OldVersions, L3, 892_338_176, 2_960, true, false));
    v.push(rule(n(), "驱动程序旧版本备份", "驱动更新后系统保留的上一版本驱动包", "无法回滚驱动；当前驱动不受影响", r"C:\Windows\System32\DriverStore\FileRepository\*.old\*", OldVersions, L2, 4_187_756_160, 1_420, true, false));
    v.push(rule(n(), "点云与地图离线数据旧版本", "地图软件升级后保留的旧版离线瓦片数据", "清理后需重新下载离线地图；导航功能不受影响", r"%LOCALAPPDATA%\Maps\Cache\<version>\*", OldVersions, L2, 6_871_947_674, 92_400, true, false));

    // ── 临时文件（2 条）────────────────────────────────────────────
    v.push(rule(n(), "用户临时文件夹", "程序运行中自动生成的临时文件；异常退出时会残留", "正在运行的程序可能正在使用其中文件，被占用项会自动跳过", r"%TEMP%\*", Temp, L0, 3_865_470_976, 42_180, false, true));
    v.push(rule(n(), "系统临时文件夹", "系统服务与安装程序产生的临时文件", "被系统占用的文件会自动跳过；不影响系统运行", r"C:\Windows\Temp\*", Temp, L1, 1_073_741_824, 12_640, false, true));
    v.push(rule(n(), "回收站中超过 30 天的文件", "用户删除后保留在回收站超过 30 天的文件", "清理后无法从回收站恢复这些文件，请确认无误", r"C:\$Recycle.Bin\*", Temp, L2, 2_415_919_104, 1_860, true, false));

    // 封面：补一条微小项用于测数字对齐
    v.push(rule(n(), "单个遗留的锁文件", "程序异常退出时留下的 .lock 文件", "不影响任何程序；属纯残留", r"%TEMP%\*.lock", Temp, L0, 1_024, 1, false, true));

    v
}
