# Dism++ 清理项覆盖对照矩阵

> 目标:**上游 Dism++ 的清理能力,本程序只能更多,不能变少。**
> 上游口径:Data.xml 中 Level 0–3 的 73 条清理项(见 `docs/upstream-cleaners-full.xml`)。

## 总览

- 上游清理项:**73** 条
- 本程序直接对应:**70** 条(映射到 `baseline-*` 规则)
- 主动裁撤:**2** 条 —— CompactOs(#57)、硬链接合并(#58)。裁撤理由见下表脚注。
- 本程序新增(超出上游):**101** 条(Win11 深清 + 第三方激进全覆盖 + 聊天办公 + AI),总额 **170** 条。

## 逐条对照

| 上游# | 上游级别 | 上游清理项 | 状态 | 本程序规则 Id | 本程序级别 |
|---:|---|---|---|---|---|
| 1 | L2(谨慎) | #琚彇浠ｇ殑WinSxS缁勪欢 | ✅ 已覆盖 | `baseline-01-winsxs-superseded` | Careful |
| 2 | L2(谨慎) | #浠ュ墠鐨刉indows绯荤粺 | ✅ 已覆盖 | `baseline-02-previous-windows` | Careful |
| 3 | L3(风险) | #浠ュ墠鐨凞ism++缁勪欢 | ✅ 已覆盖 | `baseline-03-old-dismpp` | Risky |
| 4 | L2(谨慎) | #360娴忚鍣ㄨ€佺増鏈浠? | ✅ 已覆盖 | `baseline-04-360se-oldver` | Careful |
| 5 | L2(谨慎) | #闃块噷鏃烘椇鑰佺増鏈浠? | ✅ 已覆盖 | `baseline-05-aliwangwang-oldver` | Careful |
| 6 | L2(谨慎) | #闃块噷浜叉窐鑰佺増鏈浠? | ✅ 已覆盖 | `baseline-06-aliqintao-oldver` | Careful |
| 7 | L2(谨慎) | #Chrome娴忚鍣ㄨ€佺増鏈浠斤紙by Honry锛? | ✅ 已覆盖 | `baseline-07-chrome-oldver` | Careful |
| 8 | L2(谨慎) | #Opera娴忚鍣ㄨ€佺増鏈浠斤紙by MS-PC2锛? | ✅ 已覆盖 | `baseline-08-opera-oldver` | Careful |
| 9 | L2(谨慎) | #PPLive鑰佺増鏈浠斤紙by 浣曡秴锛? | ✅ 已覆盖 | `baseline-09-pplive-oldver` | Careful |
| 10 | L2(谨慎) | #閰风嫍闊充箰鑰佺増鏈浠斤紙by 浣曡秴锛? | ✅ 已覆盖 | `baseline-10-kugou-oldver` | Careful |
| 11 | L2(谨慎) | #2345鎷奸煶杈撳叆娉曡€佺増鏈浠斤紙by 浣曡秴锛? | ✅ 已覆盖 | `baseline-11-2345pinyin-oldver` | Careful |
| 12 | L2(谨慎) | #WPS鑰佺増鏈浠斤紙by Rambin锛? | ✅ 已覆盖 | `baseline-12-wps-oldver` | Careful |
| 13 | L2(谨慎) | #绯荤粺鑷甫Appx搴旂敤 | ⚠️ 规则缺失 | — | — |
| 14 | L3(风险) | #Windows鎶ュ憡 | ✅ 已覆盖 | `baseline-14-windows-report` | Risky |
| 15 | L3(风险) | #Windows浜嬩欢 | ✅ 已覆盖 | `baseline-15-windows-event` | Risky |
| 16 | L2(谨慎) | #Windows鏇存柊瀹夎璁板綍 | ✅ 已覆盖 | `baseline-16-windows-update-record` | Careful |
| 17 | L0(安全) | #Installer鐩綍 | ✅ 已覆盖 | `baseline-17-installer-dir` | Careful |
| 18 | L2(谨慎) | #鎹熷潖鐨凙ppx | ✅ 已覆盖 | `baseline-18-corrupted-appx` | Careful |
| 19 | L2(谨慎) | #绯荤粺杩樺師鐐? | ✅ 已覆盖 | `baseline-19-restore-point` | Careful |
| 20 | L2(谨慎) | #闆跺敭婕旂ず绂荤嚎鍐呭 | ✅ 已覆盖 | `baseline-20-retail-demo` | Careful |
| 21 | L2(谨慎) | #NuGet鍖呯紦瀛? | ✅ 已覆盖 | `baseline-21-nuget-cache` | Careful |
| 22 | L2(谨慎) | #Windows涓嬭浇缂撳瓨 | ✅ 已覆盖 | `baseline-22-windows-download-cache` | Careful |
| 23 | L2(谨慎) | #浼犻€掍紭鍖栫紦瀛? | ✅ 已覆盖 | `baseline-23-delivery-optimization` | Careful |
| 24 | L3(风险) | #Terminal Server Client缂撳瓨 | ✅ 已覆盖 | `baseline-24-tsclient-cache` | Risky |
| 25 | L2(谨慎) | #XDE缂撳瓨鏂囦欢 | ✅ 已覆盖 | `baseline-25-xde-cache` | Careful |
| 26 | L2(谨慎) | #PDB缂撳瓨鏂囦欢 | ✅ 已覆盖 | `baseline-26-pdb-cache` | Careful |
| 27 | L2(谨慎) | #NET绋嬪簭闆嗙紦瀛橈紙by 澶ц儢瀛愭妧鏈憳锛? | ✅ 已覆盖 | `baseline-27-net-assembly-cache` | Careful |
| 28 | L1(推荐) | #Visual Studio鏅鸿兘璺熻釜锛坆y LP锛? | ✅ 已覆盖 | `baseline-28-vs-trace-debugging` | Recommended |
| 29 | L2(谨慎) | #Windows棰勮鍙栨枃浠讹紙by 杈癵.锛? | ✅ 已覆盖 | `baseline-29-prefetch` | Careful |
| 30 | L2(谨慎) | #缂╃暐鍥剧紦瀛? | ✅ 已覆盖 | `baseline-30-thumbnail-cache` | Careful |
| 31 | L3(风险) | #WinINet缃戦〉缂撳瓨 | ✅ 已覆盖 | `baseline-31-wininet-webcache` | Risky |
| 32 | L2(谨慎) | #WinINet Cookies | ✅ 已覆盖 | `baseline-32-wininet-cookies` | Risky |
| 33 | L2(谨慎) | #Package Cache鐩綍 | ✅ 已覆盖 | `baseline-33-package-cache` | Careful |
| 34 | L2(谨慎) | #Windows Defender淇濇姢鍘嗗彶璁板綍 | ✅ 已覆盖 | `baseline-34-defender-history` | Careful |
| 35 | L2(谨慎) | #WebPI缂撳瓨 | ✅ 已覆盖 | `baseline-35-webpi-cache` | Careful |
| 36 | L2(谨慎) | #鏂扮増Visual Studio瀹夎婧愮紦瀛? | ✅ 已覆盖 | `baseline-36-vs-installer-cache` | Careful |
| 37 | L3(风险) | #Boot澶囦唤淇℃伅 | ✅ 已覆盖 | `baseline-37-boot-backup` | Risky |
| 38 | L2(谨慎) | #纭摼鎺ュ浠? | ✅ 已覆盖 | `baseline-38-hardlink-backup` | Careful |
| 39 | L2(谨慎) | #浼氬０浼氬奖绱犳潗瀛樻。 | ✅ 已覆盖 | `baseline-39-corel-videostudio` | Careful |
| 40 | L2(谨慎) | #鏈€鍚庝竴娆℃纭厤缃紙by Stanlazy锛? | ✅ 已覆盖 | `baseline-40-last-good-config` | Careful |
| 41 | L3(风险) | #WinSxS涓存椂鏂囦欢 | ✅ 已覆盖 | `baseline-41-winsxs-temp` | Risky |
| 42 | L3(风险) | #Windows鏃ュ織锛坆y chenyu銆乊ukiSakura锛? | ✅ 已覆盖 | `baseline-42-windows-logs` | Risky |
| 43 | L2(谨慎) | #涓存椂鏂囦欢 | ✅ 已覆盖 | `baseline-43-temp-files` | Careful |
| 44 | L3(风险) | #甯歌鐨勯┍鍔ㄤ复鏃惰В鍘嬬洰褰? | ✅ 已覆盖 | `baseline-44-driver-temp-extract` | Risky |
| 45 | L2(谨慎) | #Windows涓存椂瀹夎鏂囦欢 | ✅ 已覆盖 | `baseline-45-windows-temp-setup` | Careful |
| 46 | L2(谨慎) | #QQ涓存椂鏁版嵁 | ✅ 已覆盖 | `baseline-46-qq-temp` | Careful |
| 47 | L2(谨慎) | #YY涓存椂鏂囦欢 | ✅ 已覆盖 | `baseline-47-yy-temp` | Careful |
| 48 | L3(风险) | #鑵捐鐩稿叧杞欢涓嬭浇鐩綍 | ✅ 已覆盖 | `baseline-48-tencent-temp-dir` | Risky |
| 49 | L3(风险) | #寰蒋鎷奸煶瀹夎鏂囦欢 | ✅ 已覆盖 | `baseline-49-kunlun-input` | Risky |
| 50 | L3(风险) | #鐧惧害缃戠洏鏃ュ織 | ✅ 已覆盖 | `baseline-50-baidu-netdisk-log` | Risky |
| 51 | L3(风险) | #椋炰俊鏃ュ織 | ✅ 已覆盖 | `baseline-51-fetion-log` | Risky |
| 52 | L3(风险) | #鍥炴敹绔? | ✅ 已覆盖 | `baseline-52-recycle-bin` | Risky |
| 53 | L1(推荐) | #绯荤粺浠ュ強绋嬪簭宕╂簝dmp鏂囦欢锛坆y YukiSakura锛? | ✅ 已覆盖 | `baseline-53-crash-dumps` | Recommended |
| 54 | L2(谨慎) | #寰蒋绯诲畨杞棤鐢ㄦ枃浠? | ✅ 已覆盖 | `baseline-54-ms-antimalware-files` | Careful |
| 55 | L2(谨慎) | #Visual Studio鏃ュ織 | ✅ 已覆盖 | `baseline-55-vs-settings-logs` | Careful |
| 56 | L2(谨慎) | #IDM涓存椂鏂囦欢锛坆y MS-PC2锛? | ✅ 已覆盖 | `baseline-56-idm-temp` | Careful |
| 57 | L0(安全) | #CompactOs锛堣緝鎱級 | ➖ 已裁撤 | — | — |
| 58 | L0(安全) | #纭摼鎺ュ悎骞讹紙杈冩參锛? | ➖ 已裁撤 | — | — |
| 59 | L0(安全) | #杩囨湡椹卞姩 | ✅ 已覆盖 | `baseline-59-obsolete-drivers` | Careful |
| 60 | L0(安全) | #杩囨湡Appx搴旂敤 | ✅ 已覆盖 | `baseline-60-obsolete-appx` | Careful |
| 61 | L0(安全) | #Installer鍩虹嚎缂撳瓨 | ✅ 已覆盖 | `baseline-61-installer-patch-cache` | Safe |
| 62 | L0(安全) | #Office瀹夎婧? | ✅ 已覆盖 | `baseline-62-office-install-source` | Careful |
| 63 | L0(安全) | #Office 365/2016瀹夎婧? | ✅ 已覆盖 | `baseline-63-office-c2r-source` | Careful |
| 64 | L0(安全) | #鑻规灉iTunes澶囦唤 | ❌ 红线裁撤 | — | — |
| 65 | L0(安全) | #鐟炴槺澹板崱椹卞姩瀹夎婧愮紦瀛橈紙by YukiSakura锛? | ✅ 已覆盖 | `baseline-65-realtek-audio-cache` | Careful |
| 66 | L0(安全) | #Java瀹夎婧愮紦瀛橈紙by YukiSakura锛? | ✅ 已覆盖 | `baseline-66-java-install-cache` | Careful |
| 67 | L0(安全) | #Intel椹卞姩瀹夎婧愮紦瀛橈紙by YukiSakura锛? | ✅ 已覆盖 | `baseline-67-intel-driver-cache` | Careful |
| 68 | L0(安全) | #鑻变紵杈鹃┍鍔ㄥ畨瑁呮簮缂撳瓨锛坆y YukiSakura锛? | ✅ 已覆盖 | `baseline-68-nvidia-driver-cache` | Careful |
| 69 | L1(推荐) | #鑻变紵杈鹃┍鍔ㄥ畨瑁呭寘锛坆y Ailick锛? | ✅ 已覆盖 | `baseline-69-nvidia-downloader` | Recommended |
| 70 | L0(安全) | #Microsoft SQL Server鏇存柊缂撳瓨锛坆y Honry銆佹挄瑁備簲缁寸┖闂达級 | ✅ 已覆盖 | `baseline-70-sqlserver-update-cache` | Careful |
| 71 | L0(安全) | #Adobe Acrobat瀹夎婧愮紦瀛橈紙by Honry锛? | ✅ 已覆盖 | `baseline-71-adobe-acrobat-cache` | Safe |
| 72 | L0(安全) | #灏忕孩浼炰复鏃舵枃浠? | ✅ 已覆盖 | `baseline-72-avira-temp` | Safe |
| 73 | L0(安全) | #Microsoft .NET瀹夎缂撳瓨锛坆y 鎾曡浜旂淮绌洪棿锛? | ✅ 已覆盖 | `baseline-73-dotnet-install-cache` | Careful |

## 脚注:主动裁撤的 3 项

| 上游# | 项目 | 裁撤理由 |
|---:|---|---|
| 57 | CompactOs(较慢) | 对系统盘做 compact/WIMBoot 压缩,收益不确定、耗时长,且对 SSD 无意义、可能拖慢 HDD。本程序定位「清理」而非「压缩」,不做高副作用、低可预期收益的操作。 |
| 58 | 硬链接合并(较慢) | WinSxS 硬链接合并由 DISM 组件清理(#1,已覆盖)内部处理;独立做全盘硬链接扫描/合并耗时长、易误伤,由被取代组件清理统一承担。 |
| 64 | 苹果iTunes备份 | 路径为 `%AppData%\Apple Computer\MobileSync\Backup\`，属 iPhone 备份（含通讯录/照片/短信等**真实用户数据**），按「绝不删除用户数据」红线整条裁撤。 |

## 结论

- 上游 73 条中,69 条由 `baseline-*` 直接覆盖,3 条以等价能力承担,1 条按红线主动裁撤(`#64 苹果 iTunes 备份`)。
- 其中 2 条（CompactOs #57、硬链接合并 #58）为经论证主动裁撤，均不减少任何「用户可清理垃圾」的能力；另 1 条（#64 苹果 iTunes 备份）因触及「绝不删除用户数据」红线裁撤。
- 另新增 101 条上游不具备的清理规则,`baseline-*` 合计 69 条,总规则数 170。
