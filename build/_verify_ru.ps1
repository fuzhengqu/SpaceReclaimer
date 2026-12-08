$ErrorActionPreference = 'Stop'
$src = 'D:\AI\vibecoding\SpaceReclaimer\Languages\_ref_en_for_translation.tsv'
$dst = 'D:\AI\vibecoding\SpaceReclaimer\Languages\_src_ru.tsv'
$TAB = [char]9

$srcLines = [System.IO.File]::ReadAllLines($src)
$dstLines = [System.IO.File]::ReadAllLines($dst)

Write-Output ("Source lines: " + $srcLines.Count)
Write-Output ("Output lines: " + $dstLines.Count)

# 1) every line splits by TAB into 4 fields
$badFieldCount = @()
for ($i = 0; $i -lt $dstLines.Count; $i++) {
  $f = $dstLines[$i].Split($TAB)
  if ($f.Count -ne 4) { $badFieldCount += ("line " + ($i+1) + " has " + $f.Count + " fields") }
}
if ($badFieldCount.Count -eq 0) { Write-Output "Field check: OK (all lines have exactly 4 TAB-separated fields)" }
else { Write-Output ("Field check: FAIL"); $badFieldCount | ForEach-Object { Write-Output ("  " + $_) } }

# 2) Id set equals source Ids exactly, same order
$srcIds = $srcLines | ForEach-Object { $_.Split($TAB)[0] }
$dstIds = $dstLines | ForEach-Object { $_.Split($TAB)[0] }
$orderMatch = $true
for ($i = 0; $i -lt [Math]::Max($srcIds.Count, $dstIds.Count); $i++) {
  if ($srcIds[$i] -ne $dstIds[$i]) { $orderMatch = $false; Write-Output ("  Id mismatch at line " + ($i+1) + ": src=" + $srcIds[$i] + " dst=" + $dstIds[$i]) }
}
$setEqual = (($srcIds | Sort-Object) -join "|") -eq (($dstIds | Sort-Object) -join "|")
Write-Output ("Id set equal to source: " + $setEqual)
Write-Output ("Id order matches source: " + $orderMatch)

# 3) no untranslated English in Name/Description
$suspects = @()
for ($i = 0; $i -lt $dstLines.Count; $i++) {
  $f = $dstLines[$i].Split($TAB)
  foreach ($col in 1,2) {
    $text = $f[$col]
    if ([string]::IsNullOrEmpty($text)) { continue }
    $hasLatinLetters = ($text -match '[A-Za-z]{2,}')
    $hasCyrillic = ($text -match '[\u0400-\u04FF]')
    if ($hasLatinLetters -and -not $hasCyrillic) {
      $suspects += ("line " + ($i+1) + " col " + $col + ": " + $text.Substring(0, [Math]::Min(80,$text.Length)))
    }
  }
}
if ($suspects.Count -eq 0) { Write-Output "Untranslated-English check: OK (every non-empty Name/Description contains Cyrillic)" }
else { Write-Output ("Untranslated-English check: REVIEW"); $suspects | ForEach-Object { Write-Output ("  " + $_) } }

# BOM check
$bytes = [System.IO.File]::ReadAllBytes($dst)
$hasBom = ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF)
Write-Output ("UTF-8 BOM present: " + $hasBom)
