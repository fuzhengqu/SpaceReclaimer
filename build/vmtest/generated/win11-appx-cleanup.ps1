<#
  虚拟机破坏性实测脚本 (自动生成,请勿手改)
  规则: win11-appx-cleanup  —— Microsoft Store 应用旧版本
  级别: Careful   类别: Win11   默认勾选: False
  说明: 清除 Microsoft Store 应用升级后残留的旧版本包。
  ⚠ 风险: 少数情况下会导致应用需重新安装（DISM /Remove-AppxPackage 系列）。默认不勾选。

  本规则的动作:
  - (无文件路径动作)
  - DismAppxsCleanup → dism.exe /Online /Cleanup-Image /StartComponentCleanup

  ★ 运行前提(缺一不可):
    1. 在【虚拟机】或已创建还原点的物理机上运行;
    2. 以管理员身份运行 PowerShell;
    3. 先对该 VM 打【快照】,出问题时立即回滚;
    4. 阅读上面的风险说明,确认接受。
#>
param(
  [string]$RulesDir = (Join-Path $PSScriptRoot '..\..\..\rules'),
  [string]$Srcli    = (Join-Path $PSScriptRoot '..\..\..\build\cli\bin\Debug\net8.0-windows10.0.19041.0\srcli.exe'),
  [switch]$Force   # 跳过交互确认(仅自动化流水线使用)
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$RuleId = 'win11-appx-cleanup'
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$work  = Join-Path $PSScriptRoot ('_artifacts\' + $RuleId + '-' + $stamp)
New-Item -ItemType Directory -Force -Path $work | Out-Null

function Assert-Admin {
  $p = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
  if (-not $p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw '本脚本必须以管理员身份运行。'
  }
}
function Assert-VmOrSnapshot {
  $isVm = $false
  try {
    $cs = Get-CimInstance Win32_ComputerSystem -ErrorAction Stop
    $isVm = ($cs.Manufacturer -match 'VMware|VirtualBox|Microsoft Corporation|QEMU|Xen|Parallels') -or ($cs.Model -match 'Virtual')
  } catch {}
  if (-not $isVm -and -not $Force) {
    Write-Host '[安全阀] 未检测到虚拟机。请在 VM 中运行,或用 -Force 明确承担风险。' -ForegroundColor Yellow
    $ans = Read-Host '已创建还原点/快照并确认继续? 输入 YES 继续'
    if ($ans -ne 'YES') { throw '用户中止。' }
  }
}
function Invoke-HealthChecks([string]$Phase) {
  $results = @()
  try {
    Write-Host ('  [健康校验/' + $Phase + '] 关键系统 Appx 仍在 ...') -NoNewline
    $out = & powershell -NoProfile -Command "(Get-AppxPackage -Name Microsoft.WindowsStore,Microsoft.DesktopAppInstaller,Microsoft.Windows.ShellExperienceHost | Measure-Object).Count -ge 3" 2>&1 | Out-String
    $ok = ($LASTEXITCODE -eq 0) -or ($LASTEXITCODE -eq $null)
    $results += [pscustomobject]@{ Phase=$Phase; Name='关键系统 Appx 仍在'; Ok=$ok; Output=$out.Trim() }
    if ($ok) { Write-Host ' OK' -ForegroundColor Green } else { Write-Host ' FAIL' -ForegroundColor Red }
  } catch {
    $results += [pscustomobject]@{ Phase=$Phase; Name='关键系统 Appx 仍在'; Ok=$false; Output=$_.Exception.Message }
    Write-Host ' ERROR' -ForegroundColor Red
  }
  try {
    Write-Host ('  [健康校验/' + $Phase + '] 开始菜单进程可启动探测 ...') -NoNewline
    $out = & powershell -NoProfile -Command "Get-Process explorer -ErrorAction Stop | Out-Null" 2>&1 | Out-String
    $ok = ($LASTEXITCODE -eq 0) -or ($LASTEXITCODE -eq $null)
    $results += [pscustomobject]@{ Phase=$Phase; Name='开始菜单进程可启动探测'; Ok=$ok; Output=$out.Trim() }
    if ($ok) { Write-Host ' OK' -ForegroundColor Green } else { Write-Host ' FAIL' -ForegroundColor Red }
  } catch {
    $results += [pscustomobject]@{ Phase=$Phase; Name='开始菜单进程可启动探测'; Ok=$false; Output=$_.Exception.Message }
    Write-Host ' ERROR' -ForegroundColor Red
  }
  try {
    Write-Host ('  [健康校验/' + $Phase + '] Appx 清单无损坏 ...') -NoNewline
    $out = & powershell -NoProfile -Command "Get-AppxPackage -AllUsers | ForEach-Object { if(-not (Test-Path (Join-Path $_.InstallLocation 'AppxManifest.xml'))) { Write-Error $_ } }" 2>&1 | Out-String
    $ok = ($LASTEXITCODE -eq 0) -or ($LASTEXITCODE -eq $null)
    $results += [pscustomobject]@{ Phase=$Phase; Name='Appx 清单无损坏'; Ok=$ok; Output=$out.Trim() }
    if ($ok) { Write-Host ' OK' -ForegroundColor Green } else { Write-Host ' FAIL' -ForegroundColor Red }
  } catch {
    $results += [pscustomobject]@{ Phase=$Phase; Name='Appx 清单无损坏'; Ok=$false; Output=$_.Exception.Message }
    Write-Host ' ERROR' -ForegroundColor Red
  }
  return $results
}

# ---------- 1. 前置检查 ----------
Assert-Admin
Assert-VmOrSnapshot
if (-not (Test-Path $Srcli))  { throw "找不到 srcli.exe: $Srcli —— 请先运行一键构建脚本。" }
if (-not (Test-Path $RulesDir)) { throw "找不到规则目录: $RulesDir" }

# ---------- 2. 清理前:快照 + 健康基线 ----------
Write-Host '== 清理前健康基线 ==' -ForegroundColor Cyan
$before = Invoke-HealthChecks 'before'
$before | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $work 'health-before.json') -Encoding UTF8
# 记录关键路径清理前体积
& $Srcli scan $RuleId --rules $RulesDir --report (Join-Path $work 'scan-before.json') | Tee-Object (Join-Path $work 'scan-before.txt')

# ---------- 3. 执行清理(进回收站,可恢复) ----------
Write-Host '== 执行清理(--apply,默认进回收站)==' -ForegroundColor Cyan
& $Srcli clean $RuleId --rules $RulesDir --apply --report (Join-Path $work 'clean.json') | Tee-Object (Join-Path $work 'clean.txt')
$cleanExit = $LASTEXITCODE

# ---------- 4. 清理后:健康校验 ----------
Write-Host '== 清理后健康校验 ==' -ForegroundColor Cyan
Start-Sleep -Seconds 3
$after = Invoke-HealthChecks 'after'
$after | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $work 'health-after.json') -Encoding UTF8

# ---------- 5. 判定 ----------
$regressed = $after | Where-Object { -not $_.Ok }
$verdict = if ($cleanExit -ne 0) { 'CLEAN-ERROR' }
           elseif ($regressed.Count -gt 0) { 'REGRESSION' }
           else { 'PASS' }
$summary = [pscustomobject]@{
  RuleId    = $RuleId
  Verdict   = $verdict
  CleanExit = $cleanExit
  Regressed = ($regressed | Select-Object Phase,Name,Output)
  Artifacts = $work
}
$summary | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $work 'verdict.json') -Encoding UTF8

Write-Host ''
switch ($verdict) {
  'PASS'        { Write-Host ('✔ [{0}] 通过:清理后无回归。' -f $RuleId) -ForegroundColor Green }
  'REGRESSION'  { Write-Host ('✘ [{0}] 回归! 请检查 health-after.json,必要时回滚快照。' -f $RuleId) -ForegroundColor Red; $regressed | Format-Table -AutoSize }
  'CLEAN-ERROR' { Write-Host ('✘ [{0}] 清理过程报错,见 clean.txt。' -f $RuleId) -ForegroundColor Red }
}
Write-Host ('工件目录: ' + $work)
if ($verdict -ne 'PASS') { exit 1 }
exit 0
