# AI Agent / 国内 AI 应用「缓存可清 / 资产禁清」目录清单（需求 3 增量）

> 用途：为 SpaceReclaimer 的 AI Agent 类目清理规则提供**逐应用、逐目录**的安全判据，并解释「为什么以前 Agent 清理几乎清不出垃圾」。
> 免责声明：本文件为**只读网络调研 + 本机结构实测**结果，不修改任何本机文件。
> 红线（不可违反）：**绝不动——模型权重 / 生成作品 / 对话历史 / API Key 与凭据 / 配置与规则文件 / 已安装插件与扩展本体**。
> 只清「官方或权威来源确认可自动重建」的**缓存 / 日志 / 临时 / 更新包 / 索引**。
> 标注约定（沿用 `docs/app-cache-boundaries.md`）：
> - 【缓存-可清】删除后程序自动重建，不影响登录、历史与作品。
> - 【资产-禁清】删除会造成模型重下数十 GB、作品/对话丢失、被登出、密钥或配置丢失。
> - 【混合-小心】目录内既有缓存又有资产；只清理列明的子项。
> - 置信度：高 = 官方文档/权威工具规则/本机实测支撑；中 = 多个可靠第三方来源一致；低 = 仅依据目录名语义推断。
> - `%APPDATA%` = `C:\Users\<用户名>\AppData\Roaming`；`%LOCALAPPDATA%` = `C:\Users\<用户名>\AppData\Local`；`%USERPROFILE%` = `C:\Users\<用户名>`。

---

## 0. 为什么以前「Agent 清理几乎清不出垃圾」

对本机（Windows 11 + 已装 Codex CLI / VS Code + Copilot）实测，`frag-05-ai.rules.xml` 的规则命中率为零，根因有二：

### 0.1 死规则：命中不存在的目录

`ai-codex-cli-log` 指向 `~/.codex\log\` 与 `~/.codex\logs\` 两个**目录**，但实测：

```
~/.codex/log   → 不存在
~/.codex/logs  → 不存在
```

Codex CLI 的真实诊断日志是**根目录下的 SQLite 文件**（`logs_2.sqlite`、`logs_2.sqlite-wal` 等），不是 `logs/` 目录。规则路径全落空 → 扫描 0 字节。

### 0.2 覆盖缺口：宿主应用与国内应用完全没规则

- 本机唯一产生大量可清垃圾的是 `%APPDATA%\Code`（VS Code / Copilot 宿主）与 `~/.codex` 的暂存目录，而 frag-05 未覆盖 `%APPDATA%\Code` 的 GPU/配置缓存。
- 国内 AI 应用（通义灵码、Trae、豆包、Kimi、元宝等）**一条规则都没有**。

> 结论：需求 3 不是"再多加几条"，而是（a）修正死规则、（b）补齐宿主应用缓存、（c）新增国内 AI 应用覆盖，并对每一条都以"叶子目录名必须在缓存白名单内"为硬约束。

---

## 1. 编码 Agent —— Codex CLI（OpenAI）

数据根：`%USERPROFILE%\.codex\`（本机实测）。

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `~/.codex\log`、`~/.codex\logs` | 【不存在】 | **frag-05 旧规则指向此处，实测不存在 → 死规则** | 高 | 本机实测 |
| `~/.codex\cache\` | 【缓存-可清】 | 运行时缓存（如 `cache\computer-use` 应用目录缓存），可重建 | 高 | 本机实测（`cache\computer-use\...`）|
| `~/.codex\tmp\` | 【缓存-可清】 | 运行时临时解包目录（如 `tmp\arg0-windows`），进程退出即可弃 | 中 | 本机实测 |
| `~/.codex\.tmp\.staging\`、`~/.codex\.tmp\git-*\` | 【缓存-可清】（窄） | 插件/市场下载暂存与 git 临时目录，可重下；**不含 `.tmp\plugins`、`.tmp\bundled-marketplaces`** | 中 | 本机实测 |
| `~/.codex\logs_2.sqlite`(+`-wal`) | 【慎清-不纳入】 | 诊断日志库（可大至 GB 级），但为**活跃 SQLite**；运行中盲删可能损坏状态，且通用红线 `*.sqlite`=禁清。**本工具不纳入** | 高 | 第三方实测文章一致 |
| `~/.codex\thread_history_1.sqlite`(+`-wal`) | 【资产-禁清】 | 线程/会话历史库，可能与 `--continue` 相关；**禁清** | 中 | 第三方实测文章 |
| `~/.codex\sessions\` | 【资产-禁清】 | **对话会话本体**（`--continue` 从此读取）；删=丢历史 | 高 | 第三方实测文章 + 本机实测（`sessions\2026\`）|
| `~/.codex\plugins\` | 【资产-禁清】 | **已安装插件本体**（本机 480 MB）；删=丢插件 | 高 | 本机实测 |
| `~/.codex\auth.json`、`config.toml` | 【资产-禁清】 | 登录凭据与配置 | 高 | 本机实测 |
| `~/.codex\memories\`、`memories_v2\`、`skills\`、`rules\` | 【资产-禁清】 | 记忆/技能/规则，用户资产 | 中 | 本机实测 |

> 本工具为 Codex 提供的规则**只清 `cache\` 与 `tmp\` 两个缓存语义目录**（叶子名在白名单内），其余一律不碰。`logs_2.sqlite` 虽大但为活跃 DB，宁漏不清。
> `%LOCALAPPDATA%\OpenAI\Codex\`（bin/runtimes）为**运行时二进制**，删除会导致 Agent 无法启动 → **禁清**。

---

## 2. 编码 Agent —— 国内 / 国际扩展与 IDE 宿主

### 2.1 VS Code / Copilot 宿主（`%APPDATA%\Code`，本机实测）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Code\DawnCache\`、`DawnGraphiteCache\`、`DawnWebGPUCache\` | 【缓存-可清】 | WebGPU/图形着色器缓存（本机各 ~0.5 MB，长期可数 GB）| 高 | 本机实测 + VS Code 缓存语义 |
| `%APPDATA%\Code\CachedProfilesData\` | 【缓存-可清】 | 配置文件缓存（本机 2.5 MB），可重建 | 高 | 本机实测 |
| `%APPDATA%\Code\CachedExtensionVSIXs\` | 【缓存-可清】 | 已安装扩展的 VSIX 包缓存，可重下 | 高 | VS Code 缓存语义 |
| `%APPDATA%\Code\Cache\`、`Code Cache\`、`GPUCache\` | 【缓存-可清】 | Chromium 通用缓存（存在时）| 高 | VS Code 缓存语义 |
| `%APPDATA%\Code\User\globalStorage\github.copilot-chat\cache\` | 【缓存-可清】 | Copilot Chat 缓存子目录 | 中 | GitHub community #156686 |
| `%APPDATA%\Code\User\globalStorage\state.vscdb` | 【资产-禁清】 | 全局状态 DB（含 Copilot 凭据）| 高 | 社区一致 |
| `%APPDATA%\Code\User\workspaceStorage\` | 【混合-小心】 | 工作区状态（含 `chatSessions` 聊天记录）→ **整目录禁清** | 高 | GitHub community #152490 |
| `%APPDATA%\Code\User\agent-sessions.code-workspace`、`chatLanguageModels.json`、`settings.json` | 【资产-禁清】 | Agent 会话/模型/设置 | 中 | 本机实测 |

> 注：Insiders 为 `Code - Insiders`，便携版在 `$VSCODE_PORTABLE\user-data`。**`workspaceStorage` 整体禁清**（内含聊天记录与会话），不提供任何可清子项。

### 2.2 通义灵码 TONGYI Lingma（阿里云）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%USERPROFILE%\.lingma\`（缓存/日志子项）| 【混合-小心】 | 插件用户数据根；仅清其中的 `cache`/`logs` 子目录，保留记忆与配置 | 中 | 阿里云开发者社区 FAQ（`.lingma` 为数据目录）|
| `%USERPROFILE%\.lingma\cache`、`%USERPROFILE%\.lingma\logs` | 【缓存-可清】（窄） | 缓存与日志子目录，可重建 | 低 | 目录名语义 |
| `%USERPROFILE%\.lingma\`（记忆/索引/凭据/配置）| 【资产-禁清】 | 记忆库、账号凭据、设置 | 中 | 阿里云官方 |

> 说明：通义灵码 2.5 新增「记忆」功能，记忆库属用户资产。本工具只对 `.lingma` 下**叶子名命中缓存白名单**的子目录出手。

### 2.3 Trae（字节跳动 Trae / Trae CN）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Trae\logs\`、`%APPDATA%\Trae CN\logs\` | 【缓存-可清】 | 日志目录，实测常达数 GB，是 C 盘大户 | 高 | CSDN 多篇实测（`AppData\Roaming\Trae CN\logs`）|
| `%APPDATA%\Trae\Cache\`、`%APPDATA%\Trae CN\Cache\` | 【缓存-可清】 | HTTP 缓存 | 高 | CSDN 实测 |
| `%APPDATA%\Trae\CachedData\`、`Code Cache\`、`GPUCache\` | 【缓存-可清】 | VS Code 派生通用缓存 | 中 | VS Code 缓存语义 |
| `%APPDATA%\Trae[ CN]\User\globalStorage\state.vscdb` | 【资产-禁清】 | 会话/鉴权状态 | 中 | VS Code 派生语义 |
| `%APPDATA%\Trae[ CN]\User\workspaceStorage\` | 【混合-小心】→ 禁清 | 工作区状态（含对话） | 中 | VS Code 派生语义 |

> 本工具对 Trae/Trae CN 只做 `logs`、`Cache`、`CachedData`、`Code Cache`、`GPUCache`。

### 2.4 其他 VS Code 派生 IDE（同族，可复用模式）

Cursor / Windsurf / VSCodium / Code - Insiders / 阿里 Qoder / 腾讯 CodeBuddy 等，均为 VS Code 派生：
**可清** = `Cache`、`CachedData`、`CachedExtensions`、`Code Cache`、`GPUCache`、`DawnCache`、`DawnGraphiteCache`、`DawnWebGPUCache`、`logs`；
**禁清** = `User\globalStorage\state.vscdb`、`User\workspaceStorage\`、`User\settings.json`。

### 2.5 JetBrains 系（CodeGeeX 等插件的宿主）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%LOCALAPPDATA%\JetBrains\<IDE>\caches\` | 【缓存-可清】 | IDE 索引/缓存，可经 Invalidate Caches 重建 | 高 | JetBrains 官方（Invalidate Caches）|
| `%LOCALAPPDATA%\JetBrains\<IDE>\log\` | 【缓存-可清】 | IDE 日志 | 高 | JetBrains 官方 |
| `%APPDATA%\JetBrains\<IDE>\` | 【资产-禁清】 | 配置、插件、设置 | 高 | JetBrains 官方 |

> JetBrains 官方冲突清理口径与「File → Invalidate Caches / Restart」一致；本工具清 `caches`/`log`，不碰配置。

---

## 3. 国内对话式 AI 桌面端（保守纳入）

> 这类应用**在本地保存聊天记录**且多数**无官方缓存路径文档**。为守住"绝不清理用户资产"红线，本工具**只纳入有明确缓存子目录名者**，且全部设为 `Careful`（默认不勾选）。无法确认子目录名者**一律不纳入**。

| 应用 | 可清子目录（窄） | 判据/依据 | 置信度 |
|---|---|---|---|
| 豆包 Doubao（PC）| 应用内「清除缓存数据」入口；目录名需实测确认 | 官方仅提供应用内清理，无公开路径文档 → **暂不纳入规则** | 低 |
| Kimi（Moonshot 桌面端）| 同上 | 无公开路径文档 → **暂不纳入规则** | 低 |
| 腾讯元宝（桌面端）| 同上 | 无公开路径文档 → **暂不纳入规则** | 低 |

> 决策：对"无官方路径文档"的国内对话端，**本工具不写规则**（写规则=赌目录名，一旦赌错即触及用户聊天数据）。改由文档建议用户使用**应用内清理缓存**。等官方文档明确后再纳入。

### 3.1 智谱清言 / ChatGLM、文心一言、讯飞星火、DeepSeek 桌面端

同类情况：以 Web/Electron 为主，本地缓存路径未公开；**暂不纳入规则**，建议应用内清理。

---

## 4. 本地大模型 / 生成式 AI（复用 frag-05，补强）

| 应用 | 可清 | 禁清 | 置信度 |
|---|---|---|---|
| Ollama | `%LOCALAPPDATA%\Ollama\*.log` | `~/.ollama\models`（权重）、`%LOCALAPPDATA%\Programs\Ollama`（本体）| 高 |
| LM Studio | `%APPDATA%\LM Studio` 下 `Cache`/`Code Cache`/`GPUCache`/`logs`；`%LOCALAPPDATA%\lm-studio-updater`（更新包）| `~/.lmstudio\models`、`runtimes`、`settings` | 高 |
| ComfyUI | `ComfyUI\temp`（预览临时） | `ComfyUI\models`、`output`、`custom_nodes` | 高 |
| SD WebUI (A1111) | `tmp`、`__pycache__` | `models`、`outputs`、`embeddings` | 高 |

> 以上 frag-05 已覆盖，本增量**不重复**，仅在文档中复核判据。

---

## 5. 规则落地清单（供 `frag-07-cn-ai.rules.xml` 直接采用）

本增量拟新增的规则（全部 `AiAgent` 类目，级别 `Careful`/`Recommended`）：

1. **修正 Codex**：`ai-codex-cache-tmp` → 只清 `~/.codex\cache\`、`~/.codex\tmp\`（叶子名在缓存白名单）。**移除**失效的 `~/.codex\log\`、`~/.codex\logs\`。
2. **VS Code / Copilot 宿主**：`ai-vscode-cache` → `%APPDATA%\Code` 的 `DawnCache`/`DawnGraphiteCache`/`DawnWebGPUCache`/`CachedProfilesData`/`CachedExtensionVSIXs`（+ 存在时的 `Cache`/`Code Cache`/`GPUCache`）。**绝不** `workspaceStorage`。
3. **通义灵码**：`ai-lingma-cache` → `%USERPROFILE%\.lingma` 的 `cache`/`logs` 子目录。
4. **Trae / Trae CN**：`ai-trae-cache` → `%APPDATA%\Trae[ CN]` 的 `logs`/`Cache`/`CachedData`/`Code Cache`/`GPUCache`。
5. **Cursor / Windsurf / VSCodium / Code - Insiders**：沿用 frag-05 已覆盖项，本增量按需补 `DawnCache` 族（Windsurf 已有）。

> 每条规则的 `RootPath` 末段名必须命中 `guardrails::CACHE_DIRECTORY_NAMES` 或 `CACHE_NAME_PATTERNS`，否则 `CacheOnly` 校验直接拒绝（见 `guard.rs` L131）。

---

## 附：权威来源汇总

- OpenAI Codex CLI：第三方实测文章均指 `~/.codex/logs_2.sqlite`、`~/.codex/sessions/` 为日志/会话；本机结构复核一致。
- VS Code 缓存：VS Code issue #183344；Copilot Chat 缓存 GitHub community #156686；聊天记录 #152490。
- 通义灵码：阿里云开发者社区（`.lingma` 为插件数据目录；2.5 记忆功能）。
- Trae：CSDN 多篇实测（`%APPDATA%\Trae[ CN]\logs`、`Cache`）。
- JetBrains：官方「Invalidate Caches / Restart」文档。

---

*报告生成日期：2026-12-19 · 只读网络调研 + 本机结构实测，未改动本机任何文件*
