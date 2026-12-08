$ErrorActionPreference = "Stop"
$root = "D:\AI\vibecoding\SpaceReclaimer"
$src  = Join-Path $root "docs\upstream-Data.xml"
$out  = Join-Path $root "docs\upstream-items.txt"

$bytes = [System.IO.File]::ReadAllBytes($src)
$text  = [System.Text.Encoding]::UTF8.GetString($bytes)
$x = [xml]$text

$all = $x.SelectNodes("//Item")
Write-Host "Total <Item> nodes: $($all.Count)"

# Cleaner items = those that have a General or Level or Custom child (not pure Group markers)
$lines = @()
$i = 0
foreach ($it in $all) {
    $i++
    $lv  = if ($it.Level)   { $it.Level }   else { "" }
    $ty  = if ($it.Type)    { $it.Type }    else { "" }
    $nm  = $it.Name
    $gen = $it.General
    $rp  = if ($gen -and $gen.RootPath) { $gen.RootPath } else { "" }
    $pn  = if ($gen -and $gen.ProcName) { $gen.ProcName } else { "" }
    $hasGen = if ($gen) { "G" } else { "-" }
    $lines += ("{0}`t{1}`t{2}`t{3}`t{4}`t{5}`t{6}" -f $i,$lv,$ty,$nm,$rp,$pn,$hasGen)
}
[System.IO.File]::WriteAllLines($out, $lines, (New-Object System.Text.UTF8Encoding $false))
Write-Host "Wrote $($lines.Count) rows to $out"
