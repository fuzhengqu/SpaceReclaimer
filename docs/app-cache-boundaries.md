# Windows 11 清理工具 · 22 款应用「缓存可清 / 数据禁清」目录清单

> 用途：为 Windows 11 清理工具提供**逐应用、逐目录**的安全判据。
> 免责声明：本文件为**只读网络调研结果**，不修改任何本机文件。清理前建议关闭对应程序并备份。
> 标注约定：
> - 【缓存-可清】删除后程序自动重建，不影响登录与历史数据（最多需重新下载媒体、重新登录）。
> - 【数据-禁清】删除会造成聊天记录丢失、被登出、配置/密钥丢失、模型/文件不可恢复。
> - 【混合-小心】目录内既有缓存又有数据；只清理列明的子项。
> - 置信度：高 = 有官方文档/权威工具规则支撑；中 = 多个可靠第三方来源一致；低 = 仅依据目录名语义推断。
> - `%APPDATA%` = `C:\Users\<用户名>\AppData\Roaming`；`%LOCALAPPDATA%` = `C:\Users\<用户名>\AppData\Local`；`%USERPROFILE%` = `C:\Users\<用户名>`。

---

## 目录

1. [微信 WeChat (3.x / 4.x)](#1-微信-wechat)
2. [企业微信 WXWork](#2-企业微信-wxwork)
3. [钉钉 DingTalk](#3-钉钉-dingtalk)
4. [飞书 / Lark](#4-飞书--lark)
5. [QQ (NT 版)](#5-qq-nt-版)
6. [Telegram Desktop](#6-telegram-desktop)
7. [Discord](#7-discord)
8. [Slack](#8-slack)
9. [Microsoft Teams (新版 + 经典版)](#9-microsoft-teams)
10. [浏览器 Chrome / Edge / Firefox](#10-浏览器)
11. [Claude Code / Claude Desktop](#11-claude-code--claude-desktop)
12. [OpenAI ChatGPT Desktop (+ Codex CLI)](#12-chatgpt-desktop--codex-cli)
13. [GitHub Copilot](#13-github-copilot)
14. [Cursor](#14-cursor)
15. [Windsurf (Codeium / Devin)](#15-windsurf)
16. [Ollama](#16-ollama)
17. [LM Studio](#17-lm-studio)
18. [ComfyUI](#18-comfyui)
19. [Stable Diffusion WebUI (A1111)](#19-stable-diffusion-webui)
20. [Continue.dev](#20-continuedev)
21. [Cline](#21-cline)
22. [Aider](#22-aider)

---

## 1. 微信 WeChat

### 1.1 微信 3.x（旧版）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%USERPROFILE%\Documents\WeChat Files\<wxid>\FileStorage\Cache` | 【缓存-可清】 | 各类缓存 | 高 | 腾讯官方 FAQ / 社区清理规则 |
| `%USERPROFILE%\Documents\WeChat Files\<wxid>\FileStorage\Image` | 【缓存-可清】 | 聊天图片缓存（可重新下载） | 高 | 同上 |
| `...\FileStorage\Video` | 【缓存-可清】 | 聊天视频缓存 | 高 | 同上 |
| `...\FileStorage\MsgAttach` | 【混合-小心】 | 图片/文件缩略与附件；删除会丢部分已收媒体 | 中 | 社区 |
| `...\FileStorage\CustomEmotions` | 【缓存-可清】 | 自定义表情 | 中 | 社区 |
| `...\FileStorage\cache\<年-月>` | 【缓存-可清】 | 按月缓存 | 中 | 社区 |
| `...\FileStorage\File` | 【数据-禁清】 | 接收的原始文件——用户数据 | 高 | 腾讯官方 FAQ |
| `...\Msg` | 【数据-禁清】 | **聊天记录数据库** | 高 | 腾讯官方 FAQ |
| `%APPDATA%\Tencent\WeChat` | 【数据-禁清】 | 登录态/配置 | 高 | 腾讯官方 FAQ |

### 1.2 微信 4.x（新版）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%USERPROFILE%\Documents\xwechat_files\<wxid>\msg\cache` | 【缓存-可清】 | 新版缓存目录 | 中 | 腾讯官方 FAQ（xwechat_files 改名）+ 社区 |
| `...\msg\file\<年-月>` | 【数据-禁清】 | 接收文件 | 高 | 同上 |
| `...\msg\attach` | 【混合-小心】 | 附件/缩略图 | 中 | 社区 |
| `...\msg\video` | 【混合-小心】 | 视频缓存 | 中 | 社区 |
| `...\db_storage` | 【数据-禁清】 | **聊天记录数据库** | 高 | 腾讯官方 FAQ |
| `%APPDATA%\Tencent\xwechat` | 【混合-小心】 | 运行时/插件/日志/浏览器配置；仅清 `log`、`Cache` 等，勿删账号配置 | 中 | 腾讯官方 FAQ |

> 官方来源：腾讯微信官方 FAQ 确认 4.x 目录从 `WeChat Files` 改名为 `xwechat_files`，且新旧数据互不兼容；4.x 用硬链接导入旧数据，**删除旧 `WeChat Files` 释放的空间可能小于显示值**。

---

## 2. 企业微信 WXWork

根目录：`%USERPROFILE%\Documents\WXWork\<数字ID>\`

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `...\Cache\File`、`...\Cache\Image` | 【缓存-可清】 | 文件/图片缓存 | 高 | 企业微信官方帮助中心 `open.work.weixin.qq.com/help2/pc/16753` |
| `...\WxWorkCefCache` | 【缓存-可清】 | 内嵌浏览器缓存 | 中 | 社区 |
| `...\Avator` | 【缓存-可清】 | 头像缓存 | 中 | 社区 |
| `...\Emotion` | 【缓存-可清】 | 表情缓存 | 中 | 社区 |
| `...\Index` | 【缓存-可清】 | 索引缓存 | 中 | 社区 |
| `...\Data` | 【数据-禁清】 | 核心/企业数据库 | 高 | 企业微信官方帮助中心 |
| `...\WeDrive` | 【数据-禁清】 | 微盘文件——用户数据 | 中 | 社区 |

> 注意：官方帮助文档提到「文件/图片/语音」按月存储在 `WXWork\...\Cache` 下，清理前确认是否需要保留。

---

## 3. 钉钉 DingTalk

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\DingTalk\cache` | 【缓存-可清】 | 主缓存 | 高 | 多来源一致 |
| `%APPDATA%\DingTalk\logs` | 【缓存-可清】 | 日志 | 高 | 多来源一致 |
| `%LOCALAPPDATA%\DingTalk\_63\Cache` / `DingTalk_87\Cache` | 【缓存-可清】 | CEF 缓存 | 中 | 社区 |
| `%APPDATA%\DingTalk\<id>_v2\AvatarFiles` | 【缓存-可清】 | 头像缓存 | 中 | 社区 |
| `%APPDATA%\DingTalk\<id>_v2\resource_cache` | 【缓存-可清】 | 资源缓存 | 中 | 社区 |
| `%APPDATA%\DingTalk\<id>_v2\defEmotion` | 【缓存-可清】 | 默认表情 | 中 | 社区 |
| `%APPDATA%\DingTalk\<id>_v2\ImageFiles` | 【混合-小心】 | 图片文件；删前确认 | 中 | 社区 |
| `%APPDATA%\DingTalk\config.json` | 【数据-禁清】 | 配置 | 高 | 多来源一致 |
| `%APPDATA%\DingTalk\data\*.db` | 【数据-禁清】 | 会话数据库 | 高 | 多来源一致 |
| `%APPDATA%\DingTalk\<id>_v2\DBFiles`、`Storage`、`DB` | 【数据-禁清】 | 加密会话数据库 | 高 | 多来源一致 |

---

## 4. 飞书 / Lark

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\LarkShell\<id>\Cache` | 【缓存-可清】 | 图片/头像/网页资源缓存 | 高 | 飞书官方帮助（LarkShell 说明）+ 社区 |
| `%APPDATA%\LarkShell\<id>\Code Cache` | 【缓存-可清】 | JS 编译缓存 | 高 | 同上 |
| `%APPDATA%\LarkShell\<id>\GPUCache`、`DawnCache`、`GraphiteDawnCache` | 【缓存-可清】 | 图形缓存 | 高 | 同上 |
| `%APPDATA%\LarkShell\<id>\blob_storage` | 【缓存-可清】 | 二进制临时存储 | 中 | 社区 |
| `%APPDATA%\LarkShell\<id>\Service Worker`、`ScriptCache` | 【缓存-可清】 | 离线/后台缓存 | 中 | 社区 |
| `%APPDATA%\LarkShell\<id>\Local Storage`、`Session Storage` | 【数据-禁清】 | 登录状态/界面设置 | 高 | 飞书官方帮助明确警告 |
| `%APPDATA%\LarkShell\<id>\IndexedDB` | 【数据-禁清】 | 结构化本地库（消息标记/状态） | 高 | 飞书官方帮助明确警告 |
| `%APPDATA%\LarkShell\sdk_storage` | 【混合-小心】 | SDK 数据；官方仅在排障时建议整体删除（需重新登录）| 高 | 飞书官方帮助 |
| `%LOCALAPPDATA%\Feishu` | 【数据-禁清】 | 安装目录（官方白名单路径） | 高 | 飞书官方帮助 |
| `%LOCALAPPDATA%\Lark\SDK\` | 【混合-小心】 | 接收/导出文件的本地缓存（含会议录制、附件）——可能含用户需要保留的文件 | 中 | 第三方整理文章 |

> 官方来源：飞书帮助中心《下载飞书后无法登录怎么办》指示删除 `%appdata%\LarkShell\sdk_storage`（并备份 `log`）；同文警告删 `Local Storage`/`IndexedDB` 会要求重新登录、可能丢本地草稿。
> 相关官方文档：《消息存储常见问题》确认**聊天记录存储在云端**，本地仅是缓存/状态。

---

## 5. QQ (NT 版)

旧版根目录：`%USERPROFILE%\Documents\Tencent Files\<QQ号>\`
新版（NT，Electron）数据位置更分散。

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `...\Tencent Files\<QQ号>\FileRecv` | 【数据-禁清】（可迁走） | 接收文件（压缩包/文档/安装包）——用户数据，建议迁移非删除 | 高 | 腾讯云开发者社区 |
| `...\Tencent Files\<QQ号>\FileRecv\MobileFile` | 【数据-禁清】 | 手机传入文件 | 中 | 腾讯云开发者社区 |
| `...\Tencent Files\<QQ号>\Image`（含 `C2C`/`Group`/`Group2`） | 【缓存-可清】 | 图片缩略图与原图混放；删后可从云端重拉 | 中 | 多方一致 |
| `...\Tencent Files\<QQ号>\Video` | 【缓存-可清】 | 缓存短视频 | 中 | 多方一致 |
| `...\Tencent Files\<QQ号>\nt_qq\nt_temp` | 【缓存-可清】 | NT 临时目录（应用内清缓存不清此处） | 中 | 火绒论坛讨论 |
| `...\Tencent Files\<QQ号>\nt_qq\nt_data\Pic` / `Video` / `File` | 【缓存-可清】 | 按 年-月 存放的聊天媒体缓存 | 中 | CSDN / 知乎实测 |
| `...\Tencent Files\<QQ号>\nt_qq\nt_db`（`nt_msg.db`、`rich_media.db`、`files_in_chat.db`、`group_info.db`…） | 【数据-禁清】 | **聊天记录数据库本体** | 高 | 腾讯云开发者社区 + 实测 |
| `...\Tencent Files\<QQ号>\Msg3.0.db` | 【数据-禁清】 | 旧版聊天记录本体 | 高 | 腾讯云开发者社区 |
| `%APPDATA%\Tencent\QQ\<一串字符>` | 【数据-禁清】 | 新路径的核心配置（不以 QQ 号命名）| 中 | 搜狐整理文章 |
| `%LOCALAPPDATA%\Tencent\QQ\logs`、`temp` | 【缓存-可清】 | 日志与临时文件 | 中 | 搜狐整理文章 |
| `C:\Users\Public\Documents\Tencent\QQ\UserDataInfo.ini` | 【数据-禁清】 | 记录聊天记录存储路径（全用户共用）| 高 | tjxblog |

> 注意 NT 版**目前无法自定义聊天记录路径**，沿用旧版路径设定；`nt_db` 下数据库为 SQLite 头部但被加密，无法直接读取。

---

## 6. Telegram Desktop

安装版根目录：`%APPDATA%\Telegram Desktop\`（Store 版位于 `%LOCALAPPDATA%\Packages\...` 容器内）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Telegram Desktop\tdata\user_data` | 【缓存-可清】 | 媒体/图片/视频缓存 | 中 | 官方「存储管理」+ 社区 |
| `%APPDATA%\Telegram Desktop\tdata\user_data\cache` | 【缓存-可清】 | 缓存子目录 | 中 | 官方「存储管理」+ 社区 |
| `%APPDATA%\Telegram Desktop\tdata`（整体） | 【数据-禁清】 | 含登录会话、设置、本地索引数据库 | 中 | 社区（删后需重新登录、重新拉历史）|

> 建议：优先用客户端内 **设置 → 高级 → 管理本地存储 → 清理缓存**，让 Telegram 自身规则处理临时数据；媒体存云端可重下。

---

## 7. Discord

根目录：`%APPDATA%\discord\`

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\discord\Cache` | 【缓存-可清】 | 图片/头像/附件/GIF 预览 | 高 | 官方「清除缓存」+ 多方一致 |
| `%APPDATA%\discord\Code Cache` | 【缓存-可清】 | 应用代码编译缓存 | 高 | 多方一致 |
| `%APPDATA%\discord\GPUCache` | 【缓存-可清】 | GPU 着色器缓存 | 高 | 多方一致 |
| `%APPDATA%\discord\Local Storage`、`Session Storage` | 【数据-禁清】 | 登录会话/本地偏好（删后登出）| 高 | 多方一致 |
| `%APPDATA%\discord\settings.json` | 【数据-禁清】 | 应用设置 | 高 | 多方一致 |

> 建议优先用 Discord 内置 **设置 → 高级 → 清除缓存**（安全）。

---

## 8. Slack

根目录：`%APPDATA%\Slack\`（Electron/CEF 布局）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Slack\Cache\Cache_Data` | 【缓存-可清】 | 缓存文件（data_0/1/2 格式）| 高 | MoscaDotTo/Winapp2 #813 + 取证资料 |
| `%APPDATA%\Slack\Service Worker\CacheStorage` | 【缓存-可清】 | **常见巨大缓存（可达 8GB）** | 高 | MoscaDotTo/Winapp2 #813 |
| `%APPDATA%\Slack\logs` | 【缓存-可清】 | 日志 | 中 | 取证资料 |
| `%APPDATA%\Slack\Code Cache`、`GPUCache` | 【缓存-可清】 | 代码/图形缓存 | 中 | Electron 通用语义 |
| `%APPDATA%\Slack\Network\Cookies` | 【数据-禁清】 | Cookies（DPAPI 加密，含会话）| 高 | 安全研究（tw1sm.io）|
| `%APPDATA%\Slack\Local Storage\leveldb` | 【数据-禁清】 | 本地存储（含 token）| 高 | 取证资料 |
| `%APPDATA%\Slack\IndexedDB\https_app.slack.com_0.indexeddb.leveldb` | 【数据-禁清】 | 工作区状态/缓存消息 | 高 | 取证资料 |
| `%APPDATA%\Slack\storage\root-state.json` | 【数据-禁清】 | UI 设置、已登录工作区、下载记录 | 高 | tw1sm.io |

> 官方菜单 **Help → Troubleshooting → Clear Cache and Restart** 清 cache/indexedDB/serviceWorkers，但**不清 Cookies / Local Storage**。

---

## 9. Microsoft Teams

### 9.1 经典版 Classic Teams

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Microsoft\Teams\Cache` | 【缓存-可清】 | 缓存 | 高 | blakedrumm/Clear-TeamsCache |
| `%APPDATA%\Microsoft\Teams\Code Cache`、`GPUCache` | 【缓存-可清】 | 代码/图形缓存 | 高 | 同上 |
| `%APPDATA%\Microsoft\Teams\logs` | 【缓存-可清】 | 日志 | 高 | 同上 |
| `%APPDATA%\Microsoft\Teams\IndexedDB`、`Local Storage` | 【数据-禁清】 | 登录会话/本地库 | 中 | Electron 通用语义 |

### 9.2 新版 Teams

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%LOCALAPPDATA%\Packages\MSTeams_8wekyb3d8bbwe\LocalCache\Microsoft\MSTeams\*Cache*` | 【缓存-可清】 | 缓存 | 高 | blakedrumm/Clear-TeamsCache |
| `...\MSTeams\logs` | 【缓存-可清】 | 日志 | 高 | 同上 |
| `...\MSTeams\EBWebView\*`（Cookies/Local Storage）| 【数据-禁清】 | 登录态 | 中 | 通用语义 |

> 权威工具：`blakedrumm/Clear-TeamsCache`（PowerShell）明确针对上述两处缓存根目录。**推荐用 Teams 内置清除缓存或该脚本**。

---

## 10. 浏览器

### 10.1 Chrome

根：`%LOCALAPPDATA%\Google\Chrome\User Data\<Profile>\`

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `...\Cache`、`Code Cache`、`GPUCache` | 【缓存-可清】 | 缓存图片/文件 | 高 | Google 官方说明 |
| `...\Service Worker\CacheStorage` | 【缓存-可清】 | PWA 缓存 | 高 | Electron/CEF 通用语义 |
| `...\Network\Cookies` | 【数据-禁清】 | Cookies（删=登出）| 高 | Google 官方说明 |
| `...\Login Data`、`Login Data For Account` | 【数据-禁清】 | 保存的密码 | 高 | Google 官方说明 |
| `...\History` | 【数据-禁清】 | 历史记录 | 高 | Google 官方说明 |
| `...\Bookmarks` | 【数据-禁清】 | 书签 | 高 | Google 官方说明 |
| `...\IndexedDB`、`Local Storage`、`Session Storage` | 【数据-禁清】 | 站点本地数据（含本地草稿）| 高 | Google 官方说明 |

### 10.2 Edge

根：`%LOCALAPPDATA%\Microsoft\Edge\User Data\<Profile>\`，目录名与 Chrome 一致（同上判据）。

### 10.3 Firefox（双位置）

主配置文件（个人数据）：`%APPDATA%\Mozilla\Firefox\Profiles\<profile>\`
磁盘缓存（临时）：`%LOCALAPPDATA%\Mozilla\Firefox\Profiles\<profile>\`

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%LOCALAPPDATA%\Mozilla\Firefox\Profiles\<profile>\cache2` | 【缓存-可清】 | 磁盘缓存 | 高 | Mozilla 官方支持 |
| `%APPDATA%\...\<profile>\cookies.sqlite` | 【数据-禁清】 | Cookies | 高 | Mozilla 官方支持 |
| `%APPDATA%\...\<profile>\logins.json` + `key4.db` | 【数据-禁清】 | 登录凭据 | 高 | Mozilla 官方支持 |
| `%APPDATA%\...\<profile>\places.sqlite` | 【数据-禁清】 | 历史/书签 | 高 | Mozilla 官方支持 |
| `%APPDATA%\...\<profile>\bookmarkbackups` | 【数据-禁清】 | 书签备份 | 中 | Mozilla 官方支持 |

> 建议用 `about:support` → 配置文件目录 定位活动配置文件。

---

## 11. Claude Code / Claude Desktop

### 11.1 Claude Desktop

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Claude\Cache`、`Code Cache`、`GPUCache` | 【缓存-可清】 | Electron 缓存 | 中 | Electron 通用语义 |
| `%APPDATA%\Claude\logs` | 【缓存-可清】 | 日志 | 中 | Electron 通用语义 |
| `%APPDATA%\Claude\claude_desktop_config.json` | 【数据-禁清】 | MCP/应用配置 | 高 | 官方文档 |
| `%LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\Claude\claude_desktop_config.json` | 【数据-禁清】 | MSIX 打包版配置 | 中 | GitHub issue #26073 |

### 11.2 Claude Code (CLI)

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%USERPROFILE%\.claude\logs`、各类缓存 | 【缓存-可清】 | 日志/缓存 | 中 | 目录名语义 + 社区 |
| `%USERPROFILE%\.claude.json` | 【数据-禁清】 | 会话/项目配置与状态 | 高 | 社区一致 |
| `%USERPROFILE%\.claude\`（含凭据、settings、projects）| 【数据-禁清】 | 账号凭据/设置/项目历史 | 高 | 社区一致 |

> Claude Code 凭据若使用 OAuth 存于 `~/.claude/`；**切勿输出其值**。清理仅限 `logs`/缓存。

---

## 12. ChatGPT Desktop (+ Codex CLI)

### 12.1 ChatGPT Desktop（Microsoft Store 版）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%LOCALAPPDATA%\Packages\OpenAI.ChatGPT-Desktop_8wekyb3d8bbwe\...`（缓存/日志子项）| 【缓存-可清】 | 缓存/登录态容器 | 中 | filepathgeek |
| `%LOCALAPPDATA%\Packages\OpenAI.ChatGPT-Desktop_2p2nqsd0c76g0` | 【缓存-可清】 | 本地设置/缓存 | 中 | mole.fit |

> **聊天记录在 OpenAI 云端**，本地删缓存不会删会话；但删除整个容器须重新登录。推荐用 **设置 → 应用 → ChatGPT → 高级选项 → 重置**。

### 12.2 Codex CLI

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%USERPROFILE%\.codex\` 内日志/缓存子项 | 【缓存-可清】 | 运行时缓存 | 低 | GitHub issue 语义 |
| `%USERPROFILE%\.codex\`（config、auth、sessions）| 【数据-禁清】 | 配置与登录凭据 | 高 | GitHub issues #33397/#33516（用户为排障才整体删除）|
| `%LOCALAPPDATA%\OpenAI`（`OpenAI.Codex_...` 包数据缓存）| 【混合-小心】 | 运行时/启动器路径 + 缓存 | 低 | GitHub issue #33397 |

> 注意：`%LOCALAPPDATA%\OpenAI` 在部分版本仅存启动器缓存，可重建；但个别 issue 显示删除会影响运行。**保守做法：只清日志，不动凭据目录**。

---

## 13. GitHub Copilot

（作为 VS Code / Visual Studio 扩展存在）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Code\User\globalStorage\github.copilot-chat` | 【缓存-可清】 | Copilot Chat 缓存（排障可删，需重新登录）| 高 | GitHub community discussion #156686 |
| `%USERPROFILE%\.copilot\logs` | 【缓存-可清】 | CLI 诊断日志（>1 周可清）| 高 | Kudu cleaner |
| `%APPDATA%\Code\logs` | 【缓存-可清】 | 扩展日志 | 高 | GitHub Docs（查看日志）|
| `%APPDATA%\Code\User\workspaceStorage\<id>\chatSessions` | 【数据-禁清】 | **聊天记录本体** | 高 | GitHub community #152490 |
| `%USERPROFILE%\.copilot\session-state\<id>\events.jsonl` | 【数据-禁清】 | CLI 会话历史 | 高 | Kibble Blog |
| `%APPDATA%\Code\User\globalStorage\state.vscdb` | 【数据-禁清】 | 全局状态 DB（含凭据）| 高 | 社区一致 |

> VS Code 用户数据根 `%APPDATA%\Code\User`（Insiders 为 `Code - Insiders`；便携版在 `$VSCODE_PORTABLE/user-data`）。

---

## 14. Cursor

根：`%APPDATA%\Cursor\`（VS Code 派生）

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Cursor\Cache`、`Code Cache`、`GPUCache`、`CachedData` | 【缓存-可清】 | Electron 缓存 | 高 | VS Code issue #183344（同类缓存目录）|
| `%APPDATA%\Cursor\logs` | 【缓存-可清】 | 日志 | 高 | VS Code issue #183344 |
| `%APPDATA%\Cursor\User\globalStorage\state.vscdb` | 【数据-禁清】 | 聊天历史/编辑器偏好/大量本地状态 | 高 | vibe-replay 分析 |
| `%USERPROFILE%\.cursor\projects\*\agent-transcripts\*.jsonl` | 【数据-禁清】 | 可读的对话记录 | 高 | vibe-replay 分析 |
| `%USERPROFILE%\.cursor\chats` | 【数据-禁清】 | 会话 | 中 | vibe-replay 分析 |
| `%APPDATA%\Cursor\User\settings.json`、`workspaceStorage` | 【数据-禁清】 | 设置/工作区状态 | 中 | 通用语义 |

> 可清缓存目录（与 VS Code 同类）：`Cache`、`CachedData`、`Code Cache`、`GPUCache`、`logs`。

---

## 15. Windsurf

（Codeium → 现 Cognition/Devin Desktop 品牌）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Windsurf\Cache\Cache_Data` | 【缓存-可清】 | HTTP 缓存 | 高 | Kudu Windsurf cleaner |
| `%APPDATA%\Windsurf\CachedData` | 【缓存-可清】 | V8 字节码缓存 | 高 | Kudu cleaner |
| `%APPDATA%\Windsurf\CachedExtensions` | 【缓存-可清】 | 扩展产物缓存 | 高 | Kudu cleaner |
| `%APPDATA%\Windsurf\logs` | 【缓存-可清】 | 日志 | 高 | Kudu cleaner |
| `%APPDATA%\Windsurf\Code Cache`、`GPUCache`、`DawnGraphiteCache`、`DawnWebGPUCache` | 【缓存-可清】 | 图形/代码缓存 | 中 | DoubleAgent |
| `%APPDATA%\Windsurf\User\globalStorage\state.vscdb` | 【数据-禁清】 | 含 `windsurfAuthStatus`（apiKey/email）与聊天视图状态 | 高 | DoubleAgent（codenotch/cockpit-tools）|
| `%USERPROFILE%\.codeium\windsurf\cascade` | 【数据-禁清】 | **对话历史与本地设置**（删=重置）| 高 | 官方 troubleshooting / Mole |
| `%USERPROFILE%\.codeium\windsurf\mcp_config.json` | 【数据-禁清】 | MCP 配置 | 高 | DoubleAgent |
| `%USERPROFILE%\.windsurf` | 【数据-禁清】 | 扩展与编辑器配置 | 中 | Mole |

> 排除项：`.codeium/windsurf/bin`、`.codeium/ws-browser`、`.windsurf/extensions`、`.devin/extensions` 不应清理。深度清理**不触碰** `cascade`。

---

## 16. Ollama

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%USERPROFILE%\.ollama\models\blobs` | 【数据-禁清】 | 模型权重（内容寻址，整体迁移不可拆分）| 高 | 官方文档 / llmconfigurator |
| `%USERPROFILE%\.ollama\models\manifests` | 【数据-禁清】 | 指向 blobs 的清单 | 高 | 官方文档 |
| `%USERPROFILE%\.ollama\models`（整体） | 【数据-禁清】 | 模型库（用 `OLLAMA_MODELS` 迁移）| 高 | 官方文档 |
| `%LOCALAPPDATA%\Programs\Ollama` | 【数据-禁清】 | 程序本体（约 4GB）| 中 | llmconfigurator |

> **无「可随意清的缓存」概念**——删模型=重新下载数十 GB。清理应通过 `ollama rm <model>` 精确删除不用模型。

---

## 17. LM Studio

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\LM Studio` | 【缓存-可清】 | 应用状态与缓存（可安全删除以重置）| 高 | mole.fit |
| `%LOCALAPPDATA%\lm-studio-updater` | 【缓存-可清】 | 下载的更新安装包 | 高 | mole.fit |
| `%USERPROFILE%\.lmstudio\models` | 【数据-禁清】 | 下载的模型（可能几十 GB）| 高 | 官方设置 / mole.fit |
| `%USERPROFILE%\.lmstudio\`（runtimes、settings）| 【数据-禁清】 | 运行时与设置 | 高 | mole.fit |
| `%USERPROFILE%\.cache\lm-studio\models` | 【数据-禁清】 | 旧版模型目录 | 中 | getllmcleaner / 社区 |
| `%USERPROFILE%\.lmstudio-home-pointer` | 【数据-禁清】 | 记录数据目录位置的小文件 | 高 | mole.fit |

> 会话缓存可清理（见 `[cleanup] session_cache_max_gb`），但模型目录**整体迁移不可拆**。

---

## 18. ComfyUI

（便携版根：`...\ComfyUI_windows_portable\ComfyUI\`）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `ComfyUI\models` | 【数据-禁清】 | 全部模型权重（checkpoints/LoRA/VAE…）| 高 | 官方 wiki |
| `ComfyUI\output` | 【数据-禁清】（可迁走）| 生成的图片/视频——用户作品 | 高 | 官方 wiki |
| `ComfyUI\temp` | 【缓存-可清】 | 预览临时图（重启自动删）| 高 | GitHub issue #7739 |
| `%LOCALAPPDATA%\Temp`（PreviewImage 落盘）| 【缓存-可清】 | 预览图会落到此且不自动清（桌面版）| 中 | GitHub issue #7739 |
| `ComfyUI\custom_nodes` | 【数据-禁清】 | 安装的插件 | 中 | 通用语义 |
| `extra_model_paths.yaml` | 【数据-禁清】 | 模型路径配置 | 中 | 社区 |

---

## 19. Stable Diffusion WebUI

（A1111，根：`stable-diffusion-webui\`）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `stable-diffusion-webui\models`（`Stable-diffusion`、`Lora`、`VAE`、`ESRGAN`…）| 【数据-禁清】 | 模型权重 | 高 | 社区一致 |
| `stable-diffusion-webui\outputs` | 【数据-禁清】（可迁走）| 生成作品 | 高 | 通用语义 |
| `stable-diffusion-webui\outputs\img2img-images` 等临时输出 | 【混合-小心】 | 含临时与成品混放 | 中 | 通用语义 |
| `stable-diffusion-webui\embeddings` | 【数据-禁清】 | 嵌入文件 | 中 | 社区一致 |
| `...\tmp`、`__pycache__` | 【缓存-可清】 | 临时/编译缓存 | 中 | Python 通用语义 |

> 模型路径由 `modules/paths_internal.py` 配置，可指向他处。

---

## 20. Continue.dev

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%USERPROFILE%\.continue\`（缓存子项、索引）| 【缓存-可清】 | 扩展缓存/索引 | 中 | 官方文档 + 社区 |
| `%USERPROFILE%\.continue\config.yaml`（或遗留 `config.json`）| 【数据-禁清】 | 模型/规则/上下文提供者配置 | 高 | 官方文档 |
| 项目内 `.continue\`（rules/tools）| 【数据-禁清】 | 项目级配置 | 中 | 官方文档 |

> 注意：Continue.dev 已被 Cursor 收购（2026），仓库转为只读；本地 `config.yaml` 不受云端删除影响。

---

## 21. Cline

（VS Code 扩展，ID `saoudrizwan.claude-dev`）

| 目录 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%APPDATA%\Code\User\globalStorage\saoudrizwan.claude-dev\cache` | 【缓存-可清】 | 扩展缓存 | 中 | VS Code globalStorage 语义 |
| `%APPDATA%\Code\User\globalStorage\saoudrizwan.claude-dev\`（settings、taskHistory、checkpoints、任务 DB）| 【数据-禁清】 | **任务历史/检查点/设置** | 高 | Fastio（Cline 数据在 globalStorage）|
| `%APPDATA%\Code\User\globalStorage\saoudrizwan.claude-dev\` 内 `secrets`（API Key）| 【数据-禁清】 | 凭据（勿读勿输出）| 高 | Cline discussion #2550 |
| 项目内 `.clinerules` | 【数据-禁清】 | 自定义规则 | 中 | 官方文档 |

> Cline 状态依赖 VS Code `globalStorage`/`secrets`；**清理须保留 settings/taskHistory**。

---

## 22. Aider

（所有平台统一用 `%USERPROFILE%`）

| 目录/文件 | 判据 | 说明 | 置信度 | 来源 |
|---|---|---|---|---|
| `%USERPROFILE%\.aider\caches` | 【缓存-可清】 | 版本检查、模型价格、OpenRouter 列表、/help 向量库等 | 高 | Agent Safehouse 分析 |
| `%USERPROFILE%\.aider\analytics.json` | 【缓存-可清】 | 分析 UUID/opt-in 状态 | 中 | Agent Safehouse |
| `%USERPROFILE%\.aider\oauth-keys.env` | 【数据-禁清】 | OAuth 获取的 API Key | 高 | Agent Safehouse |
| `%USERPROFILE%\.aider.conf.yml` | 【数据-禁清】 | 全局配置（可能含 OpenAI/Anthropic Key）| 高 | 官方文档 |
| `%USERPROFILE%\.env` | 【数据-禁清】 | 全局环境文件（含 Key）| 高 | Agent Safehouse |
| `%USERPROFILE%\.aider\installs.json` | 【数据-禁清】 | 首运行版本跟踪 | 低 | Agent Safehouse |
| 项目内 `.aider.input.history`、`.aider.chat.history.md`、`.aider.llm.history` | 【数据-禁清】 | 会话历史 | 高 | 官方文档 |

---

## 附：通用规则与工具建议

1. **优先用应用内置清理**：微信/企业微信/QQ/钉钉/Telegram/Discord/Slack/Teams/飞书均有「清理缓存」入口，最安全。
2. **可复用缓存目录模式**（Electron/CEF 应用通用，安全可清）：
   `Cache`、`Cache_Data`、`Code Cache`、`GPUCache`、`DawnCache`、`DawnGraphiteCache`、`CachedData`、`CachedExtensions`、`CachedExtensionVSIXs`、`logs`、`*_temp`。
3. **禁清模式**：`*.db`、`*.sqlite`、`state.vscdb`、`Cookies`、`Login Data`、`Local Storage`、`Session Storage`、`IndexedDB`、`settings*.json`、`*config*.json/yml`、`.env`、`*keys*`、`models`、`output`、对话历史目录。
4. **混合目录务必逐项判断**——不要整目录删除（尤其 `FileStorage`、`msg`、`WxWork\Cache`、`nt_qq`、`n_user_data`）。
5. **权威规则来源**（供清理工具复用）：
   - `winapp2.ini`（社区规则，注意 Slack 尚无条目，见 issue #813）
   - BleachBit、CCleaner、Wise Care 365、Dism++、火绒（`bbs.huorong.cn`）
   - `blakedrumm/Clear-TeamsCache`（Teams 专用）
   - GitHub issue/官方帮助文档（各应用已在表内标注）
6. **未找到权威来源时的推断标注**：本表凡标「低/中置信度」的路径均以**目录名语义**推断，未查到官方或权威清理工具规则，请以实测为准。
7. **安全**：任何 `*key*`/`token`/`.env` 文件仅识别、不读取、不输出其内容。

---

*报告生成日期：2026-12-09 · 仅网络调研、未改动本机任何文件*
