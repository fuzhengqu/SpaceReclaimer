# Dism++ Engine Functions → Official Microsoft API Reimplementation Plan (C#/.NET, WinUI 3)

**Scope note (read-only research).** This document is a design/research deliverable only. No files, registry keys, services, or system state were created or modified while producing it. Every recommendation below is grounded in an authoritative Microsoft source where one exists; where the authoritative source does not exist or could not be confirmed, that is stated explicitly rather than guessed.

**Target platform.** Windows 11 22H2 – 26H2 (client). Test box observed: `OsBuildNumber 26300`, build string `10.0.26100.1` (i.e. a Windows 11 24H2+/Insider-class client). Dism++ itself does **not** ship its engine source or `Data.xml` with the installer, so the 12 function names below are taken from the task list, not read from a local copy — this is a stated evidence gap.

**Method.** For each function we researched `learn.microsoft.com` directly (`websearch` was non-functional this session). Where a moniker matters, `?view=windows-11` or the current server moniker was used. Version-introduction markers below (e.g. "introduced in Windows 10 1607") come straight from the docs and are the basis for the 26H2 validity call.

---

## 0. Methodology, evidence grades, and caveats

| Evidence grade | Meaning |
|---|---|
| **A** | Directly documented on `learn.microsoft.com` with exact syntax. |
| **B** | Documented behavior, but the exact Dism++ *intent* (which specific items) is inferred. |
| **C** | No single authoritative page; assembled from multiple secondary/related docs. |
| **GAP** | Could not be authoritatively confirmed — flagged, not invented. |

**Cross-cutting facts confirmed from Microsoft docs (reused throughout):**

- **Never manually delete `C:\Windows\WinSxS`.** Documented: doing so breaks boot and updates. All component-store cleanup must go through DISM/servicing APIs. *(Grade A)*
- **`Dism.exe /online /Cleanup-Image /ResetBase` is irreversible for currently-installed updates**: after it runs, existing update packages can no longer be uninstalled; future updates are still uninstallable. Last reset is recorded at `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\LastResetBase_UTC`. `/ResetBase` can be combined with `/Defer` (Win10 1607+). *(Grade A)*
- **`Dism /Remove-Package` operates on `.cab` packages only**, not `.msu`. *(Grade A)*
- **`pnputil /delete-driver` requires Win10 1607+** and the driver-store INF is referenced by `oem#.inf`. *(Grade A)*
- **`vssadmin delete shadows` deletes only *client-accessible* shadow copies**; deletion is permanent and loses restore points that depend on the shadow. Non-client-accessible shadows require `diskshadow`. *(Grade A)*
- **`Delete-DeliveryOptimizationCache`** (DeliveryOptimization module) deletes cached DO files + persisted data; unpinned by default; `-IncludePinnedFiles -Force` for all; **"Deletion can't be undone"; must run elevated.** *(Grade A)*

**Global safety principle for the whole plan (mirrors the DISM/WinSxS guidance):** the safety boundary for every item is *"do not remove anything the OS may still need to (a) install a pending or future update, (b) uninstall/roll back a currently-installed update, (c) launch an installed app, or (d) repair itself."* Anything inside that boundary that we cannot bound by an official API is **not** deleted.

---

## 1. DismComponentCleanup — WinSxS / component store cleanup

**(a) Original semantics.** Collapses the Component Based Servicing (CBS) store: removes superseded (replaced) component versions, old service-pack leftovers, and stale manifests. Dism++ exposes "clean WinSxS" with an optional aggressive "ResetBase" mode.

**(b) Official Win11 22H2–26H2 interface.**
- Non-destructive superseded cleanup, **immediate** (no 30-day grace):
  ```
  Dism.exe /online /Cleanup-Image /StartComponentCleanup
  ```
- Analysis first (recommended before any deletion):
  ```
  Dism.exe /online /Cleanup-Image /AnalyzeComponentStore
  ```
- Scheduled task equivalent (has a **30-day grace window**, 1-hour runtime timeout, servicing-owned):
  ```
  schtasks.exe /Run /TN "\Microsoft\Windows\Servicing\StartComponentCleanup"
  ```
- Aggressive / irreversible mode (**candidate L3**):
  ```
  Dism.exe /online /Cleanup-Image /StartComponentCleanup /ResetBase
  ```
- Service-pack leftovers (legacy, still valid):
  ```
  Dism.exe /online /Cleanup-Image /SPSuperseded
  ```
- Disk Cleanup "Windows Update Cleanup" is the GUI equivalent of component cleanup.

**(c) Implementation notes / pitfalls.**
- Administrative elevation required. DISM servicing can take 10–60+ minutes; run on a background thread and stream progress (not parse-and-block on stdout).
- **Idempotent** — safe to run repeatedly; second run is near-no-op.
- **Never** touch `WinSxS` via the file system. Only through DISM.
- `/ResetBase` while an update is *pending reboot* can leave the box in a partially-serviced state; only run when servicing is idle and no update is pending.
- `/ResetBase` interacts with the Component Based Servicing stack; on failure use `/RestoreHealth` then retry.
- On 26H2 the commands are unchanged (the DISM `/Cleanup-Image` switch set has been stable since Win8.1 and the docs carry no deprecation).

**(d) Risk grade.**
- `/StartComponentCleanup` and `/SPSuperseded`: **L1** (reversible in the sense that nothing critical is lost; superseded components are, by definition, no longer referenced — but the space cannot be "given back").
- **`/ResetBase`: L3.** This is the classic default-unchecked, one-way door. It permanently removes the ability to uninstall already-installed updates. It must be a separate, explicitly-confirmed action, never bundled with routine cleanup.

**(e) C# invocation.** `System.Diagnostics.Process` → `%windir%\System32\Dism.exe` with `Verb="runas"` (or an already-elevated host), parse exit codes (`0` = success, `0x800f081f` = source missing, etc.). Prefer capturing and surfacing the DISM log (`/LogPath`). There is no managed API that calls the servicing engine without DISM; P/Invoke to CBS is unsupported/undocumented.

---

## 2. DismAppxsCleanup — Appx/UWP package cleanup

**(a) Original semantics.** Removes provisioned and/or installed Store (Appx/MSIX) packages, typically bloatware and per-user identical packages, and can strip them from the *provisioned* set so new users don't get them.

**(b) Official Win11 22H2–26H2 interface (PowerShell Appx module — current, not deprecated).**
- Enumerate installed (per current user): `Get-AppxPackage`
- Enumerate provisioned (machine image): `Get-AppxProvisionedPackage -Online`
- Remove installed for current user:
  ```
  Remove-AppxPackage -Package <PackageFullName>
  ```
- Remove for **all users**: `Remove-AppxPackage -Package <PFN> -AllUsers`
- Remove from the machine image (prevents re-provision for new users):
  ```
  Remove-AppxProvisionedPackage -Online -PackageName <PackageName>
  ```
- Reinstall (rollback): `Add-AppxPackage` / `Add-AppxProvisionedPackage`, or re-register from the Store.

**(c) Implementation notes / pitfalls.**
- **Do not remove system-critical frameworks** (`Microsoft.VCLibs`, `.NET Native Framework`, `Microsoft.UI.Xaml`, `Microsoft.WindowsAppRuntime.*`, `Microsoft.Services.Store.Engagement`, `Microsoft.NET.Native.Runtime.*`). Removal breaks other apps that depend on the framework. Only remove *leaf* apps.
- Removal is **mostly reversible** by reinstalling from the Store/provisioning, but user data (app local state) is lost unless `-PreserveApplicationData` is used.
- `Remove-AppxProvisionedPackage` is **not** reversible via a simple undo — you'd need to re-provision from the original ISO/Store.
- Removal can be blocked by an in-progress servicing/inbox-app update; retry after updates settle.
- Removing the *last* provider of a file association or shell extension can degrade UX (flag these).
- Appx cmdlets on client Windows 11 are present and current through 26H2. (The docs' `-AllUsers` and `-PreserveApplicationData` sets are supported.)
- **GAP:** the exact list of packages Dism++ considers "junk" is a Dism++ data-file policy, not a Microsoft doc — we can only recommend a curated allow-list.

**(d) Risk grade.** **L2** for leaf apps (reversible-but-lossy); **L3** if used with `-AllUsers` + provisioned removal and no allow-list guard. Default: unchecked for `-AllUsers`, checked only against a reviewed app list for per-user.

**(e) C# invocation.** Best via **managed PowerShell** (`System.Management.Automation` `PowerShell` class) or the **Appx WinRT/Win32 APIs** (`PackageManager`). Do **not** shell out and scrape text — use the objects. `Add-Type` the Appx cmdlets or call `PackageManager.FindPackagesForUser` / `RemovePackageAsync` directly from managed code (cleanest for a WinUI app).

---

## 3. DismDriverCleanup — Driver-store (DriverStore) cleanup

**(a) Original semantics.** Removes superseded/unused third-party driver packages (the `oem#.inf` set in `C:\Windows\System32\DriverStore\FileRepository`), keeping only the currently-loaded driver per device.

**(b) Official Win11 22H2–26H2 interface.**
- Enumerate third-party packages: `pnputil /enum-drivers` (Win10 1607+)
- Delete one package: `pnputil /delete-driver <oem#.inf> [/uninstall] [/force] [/reboot]` (Win10 1607+)
- Export for safety before deleting: `pnputil /export-driver <oem#.inf|*> <dir>`
- Match drivers to devices: `pnputil /enum-devices /drivers`

**(c) Implementation notes / pitfalls.**
- Elevation required. **Always export first** (`/export-driver`) — that export IS the rollback path; keep it until the user confirms the device still works.
- **Never** delete the driver package currently bound to an active device unless using `/uninstall` (which uninstalls from devices) — deleting the "current" driver can drop the device to a generic driver or NoDevice.
- Prefer deleting *only* packages the OS marks as superseded/duplicate for the same hardware ID; determining "superseded" reliably is the hard part. Heuristic: same hardware ID, lower driver version, not currently bound.
- `/force` deletes even if in use → **avoid by default**.
- `/reboot` if the store is locked.
- `pnputil` has been continuously extended through Win11 23H2/22H2 flags; `/delete-driver` itself is stable and current on 26H2. Old `-d -f` syntax still works but is legacy.

**(d) Risk grade.** **L2**, escalating to **L3** if `/force` or `/uninstall` is used on an in-use device. Default: enumerate + export enabled; deletion requires per-package confirmation.

**(e) C# invocation.** `Process` → `pnputil.exe` (parse `/enum-drivers` structured-ish output or use `/enum-devices`). For a fully managed route, the **`SetupAPI` / `DriverPackage`** functions (`DriverPackageUninstall`, `SetupDiGetDriverInfoDetail`) exist but are more complex; `pnputil` is the Microsoft-sanctioned automation surface and is simpler for a utility.

---

## 4. DismCompactOs — **REJECTED (not a junk-cleanup item)**

**(a) What it does.** `compact.exe /compactos:always` compresses OS binaries so Windows runs from compressed files (WIMBoot-style single-instance/compressed OS). Documented: *"Compact OS installs the operating system files as compressed files."* It is a **deployment** feature, not cleanup.

**(b) Why it is not "junk cleanup":**
1. It does **not delete junk** — it *rewrites OS files as compressed*. There is no garbage collection; it changes how the OS image is stored.
2. **It is arguably harmful on modern hardware.** Its purpose (Microsoft docs) is to shrink the image for **low-cost/small-storage devices**. On a normal PC with an SSD it trades CPU-on-read (decompression pressure) for marginal space, with **no benefit** and possible performance cost.
3. It is **reversible** (`compact.exe /compactos:never`) — so it is not a one-way door — but that reversal itself re-processes the whole OS.
4. It **interferes with updates**: the docs note Windows Update will replace or remove individual compressed files, and mixing states causes churn.
5. Bundling it into a "junk cleaner" misleads users into thinking they're removing waste when they're re-architecting the OS image.

**(c)/(d)/(e).** Recommend we **drop it from the cleanup feature set**, and if kept at all, place it behind a clearly-labeled, separate "Advanced / Deployment" action that is **off by default**, explains the CPU/storage trade-off, and requires reboot. Not part of cleanup risk model.

**(Evidence grade A** for the mechanism and the "deployment, not cleanup" nature.)

---

## 5. DismHardLinkMerge — **REJECTED (not a junk-cleanup item)**

**(a) What it does.** A "hard-link merge" deduplicates identical files in the WinSxS/component store (and sometimes Program Files) by replacing duplicate copies with NTFS **hard links** to one physical file, saving space.

**(b) Why it is not "junk cleanup":**
1. It **deletes no junk** — it *rewrites file system structure* to share physical data. Every logical file still exists.
2. **Hard-linking inside WinSxS / servicing-managed trees is explicitly against Microsoft guidance.** WinSxS is serviced by CBS; the store already *uses* hard links internally with its own integrity tracking. Externally injecting hard links **breaks the servicing model** and can corrupt component integrity, causing update failures (`0x800f081f` etc.) and SFC/DISM repair breakage.
3. **Not safely reversible.** Once two files are hard-linked, there is no record of "which were separate before"; un-merging requires a full reinstall/repair to restore independent files.
4. It is **not an official Microsoft operation** — there is no supported command to do this; Dism++ implements it privately. There is therefore **no official API to reimplement it** (GAP by design).

**(c)/(d)/(e).** Recommend we **drop it entirely.** Reimplementing it via `SetFileInformationByHandle(FileLinkInfo)` / `CreateHardLink` is technically possible but would (i) violate servicing integrity, (ii) be irreversible, (iii) have no rollback. That makes it a guaranteed **L3, no-support** item that we should not ship.

**(Evidence grade B/C** — Microsoft docs confirm WinSxS servicing rules and the "don't touch WinSxS" rule; the specific "hard-link merge" operation is Dism++-private, hence no official interface.)

---

## 6. NCInstallerFolderCleanup — `C:\Windows\Installer` cleanup

**(a) Original semantics.** Removes orphaned/superseded MSI/MSP patch files from the Windows Installer cache (`C:\Windows\Installer`), reclaiming significant space. "NC" = Dism++'s naming convention for these rules.

**(b) Official Win11 22H2–26H2 interface.** **There is no supported Microsoft CLI that deletes *only orphaned* files from `C:\Windows\Installer`.** `msizap.exe` was the historical tool and is **deprecated/removed and unsupported** for current Windows. The Windows Installer cache is documented as **required for repair, update, and uninstall** of MSI products. *(Grade B — the requirement is well documented; the "supported cleanup command" is a GAP.)*

**Safe official alternative that the user *should* be offered:** none via CLI; instead:
- Use **`Get-Package` / Win32 `Product` inventory** to identify products, then **uninstall** obsolete products cleanly (which lets Windows Installer remove its own cache entries).
- Optionally use third-party-but-documented logic only for **orphan = MSI/MSP with no referencing registered product**; even so this is **Grade C heuristic**, must be conservative, and must run with a **backup first**.

**(c) Implementation notes / pitfalls.**
- **This is the highest-risk "cleanup" item after ResetBase.** Deleting a *referenced* MSI/MSP breaks **repair, uninstall, and update** of that product — exactly the safety boundary we must not cross.
- Determining "orphaned" correctly requires parsing the MSI registration database (`HKLM\...\Installer\Products`, `\UserData`, `\Patches`) and the registry `Installer\LocalPackages` mapping — MSI internals are **not fully documented**; heuristics have a real false-positive rate.
- **Require a full backup** of `C:\Windows\Installer` (or a restore point) before any deletion.
- File-in-use locks: MSPs actively referenced by a pending patch are locked.
- Idempotent, but a *wrong* deletion permanently degrades the affected app's manageability.

**(d) Risk grade.** **L3.** Only for the orphan subset, with backup + explicit confirmation; default unchecked. The "referenced" subset is off-limits (L∞ / never).

**(e) C# invocation.** Managed via **Windows Installer API** (`MsiEnumProducts`, `MsiGetProductInfo`, `MsiEnumPatches`) P/Invoke (`msi.dll`) to build the referenced set, plus `System.IO` for the *candidate* file list. Do the **set-difference** conservatively. No shell command should perform the delete.

---

## 7. NCSRPointOnlineCleanup — System Restore point cleanup

**(a) Original semantics.** Deletes old System Restore points / shadow copies to reclaim disk space.

**(b) Official Win11 22H2–26H2 interface.**
- Enumerate: `vssadmin list shadows` (or Win32 `SR` / `Get-ComputerRestorePoint`).
- Delete **all client-accessible** shadow copies on a volume:
  ```
  vssadmin delete shadows /for=C: /all
  ```
- Delete only the oldest: `vssadmin delete shadows /for=C: /oldest`
- Delete one: `vssadmin delete shadows /for=C: /shadow=<ShadowID>`
- Managed: `Get-ComputerRestorePoint`, `Checkpoint-Computer` (client-only), `Enable-ComputerRestore`, `Disable-ComputerRestore`; restore-point creation is **limited to one per day** and is **client-only** (no server).

**(c) Implementation notes / pitfalls.**
- `vssadmin delete shadows` only removes **client-accessible** copies; non-client-accessible copies error out → use `diskshadow` for those. *(Grade A)*
- **Permanently destroys restore points and Previous Versions** on that volume. This is the user's *last line of defense* before an irreversible change — deleting it right before a risky cleanup is a logical footgun. If we offer it, we should **not** offer it in the same flow as an L3 destructive op.
- Do **not** delete shadows of the *system* volume if a backup/rollback point is the user's only recovery.
- VSS interacts with backup software; deleting while a backup runs is unsafe.
- 26H2: `vssadmin`, `diskshadow`, and the SR APIs are all current, no deprecation markers.

**(d) Risk grade.** **L3** for "delete all / oldest" (irreversible loss of restore capability). Default unchecked. `list shadows` is L0 (read-only).

**(e) C# invocation.** `Process` → `vssadmin.exe` for bulk delete; or P/Invoke **`SRSetRestorePoint`/VSS COM (`IVssBackupComponents`)** for finer control. SR creation via `SRSetRestorePoint` requires `CoInitializeEx` + `CoInitializeSecurity` with NetworkService/LocalService/System allowed (documented example). For a WinUI utility, shelling out to `vssadmin` for **enumeration** and requiring explicit IDs for deletion is the safest pattern.

---

## 8. NCWinEventLogOnlineCleanup — Event-log clear

**(a) Original semantics.** Clears Windows event logs (Application/System/Security and others) to free space and remove clutter.

**(b) Official Win11 22H2–26H2 interface.**
- List logs: `wevtutil el`
- Clear one: `wevtutil cl <LogName>` (e.g. `wevtutil cl System`)
- Managed: `Clear-EventLog -LogName <name>` (Windows PowerShell 5.1) / `wevtutil`; on newer PowerShell, use `wevtutil` or `Microsoft.PowerShell.Management` removal of logs by name.
- Security log clear requires **SeSecurityPrivilege / elevation** and generates a **1102 Event ID audit** ("The audit log was cleared").

**(c) Implementation notes / pitfalls.**
- **Clearing logs is destructive to forensics/audit** — it removes evidence and, for Security, writes an audit trail recording the clear. Legitimately used by admins, but a "junk cleaner" should treat it as *security-relevant*, not cosmetic.
- Some logs are locked by an active writer (ETW provider) → `wevtutil cl` can fail with "log cannot be cleared"; retry or skip.
- Logs will simply refill — clearing is a temporary space win, not a durable one.
- Idempotent.
- 26H2: `wevtutil` and `Clear-EventLog` are current (the wevtutil doc page is kept updated for current Windows; no deprecation).

**(d) Risk grade.** **L2** for ordinary logs; **L3 / never-default** for **Security** log (audit implications). Default unchecked; require explicit confirmation and warn about audit loss.

**(e) C# invocation.** `Process` → `wevtutil.exe`, or managed **`System.Diagnostics.Eventing.Reader`** (`EventLogSession`) for query/clear and enumeration. Prefer the managed API to avoid locale/text parsing.

---

## 9. NCDOCacheOnlineCleanup — Delivery Optimization cache cleanup

**(a) Original semantics.** Clears the Windows Update **Delivery Optimization (DO)** peer-cache, which can grow to many GB.

**(b) Official Win11 22H2–26H2 interface (DeliveryOptimization PowerShell module — current).**
- Inspect: `Get-DeliveryOptimizationStatus`, `Get-DOConfig`
- Delete unpinned cache (prompts; `-Force` to skip prompt):
  ```
  Delete-DeliveryOptimizationCache -Force
  ```
- Delete pinned too:
  ```
  Delete-DeliveryOptimizationCache -IncludePinnedFiles -Force
  ```
- Pause/disable sharing (optional, not a cleanup): `Set-DeliveryOptimizationStatus`, GPO/MDM settings.

**(c) Implementation notes / pitfalls.**
- **Elevated session required** (documented).
- **"Deletion can't be undone."** *(Grade A)* — but the *impact* is benign: DO is a **cache**; Windows re-downloads as needed. Unlike ResetBase, nothing becomes impossible.
- **Default does not delete pinned files** — pinned files are actively-being-targeted downloads; excluding them by default is the right behavior. Only delete pinned with explicit user opt-in.
- DO cache is *not* the update content itself — it's the transfer cache; clearing it is low-impact.
- If DO is in the middle of a download, clearing can abort/restart it.
- 26H2: module and cmdlet current; doc updated 2026-11-20.

**(d) Risk grade.** **L1** (cache; regenerates automatically; not reversible *per se* but nothing system-critical is lost). Safe as a default-on candidate — the best "free win" in the list.

**(e) C# invocation.** Managed PowerShell (`System.Management.Automation`) calling the DeliveryOptimization module, or the **Delivery Optimization COM/WMI** API. Avoid deleting the DO cache folder by hand (`C:\Windows\SoftwareDistribution\DeliveryOptimization` / `%%ProgramData%%\Microsoft\Network\Downloader`) — the cmdlet exists precisely so you don't.

---

## 10. NCPackageCacheFolderCleanup — `C:\ProgramData\Package Cache`

**(a) Original semantics.** Deletes the "Package Cache" left by installers (notably **Visual Studio**, .NET, and WIX/VS bootstrappers) under `C:\ProgramData\Package Cache`, which stores original installers for repair/modify/uninstall.

**(b) Official Win11 22H2–26H2 interface.** **There is no supported Microsoft command that deletes Package Cache entries safely.** This folder is **owned by the individual installers** (VS installer, WIX burn bundles, etc.), not by Windows. Microsoft's own VS guidance is to repair/modify/uninstall via the **Visual Studio Installer**, which manages these caches itself. *(Grade B — VS installer owns it; the generic "clean the folder" operation is a GAP.)*

**Safe official alternative:** don't delete the folder. Instead:
- Uninstall obsolete products via their own uninstallers (frees their cache legitimately).
- For Visual Studio, use `vs_installer.exe` maintenance; the VS Installer has a documented "cache" concept and will reclaim space when it owns the decision.
- If disk pressure is severe, Microsoft's own guidance is **relocate/clean via the product's installer**, not `rmdir`.

**(c) Implementation notes / pitfalls.**
- Deleting a referenced package here **breaks repair and (often) uninstall** of the owning product — same safety-boundary violation as §6.
- Entries are referenced by registry keys and by the burn-bundle's own metadata; reproducing the reference graph is **undocumented** (WIX burn internals). Heuristic orphaning has real false-positive risk.
- Requires **backup before deletion**.
- Idempotent but a wrong delete is silent and long-term damaging.

**(d) Risk grade.** **L3.** Default unchecked; only the *provably orphaned* subset, with backup and per-item confirmation. The referenced set is off-limits.

**(e) C# invocation.** Mostly `System.IO` for enumeration + **registry reads** to find references, plus delegating actual removal to the owning product's uninstaller where possible. No shell command performs the delete.

---

## 11. NCVSPackageCacheCleanup — Visual Studio installer cache

**(a) Original semantics.** Dedicated rule to clean the Visual Studio package/installer cache specifically (a subset of §10), often the largest single consumer after a heavy VS workload.

**(b) Official Win11 22H2–26H2 interface.**
- **Use the Visual Studio Installer** (`vs_installer.exe` / the Installer app) to **Modify / Repair / Uninstall** workloads — this is the **supported** way to reclaim VS cache, because the installer owns the cache metadata. *(Grade B — documented as the supported maintenance path via VS troubleshooting docs.)*
- VS installer supports a shared/relocated package cache location at install time (reduces `ProgramData` usage going forward).
- Company-wide cache cleanup: Microsoft documents cache management in the VS install/troubleshooting docs.

**(c) Implementation notes / pitfalls.**
- **Do not hand-delete** individual VS cache folders — breaks repair/uninstall/modification of VS and its workloads.
- The correct "cleanup" is often to **uninstall unused workloads** (which lets the installer prune), or **move the cache** to another drive.
- VS "download cache" vs "install cache" are different; only the installer should decide what is disposable.
- Idempotent only through the installer.

**(d) Risk grade.** **L3** if we ever hand-delete; effectively **L0** if we only *launch the supported installer maintenance*. Recommendation: expose this as **"Open Visual Studio Installer to reclaim space"**, not as a delete action.

**(e) C# invocation.** `Process.Start` the VS Installer UI (`vs_installer.exe`) — the supported, safe route. No direct file deletion.

---

## 12. NCCorruptedAppXOnlineCleanup — Corrupted Appx repair

**(a) Original semantics.** Repairs/removes **corrupted** Appx packages (packages stuck in a broken state: failed install, corrupt payload, invalid staged registration).

**(b) Official Win11 22H2–26H2 interface.**
- Identify problem packages: `Get-AppxPackage -AllUsers` (look for `Status`/install-state anomalies), `Get-AppxLog`.
- Re-register (repair) the current user's packages:
  ```
  Get-AppxPackage -AllUsers | Foreach {Add-AppxPackage -DisableDevelopmentMode -Register "$($_.InstallLocation)\AppXManifest.xml"}
  ```
- Reset a single app: `Get-AppxPackage <name> | Reset-AppxPackage` (Win11 supports App reset).
- Machine-level corruption: **`Dism.exe /online /Cleanup-Image /RestoreHealth`** then **`SFC /scannow`** — the official repair path for servicing/store integrity.
- Remove a genuinely broken package: `Remove-AppxPackage` / `Remove-AppxProvisionedPackage` (as §2).

**(c) Implementation notes / pitfalls.**
- "Corrupted" detection is the hard part — the official signal is the package's own install state + **`Get-AppxLog`** errors, not a filesystem scan. Avoid inventing a corruption heuristic.
- Re-register loop is the documented community-standard repair; **safe and idempotent**.
- `Add-AppxPackage -Register` can fail if the package folder itself is gone → then removal + reinstall is the only path.
- `/RestoreHealth` requires elevation and (if the component store itself is damaged) may need a **source** (`/Source` + `/LimitAccess`).
- Deeply corrupted Appx can prevent the Store from repairing → last resort is user-profile registration reset.
- 26H2: `Reset-AppxPackage`, Appx cmdlets, and DISM `/RestoreHealth` all current.

**(d) Risk grade.** **L1–L2** for re-register (safe, idempotent, reversible-in-effect). **L2** for remove+reinstall (loses app data unless preserved). **L1** for `/RestoreHealth` (repair-oriented, not cleanup). None of these are L3; this item is actually a *repair* tool, not a destructive cleaner.

**(e) C# invocation.** Managed: **Appx WinRT/Win32 APIs** (`PackageManager.FindPackagesForUser`, `RemovePackageAsync`, `AddPackageByUriAsync` with `Register`), and `Process`→`Dism.exe /RestoreHealth` / `sfc.exe` for the servicing-repair path.

---

## 13. Summary table

| # | Function | Official interface (Win11 22H2–26H2) | Risk | Reversible? | Offline/PE required? | Reimplementable? |
|---|---|---|---|---|---|---|
| 1 | DismComponentCleanup | `Dism /online /Cleanup-Image /StartComponentCleanup` (+`/AnalyzeComponentStore`, `/SPSuperseded`); `/ResetBase` = irreversible | **L1** (basic) / **L3** (`/ResetBase`) | Basic: yes (nothing lost) · ResetBase: **no** | No (online). Offline caveat: **`/ResetBase` best when no update pending**; PE is optional | Yes (Process→DISM) |
| 2 | DismAppxsCleanup | `Get/Remove-AppxPackage`, `Get/Remove-AppxProvisionedPackage` | **L2** (leaf) / **L3** (`-AllUsers`+provisioned) | Mostly (reinstall); data loss unless preserved | No | Yes (managed Appx API) |
| 3 | DismDriverCleanup | `pnputil /enum-drivers`, `/export-driver`, `/delete-driver [oem#.inf]` | **L2** (`/force`,`/uninstall` → **L3**) | Yes **if exported first** | No | Yes (Process→pnputil) |
| 4 | **DismCompactOs** | **REJECTED** — `compact.exe /compactos:always` is *deployment*, not cleanup | n/a | Yes (`/compactos:never`) | n/a | Should not ship in cleaner |
| 5 | **DismHardLinkMerge** | **REJECTED** — Dism++-private; violates WinSxS servicing; no official API | n/a (would be L3/no-support) | **No** (irreversible) | n/a | Should not ship |
| 6 | NCInstallerFolderCleanup | No supported CLI (`msizap` deprecated). Only *orphan* subset via MSI API heuristics | **L3** | **No** (breaks repair/uninstall if wrong) | No | Yes, but **backup required**, high false-positive risk |
| 7 | NCSRPointOnlineCleanup | `vssadmin delete shadows /for=C: /all|/oldest|/shadow=<id>`; `Get-ComputerRestorePoint` | **L3** | **No** (restore points gone) | No | Yes (Process→vssadmin / VSS COM) |
| 8 | NCWinEventLogOnlineCleanup | `wevtutil cl <log>`; `Clear-EventLog` | **L2** (ordinary) / **L3** (Security log) | No (forensic/audit loss) | No | Yes (EventLogSession managed) |
| 9 | NCDOCacheOnlineCleanup | `Delete-DeliveryOptimizationCache [-IncludePinnedFiles] -Force` | **L1** | Effectively yes (cache regenerates) | No | Yes (managed DO module) |
| 10 | NCPackageCacheFolderCleanup | No supported CLI; product installers own it | **L3** | **No** (breaks repair/uninstall if wrong) | No | Heuristics only, **backup required** |
| 11 | NCVSPackageCacheCleanup | **VS Installer maintenance** (`vs_installer.exe`) — supported path | **L0** (launch installer) / **L3** if hand-deleting | Via installer: yes | No | Yes (launch VS Installer only) |
| 12 | NCCorruptedAppXOnlineCleanup | Re-register (`Add-AppxPackage -Register`), `Reset-AppxPackage`, `Dism /RestoreHealth` + `sfc` | **L1–L2** | Yes (repair-oriented) | `/RestoreHealth` may need **source** if store damaged | Yes (Appx API + DISM/SFC) |

**Legend — risk:** L0 read-only/no change · L1 safe, self-healing · L2 recoverable with effort/data loss · L3 destructive/irreversible — default unchecked, explicit confirmation required.

---

## 14. Recommended C#/.NET implementation posture (WinUI 3)

1. **Two-tier UI.** Tier 1 = "safe cleanups" (functions 9, 12, and the *non-ResetBase* half of 1, plus installed-only leaf-app removal in 2). Tier 2 = "advanced / irreversible" (1-ResetBase, 6, 7, 8-Security, 10, 11-hand-delete) — **all default-unchecked**, each with its own warning, and where possible a **restore point / export first** step.
2. **No manual file deletion** of OS-managed trees (`WinSxS`, `Windows\Installer`, `ProgramData\Package Cache`, VS cache, DO folder). Route everything through the official API/CLI or the owning installer.
3. **Evidence-first**: before any destructive action show `AnalyzeComponentStore` / `enum-drivers` / `list shadows` / `Get-AppxLog` output so the user sees *what will be removed*.
4. **One rollback artifact per destructive op**: driver export before delete; backup before Installer/Package-Cache delete; restore point before ResetBase.
5. **Process vs managed**: use `Process` (`Dism`, `pnputil`, `wevtutil`, `vssadmin`, `sfc`, `vs_installer`) where Microsoft's supported automation surface is the CLI; use **managed** APIs for Appx (`PackageManager`), Delivery Optimization (module/COM), event logs (`EventLogSession`), and MSI inventory (`msi.dll` P/Invoke). Avoid stdout text-scraping where an object API exists.
6. **Idempotency**: all safe-tier ops are re-runnable; the UI should reflect "already clean".

---

## 15. Explicit evidence gaps (stated, not guessed)

- **Dism++ source / `Data.xml` is not shipped**, so the precise item lists behind NC* rules are unknown; recommendations cover the *mechanism*, not Dism++'s exact targets.
- **`C:\Windows\Installer` and `C:\ProgramData\Package Cache` have no Microsoft-authored "clean this folder" command.** `msizap` is deprecated. The only safe route is targeted uninstall via owning products or conservative orphan detection via the (partly undocumented) MSI/WIX reference graph.
- **"Hard-link merge" and "Compact OS as cleanup"** are not Microsoft cleanup operations; the former has no official interface at all (and we recommend rejecting it), the latter is a deployment feature we recommend excluding from a cleaner.
- **DO cache folder path** is not documented as a hand-deletion target; use the cmdlet.
- Exact **26H2** doc monikers were not all reachable this session; where a command's introduction version is documented (pnputil 1607+, wevtutil, vssadmin, Appx, DO module) and shows no deprecation, we treated it as valid for 22H2–26H2. Anything not provable was left as a gap rather than asserted.
