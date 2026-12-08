#requires -Version 5.1
<#
  SpaceReclaimer - one-click build script.
  Produces a portable (unpackaged) distribution in build\dist\SpaceReclaimer.

  Steps:
    1. Restore + build Rules / Engine (dotnet)
    2. Generate rule-validation report (build\verify)   [optional: -SkipReport]
    3. Run rule-validation tests (build\tests)          [fail = abort]
    4. Build CLI tool srcli (dotnet)
    5. Build WinUI 3 App with VS MSBuild (MUST use MSBuild, not dotnet)
    6. Copy exe + rules\ + Languages\ into build\dist\SpaceReclaimer

  Usage:
    powershell -ExecutionPolicy Bypass -File build\build-all.ps1
    powershell -ExecutionPolicy Bypass -File build\build-all.ps1 -Configuration Release
    powershell -ExecutionPolicy Bypass -File build\build-all.ps1 -SkipApp      # skip WinUI build
    powershell -ExecutionPolicy Bypass -File build\build-all.ps1 -SkipReport   # skip report regen
#>
param(
  [ValidateSet('Debug','Release')][string]$Configuration = 'Debug',
  [string]$Platform = 'x64',
  [switch]$SkipReport,
  [switch]$SkipApp,
  [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
$ProgressPreference    = 'SilentlyContinue'

$RepoRoot  = Split-Path -Parent $PSScriptRoot
$RulesDir  = Join-Path $RepoRoot 'rules'
$DocsDir   = Join-Path $RepoRoot 'docs'
$DistDir   = Join-Path $RepoRoot 'build\dist\SpaceReclaimer'

function Step([string]$msg) { Write-Host ""; Write-Host ("=== " + $msg) -ForegroundColor Cyan }
function Ok([string]$msg)   { Write-Host ("    OK  " + $msg) -ForegroundColor Green }
function Die([string]$msg)  { Write-Host ("    FAIL " + $msg) -ForegroundColor Red; exit 1 }

function Invoke-Dotnet([string[]]$argv) {
  & dotnet @argv
  if ($LASTEXITCODE -ne 0) { Die ("dotnet " + ($argv -join ' ') + " (exit " + $LASTEXITCODE + ")") }
}

# --- locate MSBuild via vswhere (fallback to known path) ---
function Find-MSBuild {
  $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
  if (Test-Path $vswhere) {
    $p = & $vswhere -latest -products * -requires Microsoft.Component.MSBuild -find 'MSBuild\**\Bin\MSBuild.exe' 2>$null | Select-Object -First 1
    if ($p -and (Test-Path $p)) { return $p }
  }
  $candidates = @(
    "C:\Program Files\Microsoft Visual Studio\18\Community\MSBuild\Current\Bin\MSBuild.exe",
    "C:\Program Files\Microsoft Visual Studio\2022\Community\MSBuild\Current\Bin\MSBuild.exe",
    "C:\Program Files\Microsoft Visual Studio\2022\Enterprise\MSBuild\Current\Bin\MSBuild.exe",
    "C:\Program Files\Microsoft Visual Studio\2022\Professional\MSBuild\Current\Bin\MSBuild.exe"
  )
  foreach ($c in $candidates) { if (Test-Path $c) { return $c } }
  return $null
}

Write-Host ""
Write-Host "SpaceReclaimer build" -ForegroundColor White
Write-Host ("  Configuration : " + $Configuration)
Write-Host ("  Platform      : " + $Platform)
Write-Host ("  RepoRoot      : " + $RepoRoot)

if (-not (Test-Path $RulesDir)) { Die ("rules dir not found: " + $RulesDir) }

# 1) Rules + Engine via dotnet
Step "1/6  Build Rules + Engine"
Invoke-Dotnet @('build', (Join-Path $RepoRoot 'src\Rules\SpaceReclaimer.Rules.csproj'),      '-c', $Configuration, '-v:minimal', '-nologo')
Invoke-Dotnet @('build', (Join-Path $RepoRoot 'src\Engine\SpaceReclaimer.Engine.csproj'),    '-c', $Configuration, '-v:minimal', '-nologo')
Ok "Rules + Engine"

# 2) rule-validation report
if (-not $SkipReport) {
  Step "2/6  Generate rule-validation report"
  $reportPath = Join-Path $DocsDir 'rule-validation.md'
  Invoke-Dotnet @('run', '--project', (Join-Path $RepoRoot 'build\verify\VerifyRules.csproj'), '-c', $Configuration, '--', '--all', $RulesDir, '--report', $reportPath)
  Ok ("report -> " + $reportPath)
} else { Step "2/6  Report generation skipped (-SkipReport)" }

# 3) rule-validation tests
if (-not $SkipTests) {
  Step "3/6  Rule-validation tests"
  Invoke-Dotnet @('run', '--project', (Join-Path $RepoRoot 'build\tests\RuleValidationTests.csproj'), '-c', $Configuration, '--', $RulesDir)
  Ok "tests passed"
} else { Step "3/6  Tests skipped (-SkipTests)" }

# 4) CLI
Step "4/6  Build CLI (srcli)"
Invoke-Dotnet @('build', (Join-Path $RepoRoot 'build\cli\SpaceReclaimer.Cli.csproj'), '-c', $Configuration, '-v:minimal', '-nologo')
Ok "srcli"

# 5) WinUI 3 App via MSBuild
$appOut = $null
if (-not $SkipApp) {
  Step "5/6  Build WinUI 3 App (VS MSBuild)"
  $msbuild = Find-MSBuild
  if (-not $msbuild) { Die "MSBuild not found. Install Visual Studio with .NET desktop + Windows App SDK, or pass -SkipApp." }
  Write-Host ("    msbuild: " + $msbuild)
  $appProj = Join-Path $RepoRoot 'src\App\SpaceReclaimer.App.csproj'
  & $msbuild $appProj ("/p:Configuration=" + $Configuration) ("/p:Platform=" + $Platform) '/restore' '/v:minimal' '/nologo'
  if ($LASTEXITCODE -ne 0) { Die ("MSBuild App (exit " + $LASTEXITCODE + ")") }
  $appOut = Join-Path $RepoRoot ("src\App\bin\" + $Platform + "\" + $Configuration + "\net8.0-windows10.0.19041.0\win-" + $Platform)
  if (-not (Test-Path (Join-Path $appOut 'SpaceReclaimer.exe'))) {
    $appOut = Join-Path $RepoRoot ("src\App\bin\" + $Platform + "\" + $Configuration + "\net8.0-windows10.0.19041.0")
  }
  if (-not (Test-Path (Join-Path $appOut 'SpaceReclaimer.exe'))) {
    $appOut = Join-Path $RepoRoot ("src\App\bin\" + $Configuration + "\net8.0-windows10.0.19041.0")
  }
  if (-not (Test-Path (Join-Path $appOut 'SpaceReclaimer.exe'))) { Die ("App exe not found under src\App\bin (tried win-" + $Platform + " and plain layouts)") }
  Ok ("App -> " + $appOut)
} else { Step "5/6  App build skipped (-SkipApp)" }

# 6) assemble portable dist
Step "6/6  Assemble portable distribution"
if (Test-Path $DistDir) { Remove-Item $DistDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

if (-not $SkipApp) {
  if (-not (Test-Path $appOut)) { Die ("App output not found: " + $appOut) }
  Copy-Item -Path (Join-Path $appOut '*') -Destination $DistDir -Recurse -Force
  Ok "copied app output"
} else {
  Write-Host "    (App skipped: dist contains rules + Languages + srcli only)"
}

# rules + Languages (authoritative copies from repo)
# NOTE: copy the *contents* of the source dirs into fresh dest dirs. Copying the source
# directory itself into a pre-existing dest dir nests it (rules\rules, Languages\Languages).
$rulesDest = Join-Path $DistDir 'rules'
$langsDest = Join-Path $DistDir 'Languages'
New-Item -ItemType Directory -Force -Path $rulesDest | Out-Null
New-Item -ItemType Directory -Force -Path $langsDest | Out-Null
Copy-Item -Path (Join-Path $RulesDir '*') -Destination $rulesDest -Recurse -Force
Copy-Item -Path (Join-Path $RepoRoot 'Languages\*') -Destination $langsDest -Recurse -Force
# drop translation working sources from the shipped Languages dir
Get-ChildItem (Join-Path $DistDir 'Languages') -Filter '*_src_*.tsv' -ErrorAction SilentlyContinue | Remove-Item -Force
Get-ChildItem (Join-Path $DistDir 'Languages') -Filter '_ref_*.tsv'   -ErrorAction SilentlyContinue | Remove-Item -Force
Ok "copied rules + Languages"

# srcli into dist (for scripted/automation use)
$cliOut = Join-Path $RepoRoot ("build\cli\bin\" + $Configuration + "\net8.0-windows10.0.19041.0")
if (Test-Path (Join-Path $cliOut 'srcli.exe')) {
  $cliDist = Join-Path $DistDir 'cli'
  New-Item -ItemType Directory -Force -Path $cliDist | Out-Null
  Copy-Item -Path (Join-Path $cliOut '*') -Destination $cliDist -Recurse -Force
  Ok "copied srcli -> dist\cli"
}

Write-Host ""
Write-Host "DONE." -ForegroundColor Green
Write-Host ("  Portable build: " + $DistDir)
if (-not $SkipApp) {
  Write-Host ("  Run: " + (Join-Path $DistDir 'SpaceReclaimer.exe'))
} else {
  Write-Host "  (App not built; run build-all.ps1 without -SkipApp to produce the portable exe.)"
}
Write-Host ""
exit 0
