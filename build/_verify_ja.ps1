$ErrorActionPreference = 'Stop'
$src = 'D:\AI\vibecoding\SpaceReclaimer\Languages\_ref_en_for_translation.tsv'
$dst = 'D:\AI\vibecoding\SpaceReclaimer\Languages\_src_ja.tsv'

$srcLines = [System.IO.File]::ReadAllLines($src)
$dstLines = [System.IO.File]::ReadAllLines($dst)

Write-Host "SRC lines: $($srcLines.Count)"
Write-Host "DST lines: $($dstLines.Count)"

# 1. Field-count check
$badFields = @()
for ($i=0; $i -lt $dstLines.Count; $i++) {
  $f = $dstLines[$i].Split("`t")
  if ($f.Count -ne 4) { $badFields += "line $($i+1): $($f.Count) fields" }
}
if ($badFields.Count -eq 0) { Write-Host "FIELD-CHECK: OK (all 4 TAB fields)" }
else { Write-Host "FIELD-CHECK: FAIL"; $badFields | ForEach-Object { Write-Host "  $_" } }

# 2. Id set + order check
$srcIds = $srcLines | ForEach-Object { $_.Split("`t")[0] }
$dstIds = $dstLines | ForEach-Object { $_.Split("`t")[0] }
$sameOrder = ($srcIds.Count -eq $dstIds.Count)
if ($sameOrder) { for ($i=0; $i -lt $srcIds.Count; $i++) { if ($srcIds[$i] -ne $dstIds[$i]) { $sameOrder = $false; break } } }
$missing = $srcIds | Where-Object { $dstIds -notcontains $_ }
$extra   = $dstIds | Where-Object { $srcIds -notcontains $_ }
Write-Host "ID-CHECK: order+set match = $sameOrder; missing=$($missing.Count); extra=$($extra.Count)"
if ($missing.Count) { Write-Host ("  missing: " + ($missing -join ', ')) }
if ($extra.Count)   { Write-Host ("  extra: "   + ($extra -join ', ')) }

# 3. Untranslated-English heuristic: has Latin word seq (>=2 ascii words) and no CJK char in same field
$cjk = [regex]'[\u3040-\u30ff\u3400-\u9fff]'
$engSeq = [regex]'[A-Za-z]{2,}(\s+[A-Za-z]{2,})+'
$suspicious = @()
for ($i=0; $i -lt $dstLines.Count; $i++) {
  $f = $dstLines[$i].Split("`t")
  foreach ($idx in 1,2,3) {
    $val = $f[$idx]
    if ([string]::IsNullOrEmpty($val)) { continue }
    # skip if field begins with path-token-ish or is pure token list; only flag sentences with many English words and no CJK
    if (($val -notmatch $cjk) -and ($val -match $engSeq)) {
      $suspicious += "line $($i+1) col$($idx): $val"
    }
  }
}
if ($suspicious.Count -eq 0) { Write-Host "ENGLISH-CHECK: OK (no fully-untranslated English sentence in Name/Description/Warning)" }
else { Write-Host "ENGLISH-CHECK: $($suspicious.Count) candidate(s):"; $suspicious | ForEach-Object { Write-Host "  $_" } }
