<#
  SpaceReclaimer —— 需破坏性实测规则的主控运行器(自动生成)。
  在【虚拟机】管理员 PowerShell 中运行。每项会单独跑「前置检查→快照基线→清理→健康校验→判定」。
  建议:每跑完一项就手动打一次 VM 快照,便于逐项回滚。
#>
param(
  [string[]]$Only = @(),   # 仅运行指定规则 Id;留空=全部
  [switch]$Force
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$scripts = Get-ChildItem -Path $here -Filter '*.ps1' | Where-Object { $_.Name -ne 'run-all.ps1' } | Sort-Object Name
$results = @()
foreach ($s in $scripts) {
  $id = $s.BaseName
  if ($Only.Count -gt 0 -and ($Only -notcontains $id)) { continue }
  Write-Host ''
  Write-Host ('========== ' + $id + ' ==========') -ForegroundColor Magenta
  $argv = @('-ExecutionPolicy','Bypass','-File', $s.FullName)
  if ($Force) { $argv += '-Force' }
  & powershell @argv
  $results += [pscustomobject]@{ RuleId = $id; Exit = $LASTEXITCODE }
}

Write-Host ''
Write-Host '===== 破坏性实测汇总 =====' -ForegroundColor Cyan
$results | Format-Table -AutoSize
$failed = $results | Where-Object { $_.Exit -ne 0 }
if ($failed.Count -gt 0) {
  Write-Host ('✘ ' + $failed.Count + ' 项未通过:' + (($failed.RuleId) -join ', ')) -ForegroundColor Red
  exit 1
}
Write-Host '✔ 全部通过。' -ForegroundColor Green
exit 0
